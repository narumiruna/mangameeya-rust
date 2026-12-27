//! Bookmark commands, stable folder images, persistence, and unavailable targets.

use super::*;

fn folder(fixture: &Fixture) -> PathBuf {
    let root = book(fixture, "bookmark-folder", 2);
    std::fs::rename(root.join("1.png"), root.join("10.png")).unwrap();
    std::fs::rename(root.join("2.png"), root.join("20.png")).unwrap();
    std::fs::create_dir(root.join("00")).unwrap();
    std::fs::copy(root.join("10.png"), root.join("00/1.png")).unwrap();
    root
}

fn press(fixture: &Fixture, key: &str, cx: &mut TestAppContext) {
    cx.update_window(fixture.window, |_, window, cx| window.press(key, cx))
        .unwrap();
    pump(fixture, cx);
}

fn reopen(fixture: &Fixture, root: &Path, cx: &mut TestAppContext) {
    fixture.sender.send(vec![root.to_path_buf()]).unwrap();
    pump(fixture, cx);
}

fn toggle_recursion(fixture: &Fixture, cx: &mut TestAppContext) {
    cx.update_window(fixture.window, |_, window, cx| {
        window.dispatch_action(Box::new(Command::ToggleRecursiveFolder), cx);
    })
    .unwrap();
    pump(fixture, cx);
}

fn bookmark_menu(fixture: &Fixture, text: Text, cx: &mut TestAppContext) {
    cx.update_window(fixture.window, |_, window, cx| {
        let language = fixture.view.read(cx).language();
        reader_menu::open_menu_section(window, language.text(Text::Bookmarks), cx);
        reader_menu::click_submenu_item(window, language.text(text), cx);
    })
    .unwrap();
    pump(fixture, cx);
}

fn assert_rail_bookmark(window: &mut Window, index: usize) {
    assert_eq!(window.find_all("thumbnail-bookmark").len(), 1);
    let caption = window.find(("thumbnail-page", index)).bounds();
    let marker = window
        .within(("thumbnail-page", index))
        .find("thumbnail-bookmark")
        .bounds();
    assert!(marker.left() > caption.right());
    assert!((marker.center().y - caption.center().y).abs() < px(1.));
    assert!(marker.right() <= window.find("sidebar").bounds().right());
}

