use super::*;
use crate::developer::{DeveloperPreferences, TargetKind};
use gpui_kit::{MouseDownEvent, MouseUpEvent, PlatformInput, ScrollDelta};
use std::{
    io::{Read, Write},
    net::TcpStream,
};

pub(super) fn enable(f: &Fixture, cx: &mut TestAppContext) {
    f.view
        .update(cx, |v, cx| v.apply_developer_enabled(true, cx));
    pump(f, cx);
}
fn pick_open(f: &Fixture, cx: &mut TestAppContext) {
    cx.update_window(f.window, |_, w, cx| w.click("developer-picker", cx))
        .unwrap();
    pump(f, cx);
    cx.update_window(f.window, |_, w, cx| w.click("open", cx))
        .unwrap();
    pump(f, cx);
}
pub(super) fn wait_for(
    f: &Fixture,
    cx: &mut TestAppContext,
    predicate: impl Fn(&ReaderView) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        pump(f, cx);
        if f.view.read_with(cx, |v, _| predicate(v)) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "developer worker state did not settle"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub(super) fn write_frame(stream: &mut TcpStream, value: serde_json::Value) {
    let bytes = serde_json::to_vec(&value).unwrap();
    stream
        .write_all(&(bytes.len() as u32).to_be_bytes())
        .unwrap();
    stream.write_all(&bytes).unwrap();
}
pub(super) fn read_frame(stream: &mut TcpStream) -> serde_json::Value {
    let mut length = [0; 4];
    stream.read_exact(&mut length).unwrap();
    let mut bytes = vec![0; u32::from_be_bytes(length) as usize];
    assert!(bytes.len() <= 65536);
    stream.read_exact(&mut bytes).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}
pub(super) fn pair(f: &Fixture, cx: &mut TestAppContext) -> TcpStream {
    let command = f.view.read_with(cx, |v, _| {
        v.developer
            .service
            .as_ref()
            .unwrap()
            .connection_command()
            .unwrap()
    });
    pair_command(&command)
}
fn pair_command(command: &str) -> TcpStream {
    let parts: Vec<_> = command.split_whitespace().collect();
    let mut stream = TcpStream::connect(("127.0.0.1", parts[1].parse::<u16>().unwrap())).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    write_frame(
        &mut stream,
        serde_json::json!({"v":1,"id":"pair","type":"hello","token":parts[2],"session_id":"test-session","workspace":"test-workspace"}),
    );
    assert_eq!(read_frame(&mut stream)["type"], "hello_ok");
    stream
}
#[gpui_kit::test]
fn developer_icon_copies_connection_command_until_paired(cx: &mut TestAppContext) {
    let f = fixture(cx);
    enable(&f, cx);
    let copy_command = |cx: &mut TestAppContext| {
        cx.update_window(f.window, |_, window, cx| {
            assert_eq!(
                window.find("developer-picker").label(),
                Some(Language::TraditionalChinese.text(Text::DeveloperCopy))
            );
            window.click("developer-picker", cx);
        })
        .unwrap();
        pump(&f, cx);
        f.view.read_with(cx, |view, _| {
            assert_eq!(view.developer.status, Some(Text::DeveloperCopied));
            assert!(!view.developer.busy());
            assert!(view.developer.selected_target().is_none());
        });
        let command = cx.update(|cx| cx.read_from_clipboard().unwrap().text().unwrap());
        assert!(command.starts_with("/mangameeya-connect "));
        command
    };
    let command = copy_command(cx);
    let connection = pair_command(&command);
    pump(&f, cx);
    pick_open(&f, cx);
    f.view.read_with(cx, |view, _| {
        assert_eq!(view.developer.selected_target().unwrap().id, "open");
    });
    assert_eq!(
        cx.update(|cx| cx.read_from_clipboard().unwrap().text().unwrap()),
        command,
        "paired selection must not replace the clipboard"
    );
    cx.update_window(f.window, |_, window, cx| window.press("escape", cx))
        .unwrap();
    drop(connection);
    wait_for(&f, cx, |view| {
        view.developer.state_text() == Text::DeveloperWaiting
    });
    assert_ne!(copy_command(cx), command);
}

#[gpui_kit::test]
fn developer_picker_is_icon_only_across_sizes_and_locales(cx: &mut TestAppContext) {
    let f = fixture(cx);
    f.sender.send(vec![book(&f, "toolbar", 2)]).unwrap();
    pump(&f, cx);
    enable(&f, cx);
    let _connection = pair(&f, cx);
    pump(&f, cx);
    for language in Language::ALL {
        for (width, height) in [
            (1280., 800.),
            (1240., 720.),
            (1120., 640.),
            (960., 640.),
            (800., 540.),
        ] {
            cx.update_window(f.window, |_, window, cx| {
                f.view
                    .update(cx, |view, cx| view.set_language(language, window, cx));
                // Exercise the longest zoom label in each language.
                window.press(
                    if language == Language::English {
                        "1"
                    } else {
                        "f"
                    },
                    cx,
                );
                window.resize(size(px(width), px(height)));
                window.bounds_changed(cx);
            })
            .unwrap();
            pump(&f, cx);
            cx.update_window(f.window, |_, window, _| {
                let toolbar = window.find("reader-toolbar").bounds();
                let mut left = toolbar.left();
                for id in [
                    "main-menu", "open", "sidebar-toggle", "browser-toggle", "mode-single",
                    "mode-spread", "mode-continuous", "zoom-trigger", "direction", "bookmark",
                    "inspector-toggle", "fullscreen", "preferences", "developer-picker",
                ] {
                    let bounds = window.find(id).bounds();
                    assert_eq!(bounds.size.height, px(CONTROL_HEIGHT), "{id}");
                    assert!(
                        bounds.left() >= left && bounds.right() <= toolbar.right(),
                        "{language:?} {width}: {id} at {bounds:?} must fit between {left:?} and {:?}",
                        toolbar.right()
                    );
                    left = bounds.right();
                }
                let picker = window.find("developer-picker");
                assert_eq!(picker.label(), Some(language.text(Text::DeveloperSelect)));
                assert_eq!(
                    picker.bounds().size,
                    size(px(CONTROL_HEIGHT), px(CONTROL_HEIGHT))
                );
                let id: gpui_kit::ElementId = "developer-picker".into();
                assert!(
                    gpui_kit::base::test_support::texts(window)
                        .iter()
                        .all(|text| !text.path().contains(&id) || !text.visible()),
                    "Developer picker must be icon-only, with no painted label"
                );
            })
            .unwrap();
        }
    }
    pick_open(&f, cx);
    f.view.read_with(cx, |view, _| {
        assert_eq!(view.developer.selected_target().unwrap().id, "open");
    });
}

#[gpui_kit::test]
fn developer_mode_keeps_every_main_menu_section_interactive(cx: &mut TestAppContext) {
    let f = fixture(cx);
    let language = Language::TraditionalChinese;
    for enabled in [false, true, false] {
        f.view
            .update(cx, |v, cx| v.apply_developer_enabled(enabled, cx));
        pump(&f, cx);
        for (section, action) in [
            (Text::File, Text::OpenComic),
            (Text::View, Text::BrowseFiles),
            (Text::Zoom, Text::FitWindow),
            (Text::Navigate, Text::FirstPage),
            (Text::Bookmarks, Text::SetBookmark),
            (Text::Tools, Text::RotateLeft),
            (Text::Help, Text::AboutMenu),
        ] {
            cx.update_window(f.window, |_, window, cx| {
                reader_menu::open_menu_section(window, language.text(section), cx);
                assert!(
                    window
                        .within("submenu")
                        .find_by_label(language.text(action))
                        .visible()
                );
                window.press("escape", cx);
            })
            .unwrap();
            pump(&f, cx);
            cx.update_window(f.window, |_, window, _| {
                assert!(window.try_find("popup-menu").is_none());
            })
            .unwrap();
        }
    }
}

#[gpui_kit::test]
fn developer_mode_keeps_main_menu_keyboard_accessible(cx: &mut TestAppContext) {
    let f = fixture(cx);
    f.sender.send(vec![book(&f, "keyboard-menu", 2)]).unwrap();
    pump(&f, cx);
    enable(&f, cx);
    cx.update_window(f.window, |_, window, cx| {
        // Tab toggles the sidebar while reading. Reverse traversal stays available.
        for _ in 0..64 {
            window.press("shift-tab", cx);
            if window.find("main-menu").focused() == Some(true) {
                break;
            }
        }
        assert_eq!(window.find("main-menu").focused(), Some(true));
        window.press("enter", cx);
        assert!(window.find("popup-menu").visible());
        // Bookmarks is the fifth section; Set Bookmark is its first command.
        for _ in 0..5 {
            window.press("down", cx);
        }
        window.press("right", cx);
        assert!(
            window
                .within("submenu")
                .find_by_label(Language::TraditionalChinese.text(Text::SetBookmark))
                .visible()
        );
        window.press("enter", cx);
    })
    .unwrap();
    pump(&f, cx);
    cx.update_window(f.window, |_, window, _| {
        assert!(window.try_find("popup-menu").is_none());
        assert_eq!(window.find("bookmark").checked(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn developer_mode_keeps_reader_popovers_interactive(cx: &mut TestAppContext) {
    let f = fixture(cx);
    f.sender.send(vec![book(&f, "popovers", 2)]).unwrap();
    pump(&f, cx);
    enable(&f, cx);
    for (trigger, panel) in [
        ("zoom-trigger", "zoom-panel"),
        ("info-trigger", "info-panel"),
    ] {
        cx.update_window(f.window, |_, window, cx| {
            window.click(trigger, cx);
            assert!(
                window.try_find(panel).is_some_and(|panel| panel.visible()),
                "{trigger} must open"
            );
            window.press("escape", cx);
        })
        .unwrap();
        pump(&f, cx);
        cx.update_window(f.window, |_, window, _| {
            assert!(window.try_find(panel).is_none());
        })
        .unwrap();
    }
    cx.update_window(f.window, |_, window, cx| {
        let language = f.view.read(cx).language();
        reader_menu::open_menu_section(window, language.text(Text::Tools), cx);
        reader_menu::click_submenu_item(window, language.text(Text::RotateRight), cx);
    })
    .unwrap();
    pump(&f, cx);
    f.view
        .read_with(cx, |view, _| assert_eq!(view.reader.rotation, 90));
}

#[gpui_kit::test]
fn developer_picker_selects_popup_triggers_without_opening_them(cx: &mut TestAppContext) {
    let f = fixture(cx);
    f.sender.send(vec![book(&f, "popup-targets", 2)]).unwrap();
    pump(&f, cx);
    enable(&f, cx);
    let _connection = pair(&f, cx);
    pump(&f, cx);
    cx.update_window(f.window, |_, window, cx| window.press("b", cx))
        .unwrap();
    for trigger in ["main-menu", "bookmark", "zoom-trigger", "info-trigger"] {
        cx.update_window(f.window, |_, window, cx| {
            window.click("developer-picker", cx);
            window.click(trigger, cx);
        })
        .unwrap();
        pump(&f, cx);
        f.view.read_with(cx, |view, _| {
            assert_eq!(
                view.developer
                    .selected_target()
                    .expect("popup trigger selection")
                    .id,
                trigger
            );
            assert!(!view.zoom_open);
            assert!(!view.info_open);
        });
        cx.update_window(f.window, |_, window, cx| {
            assert!(window.try_find("popup-menu").is_none());
            window.press("escape", cx);
        })
        .unwrap();
        pump(&f, cx);
    }
}

#[gpui_kit::test]
fn developer_held_pointer_rejects_changed_state_identity_and_bounds(cx: &mut TestAppContext) {
    for change in 0..3 {
        let f = fixture(cx);
        enable(&f, cx);
        let _connection = pair(&f, cx);
        pump(&f, cx);
        cx.update_window(f.window, |_, w, cx| w.click("developer-picker", cx))
            .unwrap();
        pump(&f, cx);
        let position = cx
            .update_window(f.window, |_, w, cx| {
                let position = w
                    .find(if change == 2 { "preferences" } else { "open" })
                    .bounds()
                    .center();
                w.dispatch_event(
                    PlatformInput::MouseDown(MouseDownEvent {
                        button: MouseButton::Left,
                        position,
                        ..Default::default()
                    }),
                    cx,
                );
                position
            })
            .unwrap();
        match change {
            0 => f.view.update(cx, |v, cx| {
                v.open_revision += 1;
                cx.notify();
            }),
            1 => f.view.update(cx, |v, cx| {
                v.reader.settings.preferences.mode = ReadingMode::Spread;
                cx.notify();
            }),
            _ => {
                cx.update_window(f.window, |_, w, cx| {
                    w.resize(size(px(800.), px(540.)));
                    w.bounds_changed(cx);
                })
                .unwrap();
            }
        }
        pump(&f, cx);
        cx.update_window(f.window, |_, w, cx| {
            w.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    button: MouseButton::Left,
                    position,
                    ..Default::default()
                }),
                cx,
            )
        })
        .unwrap();
        pump(&f, cx);
        f.view.read_with(cx, |v, _| {
            assert!(
                v.developer.selected_target().is_none(),
                "changed snapshot must not open feedback: {change}"
            );
            assert!(v.developer.reader_picker.as_ref().unwrap().active());
            assert!(v.reader.book.is_none());
        });
        cx.update_window(f.window, |_, w, cx| w.press("escape", cx))
            .unwrap();
        pump(&f, cx);
    }
}

#[gpui_kit::test]
fn developer_same_session_reconnect_requires_confirmation(cx: &mut TestAppContext) {
    let f = fixture(cx);
    enable(&f, cx);
    let first = pair(&f, cx);
    let generation = f.view.read_with(cx, |v, _| {
        v.developer.service.as_ref().unwrap().status().generation
    });
    pick_open(&f, cx);
    cx.update_window(f.window, |_, w, cx| {
        w.click("developer-feedback-input", cx);
        w.input("Keep this draft", cx);
    })
    .unwrap();
    assert_eq!(
        f.view
            .read_with(cx, |v, cx| v.developer.draft_text(cx))
            .as_deref(),
        Some("Keep this draft")
    );
    drop(first);
    wait_for(&f, cx, |v| {
        v.developer
            .service
            .as_ref()
            .unwrap()
            .status()
            .session_id
            .is_none()
    });
    let mut second = pair(&f, cx);
    assert_ne!(
        f.view.read_with(cx, |v, _| v
            .developer
            .service
            .as_ref()
            .unwrap()
            .status()
            .generation),
        generation
    );
    cx.update_window(f.window, |_, w, cx| w.click("developer-send", cx))
        .unwrap();
    pump(&f, cx);
    second.set_nonblocking(true).unwrap();
    let mut byte = [0];
    assert_eq!(
        second.read(&mut byte).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock,
        "reconnect must not send before confirmation"
    );
    second.set_nonblocking(false).unwrap();
    cx.update_window(f.window, |_, w, cx| w.click("ok", cx))
        .unwrap();
    pump(&f, cx);
    second.set_nonblocking(true).unwrap();
    assert_eq!(
        second.read(&mut byte).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock,
        "confirmation must not submit automatically"
    );
    second.set_nonblocking(false).unwrap();
    cx.update_window(f.window, |_, w, cx| w.click("developer-send", cx))
        .unwrap();
    let feedback = read_frame(&mut second);
    assert_eq!(feedback["feedback"]["text"], "Keep this draft");
    assert_eq!(feedback["feedback"]["session_id"], "test-session");
}

#[gpui_kit::test]
fn developer_preferences_close_cancels_picker_without_stopping_service(cx: &mut TestAppContext) {
    let f = fixture(cx);
    enable(&f, cx);
    let pref = open_preferences(&f, cx);
    cx.update_window(pref, |_, w, cx| {
        w.scroll(
            "preferences-content",
            ScrollDelta::Pixels(point(px(0.), px(-3000.))),
            cx,
        )
    })
    .unwrap();
    pump(&f, cx);
    click_preference(&f, "developer-select", cx);
    assert!(f.view.read_with(cx, |v, _| v.developer.busy()));
    cx.update_window(pref, |_, w, cx| {
        w.press("escape", cx);
        w.press("escape", cx);
    })
    .unwrap();
    pump(&f, cx);
    assert!(cx.update_window(pref, |_, _, _| ()).is_err());
    f.view.read_with(cx, |v, _| {
        assert!(!v.developer.busy());
        assert!(v.developer.service.is_some());
    });
}

#[gpui_kit::test]
fn developer_disable_clears_capture_and_restores_focus(cx: &mut TestAppContext) {
    let f = fixture(cx);
    enable(&f, cx);
    let _connection = pair(&f, cx);
    pump(&f, cx);
    f.view.read_with(cx, |v, _| {
        v.developer_log(
            crate::developer::Target::Navigation,
            crate::developer::EventCode::Changed,
            true,
        )
    });
    let logs = f
        .view
        .read_with(cx, |v, _| v.developer.service.as_ref().unwrap().logs());
    assert!(!logs.query(&Default::default()).unwrap().events.is_empty());
    let focus = cx
        .update_window(f.window, |_, w, cx| w.focused(cx))
        .unwrap();
    cx.update_window(f.window, |_, w, cx| w.click("developer-picker", cx))
        .unwrap();
    pump(&f, cx);
    f.view
        .update(cx, |v, cx| v.apply_developer_enabled(false, cx));
    pump(&f, cx);
    f.view.read_with(cx, |v, _| {
        assert!(!v.developer.busy());
        assert!(!v.developer.enabled);
        assert!(v.developer.service.is_none());
        assert!(v.developer.reader_picker.is_none());
        assert!(v.developer.preferences_picker.is_none());
    });
    assert!(logs.query(&Default::default()).unwrap().events.is_empty());
    cx.update_window(f.window, |_, w, cx| {
        assert!(w.try_find("developer-picker").is_none());
        assert_eq!(w.focused(cx), focus);
    })
    .unwrap();
}

#[gpui_kit::test]
fn developer_preferences_native_close_warns_and_cancel_preserves_draft(cx: &mut TestAppContext) {
    let f = fixture(cx);
    enable(&f, cx);
    let pref = open_preferences(&f, cx);
    cx.update_window(pref, |_, w, cx| {
        w.scroll(
            "preferences-content",
            ScrollDelta::Pixels(point(px(0.), px(-3000.))),
            cx,
        )
    })
    .unwrap();
    pump(&f, cx);
    click_preference(&f, "developer-select", cx);
    cx.update_window(pref, |_, w, cx| {
        w.scroll(
            "preferences-content",
            ScrollDelta::Pixels(point(px(0.), px(3000.))),
            cx,
        )
    })
    .unwrap();
    pump(&f, cx);
    click_preference(&f, "reading-direction-ltr", cx);
    cx.update_window(pref, |_, w, cx| {
        w.click("developer-feedback-input", cx);
        w.input("Preferences draft", cx);
    })
    .unwrap();
    assert!(!gpui_kit::VisualTestContext::from_window(pref, cx).simulate_close());
    pump(&f, cx);
    cx.update_window(pref, |_, w, cx| {
        assert_eq!(w.find_all("dialog").len(), 2);
        w.press("escape", cx);
    })
    .unwrap();
    pump(&f, cx);
    f.view.read_with(cx, |v, cx| {
        assert!(v.developer.enabled);
        assert_eq!(
            v.developer.draft_text(cx).as_deref(),
            Some("Preferences draft")
        );
    });
    cx.update_window(pref, |_, w, cx| w.press("escape", cx))
        .unwrap();
    pump(&f, cx);
    f.view.read_with(cx, |v, cx| {
        assert!(!v.developer.busy());
        assert!(v.developer.draft_text(cx).is_none());
    });
}

#[gpui_kit::test]
fn developer_reader_close_warns_and_cancel_preserves_draft(cx: &mut TestAppContext) {
    let f = fixture(cx);
    enable(&f, cx);
    let _connection = pair(&f, cx);
    pump(&f, cx);
    pick_open(&f, cx);
    cx.update_window(f.window, |_, w, cx| {
        w.click("developer-feedback-input", cx);
        w.input("Unsent request", cx);
    })
    .unwrap();
    assert!(!gpui_kit::VisualTestContext::from_window(f.window, cx).simulate_close());
    pump(&f, cx);
    cx.update_window(f.window, |_, w, cx| {
        assert_eq!(
            w.find_all("dialog").len(),
            2,
            "close must warn above the draft"
        );
        w.press("escape", cx);
    })
    .unwrap();
    pump(&f, cx);
    f.view.read_with(cx, |v, cx| {
        assert!(!v.closing);
        assert!(v.developer.service.is_some());
        assert_eq!(
            v.developer.draft_text(cx).as_deref(),
            Some("Unsent request")
        );
    });
    cx.update_window(f.window, |_, w, cx| w.press("escape", cx))
        .unwrap();
    pump(&f, cx);
    f.view.read_with(cx, |v, cx| {
        assert!(!v.developer.busy());
        assert!(v.developer.draft_text(cx).is_none());
    });
}

#[gpui_kit::test]
fn developer_defaults_off_and_preserves_reader_settings(cx: &mut TestAppContext) {
    let f = fixture(cx);
    pump(&f, cx);
    f.view.read_with(cx, |v, _| {
        assert!(!v.developer.enabled);
        assert!(v.developer.service.is_none());
        assert!(v.developer.reader_picker.is_none());
    });
    cx.update_window(f.window, |_, w, _| {
        assert!(w.try_find("developer-picker").is_none())
    })
    .unwrap();
    let path = f.directory.path().join("settings.json");
    let before = std::fs::read(&path).ok();
    enable(&f, cx);
    f.view
        .update(cx, |v, cx| v.apply_developer_enabled(false, cx));
    pump(&f, cx);
    assert_eq!(std::fs::read(&path).ok(), before);
    assert!(
        !DeveloperPreferences::load_from(&path.with_file_name("developer-mode.json"))
            .unwrap()
            .enabled
    );
}
#[gpui_kit::test]
fn developer_failed_opt_out_can_retry_without_restarting_service(cx: &mut TestAppContext) {
    let f = fixture(cx);
    enable(&f, cx);
    let path = f.directory.path().join("developer-mode.json");
    let backup = f.directory.path().join("developer-mode.backup");
    std::fs::rename(&path, &backup).unwrap();
    std::fs::create_dir(&path).unwrap();
    f.view
        .update(cx, |v, cx| v.apply_developer_enabled(false, cx));
    pump(&f, cx);
    f.view.read_with(cx, |v, _| {
        assert!(!v.developer.enabled);
        assert!(v.developer.service.is_none());
        assert!(v.developer.preference_error);
    });
    assert!(DeveloperPreferences::load_from(&backup).unwrap().enabled);
    std::fs::remove_dir(&path).unwrap();
    std::fs::rename(&backup, &path).unwrap();
    let pref = open_preferences(&f, cx);
    cx.update_window(pref, |_, w, cx| {
        w.scroll(
            "preferences-content",
            ScrollDelta::Pixels(point(px(0.), px(-3000.))),
            cx,
        );
    })
    .unwrap();
    pump(&f, cx);
    click_preference(&f, "developer-preference-retry", cx);
    pump(&f, cx);
    assert!(!DeveloperPreferences::load_from(&path).unwrap().enabled);
    f.view.read_with(cx, |v, _| {
        assert!(!v.developer.enabled);
        assert!(v.developer.service.is_none());
        assert!(!v.developer.preference_error);
    });
}

#[gpui_kit::test]
fn developer_applied_preference_with_durability_warning_starts_once(cx: &mut TestAppContext) {
    let f = fixture(cx);
    f.view.update(cx, |v, cx| {
        v.developer_preference_saved(
            true,
            Ok(crate::developer::PreferenceSave::DurabilityUnconfirmed),
            cx,
        );
    });
    pump(&f, cx);
    let capture = f.view.read_with(cx, |v, _| {
        assert!(v.developer.enabled);
        assert!(!v.developer.preference_error);
        assert!(v.developer.preference_durability_warning);
        v.developer.service.as_ref().unwrap().status().capture_id
    });
    let pref = open_preferences(&f, cx);
    cx.update_window(pref, |_, w, cx| {
        w.scroll(
            "preferences-content",
            ScrollDelta::Pixels(point(px(0.), px(-3000.))),
            cx,
        );
    })
    .unwrap();
    pump(&f, cx);
    cx.update_window(pref, |_, w, _| {
        assert!(w.find("developer-preference-durability").visible());
    })
    .unwrap();
    click_preference(&f, "developer-preference-retry", cx);
    pump(&f, cx);
    f.view.read_with(cx, |v, _| {
        assert!(v.developer.enabled);
        assert!(!v.developer.preference_durability_warning);
        assert_eq!(
            v.developer.service.as_ref().unwrap().status().capture_id,
            capture
        );
    });
    assert!(
        DeveloperPreferences::load_from(&f.directory.path().join("developer-mode.json"))
            .unwrap()
            .enabled
    );
}

#[gpui_kit::test]
fn developer_submitted_text_is_frozen_until_definite_failure(cx: &mut TestAppContext) {
    let select_all = if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    };
    for outcome in ["failed", "handed_off", "unknown"] {
        let f = fixture(cx);
        enable(&f, cx);
        let mut stream = pair(&f, cx);
        pick_open(&f, cx);
        cx.update_window(f.window, |_, w, cx| {
            w.click("developer-feedback-input", cx);
            w.input("Request A", cx);
            w.click("developer-send", cx);
            w.click("developer-feedback-input", cx);
            w.press(select_all, cx);
            w.input("Request B", cx);
            w.press("backspace", cx);
        })
        .unwrap();
        let feedback = read_frame(&mut stream);
        assert_eq!(feedback["feedback"]["text"], "Request A");
        assert_eq!(
            f.view
                .read_with(cx, |v, cx| v.developer.draft_text(cx))
                .as_deref(),
            Some("Request A")
        );
        if outcome == "unknown" {
            drop(stream);
        } else {
            write_frame(
                &mut stream,
                serde_json::json!({"v":1,"id":feedback["id"],"type":"ack","feedback_id":feedback["id"],"outcome":outcome}),
            );
        }
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            pump(&f, cx);
            if cx
                .update_window(f.window, |_, w, _| {
                    w.try_find("developer-feedback-status").is_some()
                })
                .unwrap()
            {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "delivery status did not reach editor"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        cx.update_window(f.window, |_, w, cx| {
            w.click("developer-feedback-input", cx);
            w.press(select_all, cx);
            w.input("Request B", cx);
        })
        .unwrap();
        assert_eq!(
            f.view
                .read_with(cx, |v, cx| v.developer.draft_text(cx))
                .as_deref(),
            Some(if outcome == "failed" {
                "Request B"
            } else {
                "Request A"
            })
        );
    }
}

#[gpui_kit::test]
fn developer_picker_freezes_safe_target_without_original_action(cx: &mut TestAppContext) {
    let f = fixture(cx);
    enable(&f, cx);
    let _connection = pair(&f, cx);
    pump(&f, cx);
    pick_open(&f, cx);
    f.view.read_with(cx, |v, _| {
        let target = v
            .developer
            .selected_target()
            .expect("picker must select Open");
        assert_eq!(target.id, "open");
        assert_eq!(target.target_kind, TargetKind::Element);
        assert!(target.window_id.starts_with("reader:"));
        assert!(target.bounds.width > 0.);
        assert!(v.reader.book.is_none());
    });
    cx.update_window(f.window, |_, w, cx| {
        assert!(w.try_find("developer-feedback-input").is_some());
        w.press("escape", cx);
    })
    .unwrap();
    pump(&f, cx);
    f.view.read_with(cx, |v, _| assert!(!v.developer.busy()));
}
#[gpui_kit::test]
fn developer_preferences_selects_without_changing_preference(cx: &mut TestAppContext) {
    let f = fixture(cx);
    enable(&f, cx);
    let pref = open_preferences(&f, cx);
    cx.update_window(pref, |_, w, cx| {
        w.scroll(
            "preferences-content",
            ScrollDelta::Pixels(point(px(0.), px(-3000.))),
            cx,
        )
    })
    .unwrap();
    pump(&f, cx);
    click_preference(&f, "developer-select", cx);
    cx.update_window(pref, |_, w, cx| {
        w.scroll(
            "preferences-content",
            ScrollDelta::Pixels(point(px(0.), px(3000.))),
            cx,
        )
    })
    .unwrap();
    pump(&f, cx);
    click_preference(&f, "reading-direction-ltr", cx);
    pump(&f, cx);
    f.view.read_with(cx, |v, _| {
        assert!(v.reader.settings.preferences.rtl);
        let target = v.developer.selected_target().unwrap();
        assert_eq!(target.id, "reading-direction-ltr");
        assert!(target.window_id.starts_with("preferences:"));
    });
}
#[gpui_kit::test]
fn developer_bridge_feedback_handoff_is_not_reported_as_completion(cx: &mut TestAppContext) {
    let f = fixture(cx);
    enable(&f, cx);
    let mut stream = pair(&f, cx);
    pick_open(&f, cx);
    cx.update_window(f.window, |_, w, cx| {
        w.click("developer-feedback-input", cx);
        w.input("Make this easier to find", cx);
        w.click("developer-send", cx);
    })
    .unwrap();
    let feedback = read_frame(&mut stream);
    assert_eq!(feedback["type"], "feedback");
    assert_eq!(feedback["feedback"]["session_id"], "test-session");
    assert_eq!(feedback["feedback"]["target"]["id"], "open");
    assert_eq!(feedback["feedback"]["text"], "Make this easier to find");
    write_frame(
        &mut stream,
        serde_json::json!({"v":1,"id":feedback["id"],"type":"ack","feedback_id":feedback["id"],"outcome":"handed_off"}),
    );
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        pump(&f, cx);
        let visible = cx
            .update_window(f.window, |_, w, _| {
                w.try_find("developer-feedback-status").is_some()
            })
            .unwrap();
        if visible {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "acknowledgment must reach the dialog"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    cx.update_window(f.window, |_, w, _| {
        let node = w.find("developer-feedback-status");
        assert!(node.visible());
    })
    .unwrap();
}
#[gpui_kit::test]
fn developer_unpaired_send_keeps_draft_and_enter_adds_line(cx: &mut TestAppContext) {
    let f = fixture(cx);
    enable(&f, cx);
    let connection = pair(&f, cx);
    pick_open(&f, cx);
    drop(connection);
    wait_for(&f, cx, |view| {
        view.developer.state_text() == Text::DeveloperWaiting
    });
    cx.update_window(f.window, |_, w, cx| {
        w.click("developer-feedback-input", cx);
        w.input("First", cx);
        w.press("enter", cx);
        w.input("Second", cx);
        w.click("developer-send", cx);
    })
    .unwrap();
    pump(&f, cx);
    f.view.read_with(cx, |v, cx| {
        assert!(v.developer.draft_text(cx).unwrap().contains('\n'))
    });
    cx.update_window(f.window, |_, w, _| {
        assert!(w.find("developer-feedback-status").visible())
    })
    .unwrap();
    f.view
        .read_with(cx, |v, _| assert!(v.developer.selected_target().is_some()));
}
