//! Visual geometry and painted-text checks, separate from accessibility labels.

use super::*;

fn painted_text(window: &Window, id: &'static str, expected: &str) {
    let id: gpui_kit::ElementId = id.into();
    assert!(
        gpui_kit::base::test_support::texts(window)
            .iter()
            .any(|text| { text.path().contains(&id) && text.visible() && text.text() == expected }),
        "{id:?} must paint {expected:?}, not only expose an accessible label"
    );
}

#[gpui_kit::test]
fn theme_follows_the_system_without_changing_the_reading_background(cx: &mut TestAppContext) {
    use gpui_kit::WindowAppearance::{Dark, Light};

    let fixture = fixture(cx);
    fixture.view.update(cx, |view, _| {
        view.reader.settings.preferences.background = Background::Paper
    });
    for (appearance, background, action) in
        [(Dark, 0x141416, 0xe4e4e7), (Light, 0xffffff, 0x283442)]
    {
        cx.update(|cx| {
            sync_reader_theme(appearance, cx);
            let theme = cx.theme();
            assert_eq!(theme.background, gpui_kit::rgb(background).into());
            assert_eq!(theme.primary, gpui_kit::rgb(action).into());
            assert_eq!(theme.primary_foreground, theme.background);
            assert_eq!(theme.slider_bar, theme.primary);
            assert_eq!(
                fixture.view.read(cx).reader.settings.preferences.background,
                Background::Paper
            );
        });
        render_windows(&fixture, cx);
    }
}

#[gpui_kit::test]
fn visual_chrome_dimensions_and_status_center_survive_sizes_and_locales(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "visual-layout", 3)])
        .unwrap();
    pump(&fixture, cx);
    for language in Language::ALL {
        cx.update_window(fixture.window, |_, window, cx| {
            fixture
                .view
                .update(cx, |view, cx| view.set_language(language, window, cx));
        })
        .unwrap();
        for (width, height) in [(1280., 800.), (960., 640.), (800., 540.)] {
            cx.update_window(fixture.window, |_, window, cx| {
                window.resize(size(px(width), px(height)));
                window.bounds_changed(cx);
            })
            .unwrap();
            pump(&fixture, cx);
            cx.update_window(fixture.window, |_, window, _| {
                let toolbar = window.find("reader-toolbar").bounds();
                let status = window.find("reader-status").bounds();
                let navigation = window.find("status-navigation").bounds();
                assert_eq!(toolbar.top(), px(0.));
                assert_eq!(toolbar.size.height, px(TOOLBAR_HEIGHT));
                assert_eq!(status.size.height, px(STATUS_HEIGHT + 1.));
                assert!((navigation.center().x - px(width / 2.)).abs() < px(1.));
                assert!(navigation.left() >= status.left() && navigation.right() <= status.right());
                for (id, text) in [("next", Text::NextPage), ("previous", Text::PreviousPage)] {
                    painted_text(window, id, language.text(text));
                    assert_eq!(window.find(id).bounds().size.height, px(CONTROL_HEIGHT));
                }
                painted_text(window, "zoom-trigger", language.text(Text::FitWindow));
                painted_text(window, "zoom-trigger", "100%");
                painted_text(window, "reading-progress", "33%");
                let progress = language.format(Text::ReadProgress, &[("percent", "33".into())]);
                assert_eq!(
                    window.find("reading-progress").label(),
                    Some(progress.as_str())
                );
                let texts = gpui_kit::base::test_support::texts(window);
                for (id, label) in [
                    ("open", Text::Open),
                    ("mode-single", Text::SinglePage),
                    ("mode-spread", Text::TwoPages),
                    ("mode-continuous", Text::Continuous),
                ] {
                    assert_eq!(window.find(id).label(), Some(language.text(label)));
                    let element_id: gpui_kit::ElementId = id.into();
                    assert!(
                        texts
                            .iter()
                            .all(|text| !text.path().contains(&element_id) || !text.visible()),
                        "{id} must be icon-only, with no painted label"
                    );
                }
                for id in [
                    "main-menu",
                    "browser-toggle",
                    "open",
                    "sidebar-toggle",
                    "mode-single",
                    "mode-spread",
                    "mode-continuous",
                    "inspector-toggle",
                    "bookmark",
                    "fullscreen",
                    "preferences",
                ] {
                    assert_eq!(
                        window.find(id).bounds().size,
                        size(px(CONTROL_HEIGHT), px(CONTROL_HEIGHT))
                    );
                }
                painted_text(
                    window,
                    "direction",
                    language.text(if width < 960. {
                        Text::CompactRtl
                    } else {
                        Text::DirectionRtl
                    }),
                );
                assert_eq!(
                    window.find("expand-sidebar").label(),
                    Some(language.text(Text::ExpandSidebar))
                );
                assert_eq!(window.find("sidebar").bounds().size.width, px(RAIL_WIDTH));
            })
            .unwrap();
        }
        cx.update_window(fixture.window, |_, window, cx| {
            window.resize(size(px(1280.), px(800.)));
            window.bounds_changed(cx);
        })
        .unwrap();
        pump(&fixture, cx);
    }
}