#[gpui_kit::test]
fn thumbnail_rail_marks_only_the_bookmarked_page_in_a_spread(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    let root = book(&fixture, "rail-bookmark", 5);
    reopen(&fixture, &root, cx);
    press(&fixture, "pagedown", cx);
    cx.update_window(fixture.window, |_, window, cx| {
        let view = fixture.view.read(cx);
        let book = view.reader.book.as_ref().unwrap();
        let id = SharedString::from(format!(
            "thumb:{}:{}",
            book.path.display(),
            book.pages[1].name
        ));
        let title = window.find(id.clone()).label().unwrap().to_owned();
        let x = window.find(("thumbnail-page", 1usize)).bounds().center().x;
        window.press("b", cx);
        window.press("home", cx);
        window.click("mode-spread", cx);
        assert_eq!(window.find("page-input").value(), Some("1"));
        assert_eq!(window.find(id.clone()).checked(), Some(true));
        assert_eq!(
            window.find(id).label(),
            Some(format!("{title} · 書籤").as_str())
        );
        assert_eq!(
            window.find(("thumbnail-page", 1usize)).bounds().center().x,
            x
        );
        assert_rail_bookmark(window, 1);
        window.press("d", cx);
        assert_rail_bookmark(window, 1);
        window.click("expand-sidebar", cx);
        assert!(window.try_find("thumbnail-bookmark").is_none());
        window.click("collapse-sidebar", cx);
        assert_rail_bookmark(window, 1);
        window.click("thumbnail-bookmark", cx);
        assert_eq!(window.find("page-input").value(), Some("2"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn toolbar_bookmark_menu_keeps_the_saved_page_until_an_action_is_chosen(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    let root = book(&fixture, "quick-bookmark", 5);
    reopen(&fixture, &root, cx);
    for language in Language::ALL {
        cx.update_window(fixture.window, |_, window, cx| {
            fixture
                .view
                .update(cx, |view, cx| view.set_language(language, window, cx));
            window.render_frame(cx);
            window.press("home", cx);
            window.click("bookmark", cx);
            assert!(window.try_find("popup-menu").is_none());
            assert_eq!(window.find("bookmark").checked(), Some(true));
            window.press("pagedown", cx);
            window.click("bookmark", cx);
            let menu = window.within("popup-menu");
            let jump = language.format(Text::JumpToPage, &[("page", "1".into())]);
            let update = language.format(Text::UpdateBookmarkPage, &[("page", "2".into())]);
            assert!(menu.find_by_label(jump.as_str()).visible());
            assert!(menu.find_by_label(update.as_str()).visible());
            assert!(
                menu.find_by_label(language.text(Text::DeleteBookmark))
                    .visible()
            );
            assert_eq!(fixture.view.read(cx).reader.bookmark_index(), Some(0));
            window.press("escape", cx);
        })
        .unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            assert!(window.try_find("popup-menu").is_none());
            assert_eq!(window.find("page-input").value(), Some("2"));
            assert_rail_bookmark(window, 0);
            window.click("bookmark", cx);
            window.press("down", cx);
            window.press("enter", cx);
        })
        .unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            assert_eq!(window.find("page-input").value(), Some("1"));
            window.press("pagedown", cx);
            window.press("b", cx);
            assert!(window.try_find("popup-menu").is_none());
            assert_rail_bookmark(window, 1);
            window.press("home", cx);
            window.press("shift-b", cx);
            assert_eq!(window.find("page-input").value(), Some("2"));
            window.click("bookmark", cx);
            reader_menu::click_item(
                window,
                "popup-menu",
                language.text(Text::DeleteBookmark),
                cx,
            );
        })
        .unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            assert!(window.try_find("thumbnail-bookmark").is_none());
            assert_eq!(
                window.find("status-message").label(),
                Some(language.text(Text::BookmarkDeleted))
            );
            window.press("pagedown", cx);
            assert_eq!(
                window.find("status-message").label(),
                Some("quick-bookmark")
            );
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn bookmark_menu_keeps_its_update_target_during_slideshow(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    let root = book(&fixture, "slideshow-bookmark", 5);
    reopen(&fixture, &root, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.press("b", cx);
        window.press("pagedown", cx);
        window.press("p", cx);
        window.click("bookmark", cx);
        fixture.view.update(cx, |view, cx| {
            view.next_slide = Instant::now();
            view.tick(window, cx);
        });
        window.render_frame(cx);
        reader_menu::click_item(window, "popup-menu", "更新到第 2 頁", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    fixture.view.read_with(cx, |view, _| {
        assert_eq!(view.reader.bookmark_index(), Some(1));
        assert!(view.reader.slideshow);
        assert_eq!(view.reader.current, 2);
    });
}

#[gpui_kit::test]
fn confirmation_expires_only_on_a_committed_page_change(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    let root = book(&fixture, "confirmation", 4);
    reopen(&fixture, &root, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.press("b", cx);
        for key in ["home", "pageup", "s", "d", "w", "shift-b"] {
            window.press(key, cx);
            assert_eq!(
                window.find("status-message").label(),
                Some("書籤：第 1 頁"),
                "{key}"
            );
        }
        window.press("pagedown", cx);
        assert_eq!(window.find("status-message").label(), Some("confirmation"));
        window.press("home", cx);
        assert_eq!(window.find("status-message").label(), Some("confirmation"));
        fixture
            .view
            .update(cx, |view, cx| view.set_error("bad page", cx));
        window.press("pagedown", cx);
        assert!(
            window
                .find("status-message")
                .label()
                .unwrap()
                .contains("bad page")
        );
        assert!(fixture.view.read(cx).message_error);
    })
    .unwrap();
}

#[gpui_kit::test]
fn bookmark_controls_keep_the_image_after_recursion_and_save_update_and_delete(
    cx: &mut TestAppContext,
) {
    let mut settings = AppSettings::default();
    settings.preferences.recursive_folder = false;
    settings.preferences.remember_position = false;
    let fixture = fixture_with_settings(cx, settings);
    let root = folder(&fixture);
    let source = std::fs::read(root.join("20.png")).unwrap();
    reopen(&fixture, &root, cx);
    press(&fixture, "pagedown", cx);
    press(&fixture, "b", cx);
    let key = root.canonicalize().unwrap();
    let settings_path = fixture.directory.path().join("settings.json");
    let saved = AppSettings::load_from(&settings_path).unwrap();
    assert_eq!(saved.bookmarks[&key], 1);
    assert_eq!(
        saved.bookmark_images[&key].image,
        root.join("20.png").canonicalize().unwrap()
    );
    assert!(saved.positions.is_empty());
    toggle_recursion(&fixture, cx);
    reopen(&fixture, &root, cx);
    cx.update_window(fixture.window, |_, window, _| {
        assert_eq!(window.find("bookmark").checked(), Some(false));
        assert_rail_bookmark(window, 2);
    })
    .unwrap();
    press(&fixture, "shift-b", cx);
    fixture.view.read_with(cx, |view, _| {
        assert_eq!(view.reader.current_name(), Some("20.png"));
        assert_eq!(view.reader.current, 2);
        assert_eq!(view.reader.settings.bookmarks[&key], 2);
        assert_eq!(view.reader.settings.bookmark_images[&key].page, 2);
    });
    cx.update_window(fixture.window, |_, window, _| {
        assert_eq!(window.find("bookmark").checked(), Some(true));
    })
    .unwrap();
    press(&fixture, "home", cx);
    cx.update_window(fixture.window, |_, window, cx| {
        let language = fixture.view.read(cx).language();
        let update = language.format(Text::UpdateBookmarkPage, &[("page", "1".into())]);
        window.click("bookmark", cx);
        reader_menu::click_item(window, "popup-menu", &update, cx);
    })
    .unwrap();
    pump(&fixture, cx);
    let saved = AppSettings::load_from(&settings_path).unwrap();
    cx.update_window(fixture.window, |_, window, _| {
        assert_rail_bookmark(window, 0)
    })
    .unwrap();
    assert_eq!(saved.bookmarks.len(), 1);
    assert_eq!(saved.bookmarks[&key], 0);
    assert_eq!(
        saved.bookmark_images[&key].image,
        root.join("00/1.png").canonicalize().unwrap()
    );
    press(&fixture, "pagedown", cx);
    bookmark_menu(&fixture, Text::GoToBookmark, cx);
    fixture
        .view
        .read_with(cx, |view, _| assert_eq!(view.reader.current, 0));
    bookmark_menu(&fixture, Text::DeleteBookmark, cx);
    cx.update_window(fixture.window, |_, window, _| {
        assert!(window.try_find("thumbnail-bookmark").is_none());
        assert_eq!(window.find("bookmark").checked(), Some(false));
    })
    .unwrap();
    let saved = AppSettings::load_from(&settings_path).unwrap();
    assert!(saved.bookmarks.is_empty());
    assert!(saved.bookmark_images.is_empty());
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&settings_path).unwrap()).unwrap();
    assert!(json.get("bookmark_images").is_none());
    assert_eq!(std::fs::read(root.join("20.png")).unwrap(), source);
}

#[gpui_kit::test]
fn unavailable_bookmark_keeps_the_page_and_identity_in_all_locales(cx: &mut TestAppContext) {
    let mut settings = AppSettings::default();
    settings.preferences.remember_position = false;
    let fixture = fixture_with_settings(cx, settings);
    let root = folder(&fixture);
    reopen(&fixture, &root, cx);
    press(&fixture, "b", cx);
    let target = fixture
        .view
        .read_with(cx, |view, _| view.reader.settings.bookmark_images.clone());
    toggle_recursion(&fixture, cx);
    reopen(&fixture, &root, cx);
    press(&fixture, "pagedown", cx);
    for language in [
        Language::English,
        Language::Japanese,
        Language::TraditionalChinese,
    ] {
        cx.update_window(fixture.window, |_, window, cx| {
            fixture
                .view
                .update(cx, |view, cx| view.set_language(language, window, cx));
        })
        .unwrap();
        cx.update_window(fixture.window, |_, window, cx| {
            window.click("bookmark", cx);
            reader_menu::click_item(window, "popup-menu", language.text(Text::GoToBookmark), cx);
        })
        .unwrap();
        pump(&fixture, cx);
        fixture.view.read_with(cx, |view, _| {
            assert_eq!(view.reader.current_name(), Some("20.png"));
            assert_eq!(view.reader.current, 1);
            assert_eq!(view.reader.settings.bookmark_images, target);
            assert!(view.message_error);
        });
        cx.update_window(fixture.window, |_, window, _| {
            assert_eq!(window.find("bookmark").checked(), Some(false));
            assert!(window.try_find("thumbnail-bookmark").is_none());
            assert_eq!(
                window.find("status-message").label(),
                Some(language.text(Text::BookmarkUnavailable))
            );
        })
        .unwrap();
    }
    toggle_recursion(&fixture, cx);
    reopen(&fixture, &root, cx);
    press(&fixture, "pagedown", cx);
    press(&fixture, "shift-b", cx);
    fixture.view.read_with(cx, |view, _| {
        assert_eq!(view.reader.current, 0);
        assert!(view.reader.current_name().unwrap().ends_with("1.png"));
        assert_eq!(view.reader.settings.bookmark_images, target);
    });
}
