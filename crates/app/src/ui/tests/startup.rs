//! Startup resume uses persisted progress and yields to explicit launch requests.

use super::*;

fn restart(fixture: Fixture, paths: Vec<PathBuf>, cx: &mut TestAppContext) -> Fixture {
    let instance = fixture.view.update(cx, |view, _| {
        view.closing = true;
        view.flush_settings().unwrap();
        view.instance.take()
    });
    drop(instance);
    cx.update_window(fixture.window, |_, window, _| window.remove_window())
        .unwrap();
    let directory = fixture.directory;
    let settings = AppSettings::load_from(&directory.path().join("settings.json")).unwrap();
    let Instance::Primary(instance) = instance::start(directory.path(), paths).unwrap() else {
        panic!("the old instance must release its lock before restart");
    };
    open_fixture(cx, directory, settings, Some(instance))
}

fn assert_reading(fixture: &Fixture, path: &Path, page: usize, cx: &mut TestAppContext) {
    let path = path.canonicalize().unwrap();
    fixture.view.read_with(cx, |view, _| {
        assert_eq!(view.content_mode, ContentMode::Reading);
        assert_eq!(view.reader.book.as_ref().unwrap().path, path);
        assert_eq!(view.reader.current, page);
    });
    cx.update_window(fixture.window, |_, window, _| {
        assert_eq!(
            window.find("page-input").value(),
            Some((page + 1).to_string().as_str())
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn startup_resumes_the_saved_page_for_a_folder_or_continuous_cbz(cx: &mut TestAppContext) {
    for mode in [ReadingMode::Single, ReadingMode::Continuous] {
        let mut settings = AppSettings::default();
        settings.preferences.mode = mode;
        let fixture = fixture_with_settings(cx, settings);
        let folder = book(&fixture, "comic", 6);
        let path = if mode == ReadingMode::Continuous {
            let path = fixture.directory.path().join("comic.cbz");
            let mut writer = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            for index in 1..=6 {
                let name = format!("{index}.png");
                writer
                    .start_file(&name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                std::io::copy(
                    &mut std::fs::File::open(folder.join(name)).unwrap(),
                    &mut writer,
                )
                .unwrap();
            }
            writer.finish().unwrap();
            path
        } else {
            folder.clone()
        };
        fixture.sender.send(vec![path.clone()]).unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            fixture
                .view
                .update(cx, |view, cx| view.navigate(3, window, cx));
        })
        .unwrap();
        pump(&fixture, cx);
        let fixture = restart(fixture, vec![], cx);
        pump(&fixture, cx);
        assert_reading(&fixture, &path, 3, cx);
        if mode == ReadingMode::Single {
            for index in 4..=6 {
                std::fs::remove_file(folder.join(format!("{index}.png"))).unwrap();
            }
            let fixture = restart(fixture, vec![], cx);
            pump(&fixture, cx);
            assert_reading(&fixture, &path, 2, cx);
        }
    }
}

#[gpui_kit::test]
fn explicit_launch_wins_over_startup_resume_even_when_delivered_late(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    let old = book(&fixture, "recent", 4).canonicalize().unwrap();
    let explicit = book(&fixture, "requested", 4).canonicalize().unwrap();
    fixture.view.update(cx, |view, _| {
        view.reader.settings.add_recent(&old);
        view.reader.settings.positions.insert(old.clone(), 3);
        view.reader.settings.positions.insert(explicit.clone(), 3);
    });
    let fixture = restart(fixture, vec![explicit.join("2.png")], cx);
    let initial_revision = fixture.view.read_with(cx, |view, _| view.open_revision);
    pump(&fixture, cx);
    assert_reading(&fixture, &explicit, 1, cx);
    fixture.view.read_with(cx, |view, _| {
        assert_eq!(view.open_revision, initial_revision + 1);
    });

    let fixture = restart(fixture, vec![], cx);
    cx.update_window(fixture.window, |_, window, cx| {
        fixture.view.update(cx, |view, cx| {
            let initial_revision = view.open_revision;
            view.tick(window, cx);
            assert_eq!(view.opening, Some(OpenSource::StartupResume));
            assert_eq!(view.open_revision, initial_revision + 1);
            fixture.sender.send(vec![old.join("1.png")]).unwrap();
            view.tick(window, cx);
            assert_eq!(view.open_revision, initial_revision + 2);
        });
    })
    .unwrap();
    pump(&fixture, cx);
    assert_reading(&fixture, &old, 0, cx);
    assert!(matches!(
        instance::start(fixture.directory.path(), vec![explicit.join("3.png")]).unwrap(),
        Instance::Forwarded
    ));
    pump(&fixture, cx);
    assert_reading(&fixture, &explicit, 2, cx);
}

#[gpui_kit::test]
fn opting_out_or_clearing_history_does_not_remove_manual_reading_progress(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    let path = book(&fixture, "comic", 5).canonicalize().unwrap();
    fixture.view.update(cx, |view, _| {
        view.reader.settings.add_recent(&path);
        view.reader.settings.positions.insert(path.clone(), 3);
        view.reader.settings.preferences.resume_on_startup = false;
    });
    let fixture = restart(fixture, vec![], cx);
    let initial_revision = fixture.view.read_with(cx, |view, _| view.open_revision);
    pump(&fixture, cx);
    fixture.view.read_with(cx, |view, _| {
        assert!(view.reader.book.is_none());
        assert_eq!(view.open_revision, initial_revision);
    });
    fixture.sender.send(vec![path.clone()]).unwrap();
    pump(&fixture, cx);
    assert_reading(&fixture, &path, 3, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        fixture.view.update(cx, |view, cx| {
            view.reader.settings.preferences.resume_on_startup = true;
            view.perform(Command::ClearHistory, window, cx);
        });
    })
    .unwrap();
    let fixture = restart(fixture, vec![], cx);
    pump(&fixture, cx);
    fixture.view.read_with(cx, |view, _| {
        assert!(view.reader.book.is_none());
        assert!(view.reader.settings.recent.is_empty());
        assert_eq!(view.reader.settings.positions[&path], 3);
    });
}

#[gpui_kit::test]
fn clearing_history_cancels_a_pending_startup_resume_but_not_an_explicit_open(
    cx: &mut TestAppContext,
) {
    for explicit in [false, true] {
        let fixture = fixture(cx);
        let path = book(&fixture, "comic", 4).canonicalize().unwrap();
        fixture.view.update(cx, |view, _| {
            view.reader.settings.add_recent(&path);
            view.reader.settings.positions.insert(path.clone(), 3);
        });
        let paths = if explicit { vec![path.clone()] } else { vec![] };
        let fixture = restart(fixture, paths, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            fixture.view.update(cx, |view, cx| {
                view.tick(window, cx);
                let source = if explicit {
                    OpenSource::External
                } else {
                    OpenSource::StartupResume
                };
                assert_eq!(view.opening, Some(source));
                view.perform(Command::ClearHistory, window, cx);
                assert!(view.reader.settings.recent.is_empty());
                assert_eq!(view.opening, explicit.then_some(source));
            });
        })
        .unwrap();
        pump(&fixture, cx);
        if explicit {
            assert_reading(&fixture, &path, 3, cx);
        } else {
            fixture.view.read_with(cx, |view, _| {
                assert!(view.reader.book.is_none());
                assert_eq!(view.content_mode, ContentMode::Browsing);
                assert_eq!(view.message_translation.0, Text::Ready);
                assert!(view.listing.is_some());
                assert!(view.reader.settings.recent.is_empty());
            });
            let saved =
                AppSettings::load_from(&fixture.directory.path().join("settings.json")).unwrap();
            assert!(saved.recent.is_empty());
            assert_eq!(saved.positions[&path], 3);
        }
    }
}

#[gpui_kit::test]
fn missing_startup_book_leaves_history_unchanged_without_retry(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    let older = book(&fixture, "older", 2).canonicalize().unwrap();
    let missing = fixture
        .directory
        .path()
        .canonicalize()
        .unwrap()
        .join("missing.cbz");
    let expected = fixture.view.update(cx, |view, _| {
        view.reader.settings.add_recent(&older);
        view.reader.settings.positions.insert(older, 1);
        view.reader.settings.add_recent(&missing);
        view.reader.settings.positions.insert(missing, 2);
        view.reader.settings.clone()
    });
    let fixture = restart(fixture, vec![], cx);
    let initial_revision = fixture.view.read_with(cx, |view, _| view.open_revision);
    pump(&fixture, cx);
    assert!(matches!(
        instance::start(fixture.directory.path(), vec![]).unwrap(),
        Instance::Forwarded
    ));
    pump(&fixture, cx);
    fixture.view.read_with(cx, |view, _| {
        assert!(view.reader.book.is_none());
        assert_eq!(view.content_mode, ContentMode::Browsing);
        assert!(view.message_error && view.opening.is_none());
        assert_eq!(view.open_revision, initial_revision + 1);
        assert_eq!(view.reader.settings, expected);
    });
    let saved = AppSettings::load_from(&fixture.directory.path().join("settings.json")).unwrap();
    assert_eq!(saved, expected);
}