#[gpui_kit::test]
fn spread_range_uses_the_committed_start_page_in_both_directions(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "沿海線", 24)])
        .unwrap();
    pump(&fixture, cx);
    let assert_position = |window: &Window, start: &str, end: Option<&str>, label| {
        assert_eq!(window.find("page-input").value(), Some(start));
        assert_eq!(
            window.find("page-input").label(),
            Some(Language::TraditionalChinese.text(label))
        );
        painted_text(window, "status-navigation", "/ 24");
        if let Some(end) = end {
            painted_text(window, "spread-end", end);
        } else {
            assert!(window.try_find("spread-end").is_none());
        }
    };
    cx.update_window(fixture.window, |_, window, cx| {
        assert_position(window, "1", None, Text::PageNumber);
        window.click("mode-spread", cx);
        assert_position(window, "1", Some("–2"), Text::SpreadStart);
        window.click("page-input", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.input("12", cx);
        assert_eq!(window.find("page-input").value(), Some("12"));
        assert!(
            !window
                .try_find("spread-end")
                .is_some_and(|end| end.visible())
        );
        painted_text(window, "status-navigation", "/ 24");
        window.press("enter", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        assert_position(window, "12", Some("–13"), Text::SpreadStart);
        painted_text(window, "reading-progress", "50%");
        assert_eq!(
            window.find("reading-progress").label(),
            Some("閱讀進度 50%")
        );
        window.press("d", cx);
        assert_position(window, "12", Some("–13"), Text::SpreadStart);
        window.click("next", cx);
        assert_position(window, "14", Some("–15"), Text::SpreadStart);
        assert_eq!(window.find("status-message").label(), Some("沿海線"));
        window.click("mode-continuous", cx);
        assert_position(window, "14", None, Text::PageNumber);
        window.click("mode-spread", cx);
        window.press("end", cx);
        assert_position(window, "24", None, Text::PageNumber);
    })
    .unwrap();
}

#[gpui_kit::test]
fn spread_page_entry_selects_once_and_discards_unsubmitted_changes(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "沿海線", 24)])
        .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("mode-spread", cx);
        fixture
            .view
            .update(cx, |view, cx| view.navigate(11, window, cx));
    })
    .unwrap();
    pump(&fixture, cx);

    for cancel in ["viewer", "escape", "tab"] {
        let controls =
            |window: &Window| ["next", "page-input", "previous"].map(|id| window.find(id).bounds());
        let before = cx
            .update_window(fixture.window, |_, window, cx| {
                window.click("page-input", cx);
                controls(window)
            })
            .unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            let input = fixture.view.read(cx).page_input.clone();
            assert_eq!(input.read(cx).selected_range(), 0..2);
            painted_text(window, "spread-end", "–13");
            if cancel == "viewer" {
                window.click("page-input", cx);
                assert!(input.read(cx).selected_range().is_empty());
                window.press("right", cx);
                window.press("backspace", cx);
                window.input("8", cx);
            } else {
                window.input("18", cx);
            }
        })
        .unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            assert_eq!(window.find("page-input").value(), Some("18"));
            assert!(
                !window
                    .try_find("spread-end")
                    .is_some_and(|end| end.visible())
            );
            painted_text(window, "status-navigation", "/ 24");
            painted_text(window, "reading-progress", "50%");
            assert_eq!(controls(window), before);
            assert_eq!(fixture.view.read(cx).reader.current, 11);
            if cancel == "viewer" {
                window.click("viewer", cx);
            } else {
                window.press(cancel, cx);
            }
        })
        .unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            assert_eq!(window.find("page-input").value(), Some("12"), "{cancel}");
            assert_eq!(window.find("page-input").focused(), Some(false));
            painted_text(window, "spread-end", "–13");
            assert_eq!(fixture.view.read(cx).reader.current, 11);
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn panel_tabs_show_translated_labels_at_minimum_widths(cx: &mut TestAppContext) {
    let mut settings = AppSettings::default();
    settings.preferences.panel_layout.sidebar_width = 216;
    settings.preferences.panel_layout.inspector_width = 240;
    settings.preferences.panel_layout.inspector_visible = true;
    let fixture = fixture_with_settings(cx, settings);
    fixture
        .sender
        .send(vec![book(&fixture, "panel-tabs", 2)])
        .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.resize(size(px(800.), px(540.)));
        window.bounds_changed(cx);
        window.click("expand-sidebar", cx);
    })
    .unwrap();
    for language in Language::ALL {
        cx.update_window(fixture.window, |_, window, cx| {
            fixture
                .view
                .update(cx, |view, cx| view.set_language(language, window, cx));
        })
        .unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            painted_text(
                window,
                "sidebar-heading",
                language.text(Text::ContentNavigation),
            );
            for (id, text, container) in [
                ("檔案", Text::File, "sidebar"),
                ("縮圖", Text::Thumbnails, "sidebar"),
                ("最近開啟", Text::RecentTab, "sidebar"),
                ("inspector-image", Text::ImageTab, "inspector"),
                ("inspector-browser", Text::BrowserTab, "inspector"),
                ("inspector-playback", Text::PlaybackTab, "inspector"),
            ] {
                painted_text(window, id, language.text(text));
                let bounds = window.find(id).bounds();
                let panel = window.find(container).bounds();
                assert!(
                    bounds.left() >= panel.left() && bounds.right() <= panel.right(),
                    "{language:?}: {id} {bounds:?} outside {panel:?}"
                );
            }
            window.click("檔案", cx);
            assert!(window.try_find("sidebar-heading").is_none());
            assert_eq!(
                window.find("sidebar-tabs").label(),
                Some(language.text(Text::ContentNavigation))
            );
            assert!(window.try_find("sidebar-book-title").is_none());
            let collapse = window.find("collapse-sidebar").bounds();
            assert!(collapse.right() <= window.find("sidebar").bounds().right());
            let mut right = window.find("sidebar").bounds().left();
            for (id, label) in [
                ("檔案", Text::File),
                ("縮圖", Text::Thumbnails),
                ("最近開啟", Text::RecentTab),
            ] {
                painted_text(window, id, language.text(label));
                let tab = window.find(id).bounds();
                assert_eq!(tab.center().y, collapse.center().y);
                assert!(tab.left() >= right && tab.right() <= collapse.left());
                right = tab.right();
            }
            painted_text(window, "status-reading", language.text(Text::FilesReading));
            let title = window.find("status-message");
            assert_eq!(title.label(), Some("panel-tabs"));
            assert!(window.find("status-reading").bounds().right() <= title.bounds().left());
            assert!(title.bounds().right() <= window.find("status-navigation").bounds().left());
            for id in ["最近開啟", "縮圖"] {
                window.click(id, cx);
                assert!(window.find("sidebar-heading").visible());
                assert!(window.find("sidebar-book-title").visible());
                assert!(window.try_find("status-reading").is_none());
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn files_header_and_reading_prefix_follow_the_current_book_and_status(cx: &mut TestAppContext) {
    let mut settings = AppSettings::default();
    settings.preferences.sidebar_mode = SidebarMode::Files;
    let fixture = fixture_with_settings(cx, settings);
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, _| {
        assert!(window.find("sidebar-tabs").visible());
        for id in ["sidebar-heading", "collapse-sidebar", "status-reading"] {
            assert!(window.try_find(id).is_none());
        }
    })
    .unwrap();
    fixture
        .sender
        .send(vec![book(&fixture, "comic", 2)])
        .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("collapse-sidebar", cx);
        assert!(window.find("expand-sidebar").visible());
        assert!(window.try_find("status-reading").is_none());
        window.click("expand-sidebar", cx);
        window.click("檔案", cx);
        assert!(window.find("status-reading").visible());
        window.click("bookmark", cx);
        assert!(window.try_find("status-reading").is_none());
        assert_eq!(
            window.find("status-message").label(),
            Some("Bookmark: page 1")
        );
        fixture
            .view
            .update(cx, |view, cx| view.set_error("missing", cx));
        window.render_frame(cx);
        assert!(window.try_find("status-reading").is_none());
        assert_eq!(
            window.find("status-message").label(),
            Some("Error: missing")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn visual_direction_values_and_background_choices_are_visible_and_do_not_reset_preferences(
    cx: &mut TestAppContext,
) {
    let mut settings = AppSettings::default();
    settings.preferences.sidebar_mode = SidebarMode::Recent;
    settings.preferences.panel_layout.inspector_visible = true;
    settings.preferences.background = Background::Paper;
    let fixture = fixture_with_settings(cx, settings);
    pump(&fixture, cx);
    for language in Language::ALL {
        cx.update_window(fixture.window, |_, window, cx| {
            fixture
                .view
                .update(cx, |view, cx| view.set_language(language, window, cx));
        })
        .unwrap();
        let preferences = open_preferences(&fixture, cx);
        for (rtl, id, text) in [
            (false, "reading-direction-ltr", Text::DirectionLtr),
            (true, "reading-direction-rtl", Text::DirectionRtl),
        ] {
            click_preference(&fixture, id, cx);
            cx.update_window(preferences, |_, window, cx| {
                window.render_frame(cx);
                painted_text(window, id, language.text(text));
                assert_eq!(window.find("reading-direction-rtl").checked(), Some(rtl));
                assert_eq!(window.find("reading-direction-ltr").checked(), Some(!rtl));
            })
            .unwrap();
            let epoch = fixture.view.read_with(cx, |view, _| {
                assert_eq!(view.reader.settings.preferences.rtl, rtl);
                view.save_epoch.load(Ordering::SeqCst)
            });
            click_preference(&fixture, id, cx);
            fixture.view.read_with(cx, |view, _| {
                assert_eq!(view.reader.settings.preferences.rtl, rtl);
                assert_eq!(view.save_epoch.load(Ordering::SeqCst), epoch);
            });
            cx.update_window(fixture.window, |_, window, _| {
                painted_text(window, "direction", direction_label(language, rtl));
            })
            .unwrap();
        }
        for (background, id, text) in [
            (Background::Black, "黑色", Text::Black),
            (Background::Gray, "深灰", Text::Gray),
            (Background::Paper, "紙色", Text::Paper),
        ] {
            click_preference(&fixture, id, cx);
            cx.update_window(preferences, |_, window, cx| {
                window.render_frame(cx);
                painted_text(window, id, language.text(text));
                for (choice, value) in [
                    ("黑色", Background::Black),
                    ("深灰", Background::Gray),
                    ("紙色", Background::Paper),
                ] {
                    assert_eq!(window.find(choice).checked(), Some(value == background));
                }
            })
            .unwrap();
            fixture.view.read_with(cx, |view, _| {
                assert_eq!(view.reader.settings.preferences.background, background);
                assert_eq!(
                    view.reader.settings.preferences.sidebar_mode,
                    SidebarMode::Recent
                );
            });
        }
        cx.update_window(fixture.window, |_, window, cx| {
            window.click("inspector-image", cx);
            painted_text(
                window,
                "inspector-content",
                language.text(Text::FiltersScope),
            );
            let prefs = &fixture.view.read(cx).reader.settings.preferences;
            assert_eq!(prefs.background, Background::Paper);
            assert_eq!(prefs.sidebar_mode, SidebarMode::Recent);
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn visual_original_pages_center_without_changing_scale(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "visual-centering", 1)])
        .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.press("1", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        let view = fixture.view.read(cx);
        let book = view.reader.book.as_ref().unwrap();
        let page = window
            .find(SharedString::from(format!(
                "page:{}:{}",
                book.path.display(),
                book.pages[0].name
            )))
            .bounds();
        let viewer = window.find("viewer").bounds();
        assert_eq!(page.size, size(px(128.), px(208.)));
        assert!((page.center().x - viewer.center().x).abs() < px(1.));
        assert!((page.center().y - viewer.center().y).abs() < px(1.));
        assert_eq!(view.effective_scale(), Some(1.));
    })
    .unwrap();
}
