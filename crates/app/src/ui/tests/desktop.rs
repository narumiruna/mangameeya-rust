//! Native desktop layout and event regressions for the approved efficiency plan.

use super::*;
use gpui_kit::{Modifiers, PlatformInput, ScrollDelta, ScrollEvent, test::TestEventExt};

const SIZES: [(f32, f32); 3] = [(1280., 800.), (960., 640.), (800., 540.)];
const MODES: [(&str, ReadingMode); 3] = [
    ("mode-single", ReadingMode::Single),
    ("mode-spread", ReadingMode::Spread),
    ("mode-continuous", ReadingMode::Continuous),
];
const TABS: [(&str, InspectorTab); 2] = [
    ("inspector-image", InspectorTab::Image),
    ("inspector-playback", InspectorTab::Playback),
];

fn replace_input(window: &mut Window, id: &'static str, draft: &str, cx: &mut App) {
    window.click(id, cx);
    window.press(
        if cfg!(target_os = "macos") {
            "cmd-a"
        } else {
            "ctrl-a"
        },
        cx,
    );
    window.input(draft, cx);
    assert_eq!(window.find(id).value(), Some(draft));
}

fn progress_label(percent: u32) -> String {
    Language::TraditionalChinese.format(Text::ReadProgress, &[("percent", percent.to_string())])
}

fn resize(fixture: &Fixture, width: f32, height: f32, cx: &mut TestAppContext) {
    cx.update_window(fixture.window, |_, window, cx| {
        window.resize(size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .unwrap();
    pump(fixture, cx);
}

fn inside(inner: Bounds<Pixels>, outer: Bounds<Pixels>) {
    assert!(
        inner.size.width > px(0.)
            && inner.size.height > px(0.)
            && inner.left() >= outer.left() - px(0.5)
            && inner.top() >= outer.top() - px(0.5)
            && inner.right() <= outer.right() + px(0.5)
            && inner.bottom() <= outer.bottom() + px(0.5),
        "{inner:?} must be inside {outer:?}"
    );
}

fn disjoint(a: Bounds<Pixels>, b: Bounds<Pixels>) {
    assert!(
        a.right() <= b.left() + px(0.5)
            || b.right() <= a.left() + px(0.5)
            || a.bottom() <= b.top() + px(0.5)
            || b.bottom() <= a.top() + px(0.5),
        "controls overlap: {a:?} and {b:?}"
    );
}

fn distinct_controls(window: &Window, ids: &[&'static str], bounds: Bounds<Pixels>) {
    let controls: Vec<_> = ids
        .iter()
        .map(|id| {
            let control = window.find(*id);
            assert!(control.visible(), "{id} must be visible");
            assert!(
                !control.label().unwrap_or_default().is_empty(),
                "{id} needs an accessible name"
            );
            inside(control.bounds(), bounds);
            control.bounds()
        })
        .collect();
    for (index, first) in controls.iter().enumerate() {
        for second in &controls[index + 1..] {
            disjoint(*first, *second);
        }
    }
}

fn assert_layout(window: &Window) {
    let viewport = Bounds::new(Default::default(), window.viewport_size());
    let viewer = window.find("viewer").bounds();
    assert!(viewer.size.width >= px(280.), "reader width: {viewer:?}");
    inside(viewer, viewport);
    let toolbar = window.find("reader-toolbar").bounds();
    let status = window.find("reader-status").bounds();
    inside(toolbar, viewport);
    inside(status, viewport);
    disjoint(toolbar, viewer);
    disjoint(status, viewer);
    distinct_controls(
        window,
        &[
            "main-menu",
            "open",
            "sidebar-toggle",
            "browser-toggle",
            "mode-single",
            "mode-spread",
            "mode-continuous",
            "zoom-trigger",
            "direction",
            "bookmark",
            "inspector-toggle",
            "fullscreen",
            "preferences",
        ],
        toolbar,
    );
    distinct_controls(
        window,
        &[
            "previous",
            "page-input",
            "next",
            "reading-progress",
            "info-trigger",
        ],
        status,
    );
    for id in ["previous", "next", "page-input", "zoom-trigger"] {
        assert_eq!(
            window.find_all(id).len(),
            1,
            "{id} must have one entry point"
        );
    }
    if let Some(sidebar) = window.try_find("sidebar") {
        inside(sidebar.bounds(), viewport);
        disjoint(sidebar.bounds(), viewer);
        if let Some(expand) = window.try_find("expand-sidebar") {
            inside(expand.bounds(), sidebar.bounds());
            assert_eq!(sidebar.bounds().size.width, px(RAIL_WIDTH));
        } else {
            distinct_controls(window, &["檔案", "縮圖", "最近開啟"], sidebar.bounds());
        }
    }
    if let Some(inspector) = window.try_find("inspector") {
        inside(inspector.bounds(), viewport);
        disjoint(inspector.bounds(), viewer);
        distinct_controls(
            window,
            &["inspector-image", "inspector-playback"],
            inspector.bounds(),
        );
        if let Some(sidebar) = window.try_find("sidebar") {
            disjoint(sidebar.bounds(), inspector.bounds());
        }
    }
}

fn drag_panel(window: &mut Window, left: bool, delta: f32, cx: &mut App) {
    let viewer = window.find("viewer").bounds();
    let x = if left {
        (window.find("sidebar").bounds().right() + viewer.left()) / 2.
    } else {
        (viewer.right() + window.find("inspector").bounds().left()) / 2.
    };
    let start = point(x, viewer.center().y);
    window.drag(start, point(x + px(delta), start.y), cx);
}

fn click_recursive(window: &mut Window, language: Language, cx: &mut App) {
    reader_menu::open_menu_section(window, language.text(Text::File), cx);
    reader_menu::click_submenu_item(window, language.text(Text::IncludeSubfolders), cx);
}

fn ctrl_wheel(window: &mut Window, position: gpui_kit::Point<Pixels>, cx: &mut App) {
    window.dispatch_event(
        PlatformInput::Scroll(ScrollEvent {
            position,
            delta: ScrollDelta::Lines(point(0., 2.)),
            modifiers: Modifiers {
                control: true,
                ..Default::default()
            },
            ..Default::default()
        }),
        cx,
    );
    window.render_frame(cx);
    window.dispatch_event(
        PlatformInput::ModifiersChanged(gpui_kit::ModifiersChangedEvent::default()),
        cx,
    );
}

#[gpui_kit::test]
fn fullscreen_status_overlays_the_book_without_moving_the_pages_or_sidebar(
    cx: &mut TestAppContext,
) {
    let fixture = fixture_with_settings(cx, AppSettings::default());
    fixture
        .sender
        .send(vec![book(&fixture, "fullscreen", 24)])
        .unwrap();
    pump(&fixture, cx);
    for ((width, height), mode) in
        SIZES
            .into_iter()
            .zip(["mode-spread", "mode-single", "mode-continuous"])
    {
        resize(&fixture, width, height, cx);
        let (before, status) = cx
            .update_window(fixture.window, |_, window, cx| {
                window.click(mode, cx);
                let before = window.find("viewer").bounds();
                let toolbar = window.find("reader-toolbar").bounds();
                let sidebar = window.try_find("sidebar").map(|s| s.bounds().size.width);
                window.press("f11", cx);
                let viewer = window.find("viewer").bounds();
                assert_eq!(viewer.bottom(), px(height));
                assert_eq!(viewer.top(), before.top());
                assert_eq!(
                    viewer.size.height - before.size.height,
                    px(STATUS_HEIGHT + 1.)
                );
                assert_eq!(window.find("reader-toolbar").bounds(), toolbar);
                assert_eq!(
                    window.try_find("sidebar").map(|s| s.bounds().size.width),
                    sidebar
                );
                let near = point(viewer.center().x, px(height - 24.));
                window.pointer_move(near, None, cx);
                assert!(window.find("page-input").bounds().top() >= px(height));
                let edge = point(viewer.left() + px(9.), px(height - 5.));
                window.pointer_move(edge, None, cx);
                let status = window.find("reader-status").bounds();
                assert_eq!(status.bottom(), px(height));
                assert_eq!(status.size.height, px(STATUS_HEIGHT + 1.));
                inside(window.find("page-input").bounds(), status);
                assert_eq!(window.find("viewer").bounds(), viewer);
                let zoom = fixture.view.read(cx).reader.zoom;
                ctrl_wheel(window, edge, cx);
                assert_eq!(fixture.view.read(cx).reader.zoom, zoom);
                window.pointer_move(near, None, cx);
                assert_eq!(window.find("reader-status").bounds(), status);
                window.pointer_move(viewer.center(), None, cx);
                assert!(window.find("page-input").bounds().top() >= px(height));
                // A tap in the reveal strip must not also turn a page on the canvas.
                window.pointer_down(edge, MouseButton::Left, cx);
                window.pointer_up(edge, MouseButton::Left, cx);
                (before, status)
            })
            .unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            assert_eq!(fixture.view.read(cx).reader.current, 0);
            assert_eq!(window.find("reader-status").bounds(), status);
            let blank = point(px(6.), status.center().y);
            window.pointer_down(blank, MouseButton::Left, cx);
            window.pointer_up(blank, MouseButton::Left, cx);
            window.pointer_move(before.center(), None, cx);
            assert!(
                window.find("page-input").bounds().top() >= px(height),
                "a click on the bar background must not pin it"
            );
            window.press("escape", cx);
            assert!(!window.is_fullscreen());
            assert_eq!(window.find("viewer").bounds(), before);
            assert_eq!(window.find("reader-status").bounds(), status);
            if mode == "mode-spread" {
                window.click("sidebar-toggle", cx);
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn fullscreen_status_stays_open_for_focus_info_and_slider_drags(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "fullscreen-controls", 24)])
        .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.press("f11", cx);
        window.press("shift-tab", cx);
        assert_eq!(window.find("info-trigger").focused(), Some(true));
        for _ in 0..4 {
            if window.find("page-input").focused() == Some(true) {
                break;
            }
            window.press("shift-tab", cx);
        }
        assert_eq!(window.find("page-input").focused(), Some(true));
        inside(
            window.find("page-input").bounds(),
            window.find("reader-status").bounds(),
        );
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        let viewer = window.find("viewer").bounds();
        let edge = point(viewer.center().x, viewer.bottom() - px(6.));
        window.input("18", cx);
        window.pointer_move(edge, None, cx);
        window.pointer_move(viewer.center(), None, cx);
        assert_eq!(window.find("page-input").value(), Some("18"));
        assert!(window.find("page-input").bounds().bottom() < viewer.bottom());
        window.press("escape", cx);
        assert!(window.is_fullscreen());
        assert!(window.find("page-input").bounds().top() >= viewer.bottom());
        window.pointer_move(edge, None, cx);
        window.click("info-trigger", cx);
        window.pointer_move(viewer.center(), None, cx);
        assert!(
            window.find("info-panel").bounds().bottom()
                <= window.find("reader-status").bounds().top()
        );
        assert!(window.find("info-trigger").bounds().bottom() < viewer.bottom());
        window.press("escape", cx);
        assert!(window.is_fullscreen());
        assert!(window.try_find("info-panel").is_none());
        assert!(window.find("page-input").bounds().top() >= viewer.bottom());
        window.pointer_move(edge, None, cx);
        let track = window.find("page-seek").bounds();
        window.pointer_down(track.center(), MouseButton::Left, cx);
        let outside = point(track.center().x, viewer.center().y);
        window.pointer_move(outside, Some(MouseButton::Left), cx);
        assert!(window.try_find("page-preview").is_some());
        assert_eq!(window.find("page-seek").bounds(), track);
        assert_eq!(fixture.view.read(cx).reader.current, 0);
        window.pointer_up(outside, MouseButton::Left, cx);
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        let viewer = window.find("viewer").bounds();
        assert_eq!(fixture.view.read(cx).reader.current, 12);
        assert!(window.find("page-input").bounds().top() >= viewer.bottom());

        window.press("backspace", cx);
        assert_eq!(fixture.view.read(cx).content_mode, ContentMode::Browsing);
        assert_eq!(
            window.find("reader-status").bounds().size.height,
            px(STATUS_HEIGHT + 1.)
        );
        window.press("escape", cx);
        assert!(window.is_fullscreen());
        assert!(window.find("page-input").bounds().top() >= viewer.bottom());
    })
    .unwrap();
}

#[gpui_kit::test]
fn fullscreen_status_can_hide_without_losing_the_error(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "fullscreen-error", 4)])
        .unwrap();
    pump(&fixture, cx);
    let viewer = cx
        .update_window(fixture.window, |_, window, cx| {
            window.press("f11", cx);
            window.find("viewer").bounds()
        })
        .unwrap();
    let edge = point(viewer.center().x, viewer.bottom() - px(5.));
    for action in ["pagedown", "escape", "click"] {
        cx.update_window(fixture.window, |_, window, cx| {
            window.pointer_move(edge, None, cx);
            replace_input(window, "page-input", "bad", cx);
            window.press("enter", cx);
        })
        .unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            window.pointer_move(viewer.center(), None, cx);
            assert!(window.find("status-error-detail").bounds().bottom() <= viewer.bottom());
            let error = fixture.view.read(cx).message.clone();
            if action == "click" {
                window.click("viewer", cx);
            } else {
                window.press(action, cx);
            }
            assert!(window.is_fullscreen(), "{action}");
            assert_eq!(window.find("viewer").bounds(), viewer);
            assert!(window.try_find("status-error-detail").is_none(), "{action}");
            assert!(window.find("page-input").bounds().top() >= viewer.bottom());
            assert_eq!(fixture.view.read(cx).reader.current, 1);
            window.pointer_move(edge, None, cx);
            assert_eq!(window.find("status-message").label(), Some(error.as_str()));
            assert!(window.try_find("status-error-detail").is_some());
            window.pointer_move(viewer.center(), None, cx);
            assert!(window.find("page-input").bounds().top() >= viewer.bottom());
        })
        .unwrap();
    }
    cx.update_window(fixture.window, |_, window, cx| {
        window.press("escape", cx);
        assert!(!window.is_fullscreen());
        assert!(window.try_find("status-error-detail").is_some());
    })
    .unwrap();
}

#[gpui_kit::test]
fn fullscreen_status_leaves_the_horizontal_scrollbar_reachable(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "wide-page", 3)])
        .unwrap();
    resize(&fixture, 800., 540., cx);
    cx.update_window(fixture.window, |_, window, cx| window.press("f11", cx))
        .unwrap();
    for mode in ["mode-single", "mode-continuous"] {
        cx.update_window(fixture.window, |_, window, cx| {
            window.click(mode, cx);
            fixture
                .view
                .update(cx, |view, cx| view.apply_zoom(8., window, cx));
        })
        .unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            let view = fixture.view.read(cx);
            let handle = if mode == "mode-single" {
                &view.paged_scroll
            } else {
                &view.horizontal_scroll
            }
            .clone();
            let viewer = window.find("viewer").bounds();
            let track = point(
                viewer.right() - px(36.),
                viewer.bottom() - px(STATUS_REVEAL_HEIGHT + 4.),
            );
            window.pointer_move(track, None, cx);
            window.pointer_down(track, MouseButton::Left, cx);
            window.pointer_up(track, MouseButton::Left, cx);
            assert!(handle.offset().x < px(0.), "{mode} {:?}", handle.offset());
            assert!(window.find("page-input").bounds().top() >= viewer.bottom());
            assert_eq!(fixture.view.read(cx).reader.current, 0);
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn desktop_all_locales_sizes_and_tabs_keep_controls_and_reader_separate(cx: &mut TestAppContext) {
    let mut settings = AppSettings::default();
    settings.preferences.panel_layout.inspector_visible = true;
    let fixture = fixture_with_settings(cx, settings);
    let path = book(&fixture, "desktop-layout", 6);
    fixture.sender.send(vec![path]).unwrap();
    pump(&fixture, cx);
    for language in Language::ALL {
        resize(&fixture, 1280., 800., cx);
        let preferences = open_preferences(&fixture, cx);
        click_preference(
            &fixture,
            SharedString::from(format!("language-{}", language.code())),
            cx,
        );
        cx.update_window(preferences, |_, window, _| {
            for choice in Language::ALL {
                assert!(
                    window
                        .find(SharedString::from(format!("language-{}", choice.code())))
                        .visible()
                );
            }
        })
        .unwrap();
        for (width, height) in SIZES {
            resize(&fixture, width, height, cx);
            for (id, tab) in TABS {
                cx.update_window(fixture.window, |_, window, cx| {
                    window.click(id, cx);
                    assert_layout(window);
                    assert_eq!(fixture.view.read(cx).inspector_tab, tab);
                    for (choice, selected) in TABS {
                        assert_eq!(window.find(choice).checked(), Some(selected == tab));
                    }
                    for (choice, mode) in MODES {
                        assert_eq!(window.find(choice).role(), Some(gpui_kit::Role::Tab));
                        assert_eq!(
                            window.find(choice).checked(),
                            Some(mode == ReadingMode::Single)
                        );
                    }
                    assert_eq!(
                        window.find("main-menu").label(),
                        Some(language.text(Text::MainMenu))
                    );
                })
                .unwrap();
            }
        }
    }
}

#[gpui_kit::test]
fn desktop_mode_clicks_are_explicit_idempotent_and_preserve_every_fit_and_zoom(
    cx: &mut TestAppContext,
) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "desktop-modes", 6)])
        .unwrap();
    pump(&fixture, cx);
    for (fit_id, fit) in zoom::FIT_CHOICES {
        cx.update_window(fixture.window, |_, window, cx| {
            window.click("zoom-trigger", cx);
            window.click(fit_id, cx);
        })
        .unwrap();
        for (id, mode) in MODES {
            cx.update_window(fixture.window, |_, window, cx| {
                let before = fixture.view.read(cx).reader.zoom;
                for _ in 0..2 {
                    window.click(id, cx);
                    let view = fixture.view.read(cx);
                    assert_eq!(view.reader.settings.preferences.mode, mode);
                    assert_eq!(view.reader.settings.preferences.fit, fit);
                    assert_eq!(view.reader.zoom, before);
                    assert_eq!(view.reader.current, 0);
                    for (choice, selected) in MODES {
                        assert_eq!(window.find(choice).checked(), Some(selected == mode));
                    }
                }
            })
            .unwrap();
        }
    }
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("zoom-trigger", cx)
    })
    .unwrap();
    zoom::submit_draft(&fixture, "175", cx);
    cx.update_window(fixture.window, |_, window, cx| {
        for (id, mode) in MODES {
            window.click(id, cx);
            window.click(id, cx);
            let view = fixture.view.read(cx);
            assert_eq!(view.reader.settings.preferences.mode, mode);
            assert_eq!(view.reader.settings.preferences.fit, FitMode::Custom);
            assert_eq!(view.reader.zoom, 1.75);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn desktop_s_c_d_shortcuts_keep_toggle_direction_and_page_order_semantics(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "desktop-keys", 6)])
        .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("viewer", cx);
        for (key, mode) in [
            ("s", ReadingMode::Spread),
            ("s", ReadingMode::Single),
            ("c", ReadingMode::Continuous),
            ("c", ReadingMode::Single),
        ] {
            window.press(key, cx);
            assert_eq!(fixture.view.read(cx).reader.settings.preferences.mode, mode);
        }
        window.click("mode-spread", cx);
        assert_eq!(fixture.view.read(cx).reader.display_indices(), [1, 0]);
        window.press("left", cx);
        assert_eq!(fixture.view.read(cx).reader.current, 2);
        window.press("right", cx);
        assert_eq!(fixture.view.read(cx).reader.current, 0);
        window.press("d", cx);
        assert!(!fixture.view.read(cx).reader.settings.preferences.rtl);
        assert_eq!(fixture.view.read(cx).reader.display_indices(), [0, 1]);
        window.press("right", cx);
        assert_eq!(fixture.view.read(cx).reader.current, 2);
        window.press("left", cx);
        assert_eq!(fixture.view.read(cx).reader.current, 0);
        window.click("direction", cx);
        assert!(fixture.view.read(cx).reader.settings.preferences.rtl);
        window.click("next", cx);
        assert_eq!(fixture.view.read(cx).reader.current, 2);
        window.click("previous", cx);
        assert_eq!(fixture.view.read(cx).reader.current, 0);
    })
    .unwrap();
}

#[gpui_kit::test]
fn desktop_panels_resize_independently_persist_and_restore_in_a_new_view(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    pump(&fixture, cx);
    let identity = fixture
        .view
        .read_with(cx, |view, _| view.panel_state.entity_id());
    cx.update_window(fixture.window, |_, window, cx| {
        assert_eq!(window.find("sidebar").bounds().size.width, px(224.));
        assert_eq!(window.find("inspector").bounds().size.width, px(256.));
        drag_panel(window, true, 48., cx);
        drag_panel(window, false, -44., cx);
    })
    .unwrap();
    pump(&fixture, cx);
    let expected = fixture.view.read_with(cx, |view, _| {
        let layout = view.reader.settings.preferences.panel_layout.clone();
        assert!((271..=273).contains(&layout.sidebar_width), "{layout:?}");
        assert!((299..=301).contains(&layout.inspector_width), "{layout:?}");
        layout
    });
    for (toggle, hidden, retained) in [
        ("sidebar-toggle", "sidebar", "inspector"),
        ("inspector-toggle", "inspector", "sidebar"),
    ] {
        cx.update_window(fixture.window, |_, window, cx| {
            let width = window.find(retained).bounds().size.width;
            window.click(toggle, cx);
            assert!(window.try_find(hidden).is_none());
            assert_eq!(window.find(retained).bounds().size.width, width);
            assert_eq!(fixture.view.read(cx).panel_state.entity_id(), identity);
            window.click(toggle, cx);
            assert!(window.find(hidden).visible());
            assert_eq!(
                fixture
                    .view
                    .read(cx)
                    .reader
                    .settings
                    .preferences
                    .panel_layout,
                expected
            );
        })
        .unwrap();
    }
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("sidebar-toggle", cx);
        window.click("inspector-toggle", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    let settings_path = fixture.directory.path().join("settings.json");
    let saved = AppSettings::load_from(&settings_path).unwrap();
    assert!(!saved.preferences.sidebar);
    assert!(!saved.preferences.panel_layout.inspector_visible);
    assert_eq!(
        saved.preferences.panel_layout.sidebar_width,
        expected.sidebar_width
    );
    assert_eq!(
        saved.preferences.panel_layout.inspector_width,
        expected.inspector_width
    );
    cx.update_window(fixture.window, |_, window, _| window.remove_window())
        .unwrap();
    let (sender, launches) = mpsc::channel();
    let (window, view) = cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(1280.), px(800.)),
                ))),
                ..Default::default()
            },
            cx,
            |window, cx| {
                cx.new(|cx| ReaderView::new(saved, settings_path, None, None, launches, window, cx))
            },
        )
        .unwrap()
    });
    fixture.window = window;
    fixture.view = view;
    fixture.sender = sender;
    pump(&fixture, cx);
    cx.update_window(window, |_, window, cx| {
        assert!(window.try_find("sidebar").is_none());
        assert!(window.try_find("inspector").is_none());
        window.click("sidebar-toggle", cx);
        window.click("inspector-toggle", cx);
        assert!(
            (f32::from(window.find("sidebar").bounds().size.width) - expected.sidebar_width as f32)
                .abs()
                < 1.
        );
        assert!(
            (f32::from(window.find("inspector").bounds().size.width)
                - expected.inspector_width as f32)
                .abs()
                < 1.
        );
        assert_eq!(fixture.view.read(cx).inspector_tab, InspectorTab::Image);
    })
    .unwrap();
}

#[gpui_kit::test]
fn desktop_window_limits_restore_preferences_and_drag_limits_keep_reader_minimum(
    cx: &mut TestAppContext,
) {
    let mut settings = AppSettings::default();
    settings.preferences.panel_layout.inspector_visible = true;
    settings.preferences.panel_layout.sidebar_width = 320;
    settings.preferences.panel_layout.inspector_width = 360;
    let fixture = fixture_with_settings(cx, settings);
    pump(&fixture, cx);
    let path = fixture.directory.path().join("settings.json");
    cx.update_window(fixture.window, |_, _, cx| {
        fixture
            .view
            .update(cx, |view, _| view.flush_settings().unwrap())
    })
    .unwrap();
    let original = std::fs::read(&path).unwrap();
    for (width, height) in [(960., 640.), (800., 540.), (1280., 800.)] {
        resize(&fixture, width, height, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            assert_layout(window);
            let layout = &fixture
                .view
                .read(cx)
                .reader
                .settings
                .preferences
                .panel_layout;
            assert_eq!((layout.sidebar_width, layout.inspector_width), (320, 360));
            let right = window.find("inspector").bounds().size.width;
            let left = window.find("sidebar").bounds().size.width;
            if width == 960. {
                assert!(
                    (f32::from(left) - 320.).abs() < 1.,
                    "right must shrink first"
                );
                assert!(right < px(360.));
            } else if width == 800. {
                assert!((f32::from(right) - 240.).abs() < 1.);
                assert!((px(216.)..px(320.)).contains(&left));
            } else {
                assert_eq!((left, right), (px(320.), px(360.)));
            }
        })
        .unwrap();
        assert_eq!(
            std::fs::read(&path).unwrap(),
            original,
            "window resize must not save effective widths"
        );
    }
    for (left, delta, expected) in [
        (true, -2000., 216),
        (true, 2000., 320),
        (false, 2000., 240),
        (false, -2000., 360),
    ] {
        cx.update_window(fixture.window, |_, window, cx| {
            drag_panel(window, left, delta, cx)
        })
        .unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            assert_layout(window);
            let layout = &fixture
                .view
                .read(cx)
                .reader
                .settings
                .preferences
                .panel_layout;
            assert_eq!(
                if left {
                    layout.sidebar_width
                } else {
                    layout.inspector_width
                },
                expected
            );
        })
        .unwrap();
    }
    resize(&fixture, 800., 540., cx);
    for (left, delta) in [(true, 2000.), (false, -2000.)] {
        cx.update_window(fixture.window, |_, window, cx| {
            drag_panel(window, left, delta, cx);
            assert_layout(window);
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn desktop_panel_drag_saves_only_after_release_and_only_when_width_changes(
    cx: &mut TestAppContext,
) {
    let fixture = fixture(cx);
    pump(&fixture, cx);
    fixture
        .view
        .update(cx, |view, _| view.flush_settings().unwrap());
    let path = fixture.directory.path().join("settings.json");
    let before = std::fs::read(&path).unwrap();
    let epoch = fixture
        .view
        .read_with(cx, |view, _| view.save_epoch.load(Ordering::SeqCst));
    cx.update_window(fixture.window, |_, window, cx| {
        let start = point(
            window.find("viewer").bounds().left(),
            window.find("viewer").bounds().center().y,
        );
        window.pointer_move(start, None, cx);
        window.pointer_down(start, MouseButton::Left, cx);
        for delta in [12., 24., 48.] {
            window.pointer_move(
                point(start.x + px(delta), start.y),
                Some(MouseButton::Left),
                cx,
            );
            fixture.view.update(cx, |view, cx| view.tick(window, cx));
            assert_eq!(
                fixture
                    .view
                    .read(cx)
                    .reader
                    .settings
                    .preferences
                    .panel_layout
                    .sidebar_width,
                224
            );
            assert_eq!(
                fixture.view.read(cx).save_epoch.load(Ordering::SeqCst),
                epoch
            );
            assert_eq!(std::fs::read(&path).unwrap(), before);
        }
        window.pointer_up(point(start.x + px(48.), start.y), MouseButton::Left, cx);
    })
    .unwrap();
    pump(&fixture, cx);
    let saved = AppSettings::load_from(&path).unwrap();
    assert!((271..=273).contains(&saved.preferences.panel_layout.sidebar_width));
    let after = std::fs::read(&path).unwrap();
    let epoch = fixture
        .view
        .read_with(cx, |view, _| view.save_epoch.load(Ordering::SeqCst));
    cx.update_window(fixture.window, |_, window, cx| {
        drag_panel(window, true, 0., cx)
    })
    .unwrap();
    pump(&fixture, cx);
    assert_eq!(std::fs::read(&path).unwrap(), after);
    fixture.view.read_with(cx, |view, _| {
        assert_eq!(view.save_epoch.load(Ordering::SeqCst), epoch)
    });
}

#[gpui_kit::test]
fn desktop_tabs_preserve_input_slider_entities_values_and_filter_reset_scope(
    cx: &mut TestAppContext,
) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "desktop-tools", 3)])
        .unwrap();
    pump(&fixture, cx);
    let entities = fixture.view.read_with(cx, |view, _| {
        (
            view.interval_input.entity_id(),
            view.page_input.entity_id(),
            view.path_input.entity_id(),
            view.zoom_input.entity_id(),
            view.filter_sliders.each_ref().map(Entity::entity_id),
        )
    });
    cx.update_window(fixture.window, |_, window, cx| {
        for text in [Text::Brightness, Text::Contrast, Text::Grayscale] {
            let bounds = window
                .within("inspector")
                .find_by_label(Language::TraditionalChinese.text(text))
                .bounds();
            window.drag(
                bounds.center(),
                point(bounds.left() + bounds.size.width * 0.7, bounds.center().y),
                cx,
            );
        }
        window.click("rotate-right", cx);
        window.click("inspector-playback", cx);
        replace_input(window, "interval-input", "017", cx);
        window.click("inspector-image", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    let (filters, preferences) = fixture.view.read_with(cx, |view, cx| {
        assert_ne!(view.reader.filters, Filters::default());
        assert_eq!(view.reader.rotation, 90);
        assert_eq!(view.reader.settings.preferences.interval, 17);
        assert_eq!(view.interval_input.read(cx).value().as_ref(), "017");
        (
            view.reader.filters,
            view.reader.settings.preferences.clone(),
        )
    });
    cx.update_window(fixture.window, |_, window, cx| {
        for (id, tab) in TABS.into_iter().cycle().take(9) {
            window.click(id, cx);
            let view = fixture.view.read(cx);
            assert_eq!(view.inspector_tab, tab);
            assert_eq!(
                (
                    view.interval_input.entity_id(),
                    view.page_input.entity_id(),
                    view.path_input.entity_id(),
                    view.zoom_input.entity_id(),
                    view.filter_sliders.each_ref().map(Entity::entity_id)
                ),
                entities
            );
            assert_eq!(view.reader.filters, filters);
            assert_eq!(view.reader.rotation, 90);
            assert_eq!(view.interval_input.read(cx).value().as_ref(), "017");
            assert_eq!(
                window.try_find("reset-filters").is_some(),
                tab == InspectorTab::Image
            );
            assert!(window.try_find("remember-position").is_none());
            assert!(window.try_find("language-en").is_none());
            assert_eq!(
                window.try_find("slideshow").is_some(),
                tab == InspectorTab::Playback
            );
            assert_eq!(
                window.try_find("interval-input").is_some(),
                tab == InspectorTab::Playback
            );
        }
        window.click("inspector-image", cx);
        window.click("reset-filters", cx);
        let view = fixture.view.read(cx);
        assert_eq!(view.reader.filters, Filters::default());
        assert_eq!(view.reader.rotation, 90);
        assert_eq!(view.reader.settings.preferences, preferences);
    })
    .unwrap();
}

#[gpui_kit::test]
fn desktop_preferences_is_idempotent_and_hiding_focused_tools_returns_focus(
    cx: &mut TestAppContext,
) {
    let fixture = fixture(cx);
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("inspector-toggle", cx);
        assert!(window.try_find("inspector").is_none());
    })
    .unwrap();
    let selected = fixture.view.read_with(cx, |view, _| view.inspector_tab);
    let preferences = open_preferences(&fixture, cx);
    for _ in 0..2 {
        assert_eq!(open_preferences(&fixture, cx), preferences);
        fixture.view.read_with(cx, |view, _| {
            assert_eq!(view.inspector_tab, selected);
            assert!(
                !view
                    .reader
                    .settings
                    .preferences
                    .panel_layout
                    .inspector_visible
            );
        });
        cx.update_window(preferences, |_, window, cx| {
            assert!(window.find("remember-position").visible());
            assert!(window.find("language-en").visible());
            assert_eq!(cx.windows().len(), 2);
        })
        .unwrap();
    }
    cx.update_window(fixture.window, |_, window, cx| {
        let language = Language::TraditionalChinese;
        reader_menu::open_menu_section(window, language.text(Text::Tools), cx);
        reader_menu::click_submenu_item(window, language.text(Text::Preferences), cx);
        assert_eq!(
            fixture.view.read(cx).preferences_window(),
            Some(preferences)
        );
        assert_eq!(fixture.view.read(cx).inspector_tab, selected);
        assert!(
            !fixture
                .view
                .read(cx)
                .reader
                .settings
                .preferences
                .panel_layout
                .inspector_visible
        );
        window.click("inspector-toggle", cx);
        window.click("inspector-playback", cx);
        window.click("interval-input", cx);
        assert_eq!(window.find("interval-input").focused(), Some(true));
        window.click("inspector-toggle", cx);
        assert!(window.try_find("interval-input").is_none());
        let view = fixture.view.read(cx);
        assert!(
            !view
                .interval_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        );
        assert!(
            view.focus.is_focused(window)
                || window.find("inspector-toggle").focused() == Some(true)
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn desktop_native_preferences_commits_focused_playback_input_without_hiding_tools(
    cx: &mut TestAppContext,
) {
    let fixture = fixture(cx);
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("inspector-playback", cx);
        replace_input(window, "interval-input", "19", cx);
        window.dispatch_action(Box::new(Command::Settings), cx);
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        let view = fixture.view.read(cx);
        assert_eq!(view.inspector_tab, InspectorTab::Playback);
        assert!(window.find("interval-input").visible());
        assert!(
            view.reader
                .settings
                .preferences
                .panel_layout
                .inspector_visible
        );
        assert!(view.preferences_window().is_some());
        assert!(
            !view
                .interval_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        );
    })
    .unwrap();
    pump(&fixture, cx);
    fixture.view.read_with(cx, |view, _| {
        assert_eq!(view.reader.settings.preferences.interval, 19)
    });
}

#[gpui_kit::test]
fn desktop_recursive_option_is_in_file_menu_only_and_applies_on_next_open(cx: &mut TestAppContext) {
    let mut settings = AppSettings::default();
    settings.preferences.panel_layout.inspector_visible = true;
    settings.preferences.language = Language::TraditionalChinese;
    settings.preferences.recursive_folder = false;
    let fixture = fixture_with_settings(cx, settings);
    let folder = book(&fixture, "recursive", 1);
    let nested = folder.join("nested");
    std::fs::create_dir(&nested).unwrap();
    std::fs::copy(folder.join("1.png"), nested.join("2.png")).unwrap();
    fixture.sender.send(vec![folder.clone()]).unwrap();
    pump(&fixture, cx);
    let revision = fixture
        .view
        .read_with(cx, |view, _| (view.book_revision, view.open_revision));
    let preferences = open_preferences(&fixture, cx);
    cx.update_window(preferences, |_, window, _| {
        assert!(window.try_find("recursive-folder").is_none());
        assert!(
            window
                .within("preferences-window")
                .try_find_by_label(Language::TraditionalChinese.text(Text::IncludeSubfolders))
                .is_none()
        );
    })
    .unwrap();
    cx.update_window(fixture.window, |_, window, cx| {
        assert!(window.try_find("recursive-folder").is_none());
        assert!(
            window
                .within("inspector")
                .try_find_by_label(Language::TraditionalChinese.text(Text::IncludeSubfolders))
                .is_none()
        );
        assert_eq!(fixture.view.read(cx).page_count(), 1);
        click_recursive(window, Language::TraditionalChinese, cx);
    })
    .unwrap();
    pump(&fixture, cx);
    fixture.view.read_with(cx, |view, _| {
        assert!(view.reader.settings.preferences.recursive_folder);
        assert_eq!(view.page_count(), 1);
        assert_eq!((view.book_revision, view.open_revision), revision);
    });
    fixture.sender.send(vec![folder]).unwrap();
    pump(&fixture, cx);
    fixture.view.read_with(cx, |view, _| {
        assert_eq!(view.page_count(), 2);
        assert!(view.book_revision > revision.0);
    });
}

#[gpui_kit::test]
fn edge_hints_follow_the_click_zones_and_the_reading_direction(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "turn-edges", 9)])
        .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("mode-spread", cx);
        let viewer = window.find("viewer").bounds();
        let hover = |window: &mut Window, fraction: f32, expected: Option<&str>, cx: &mut App| {
            let position = point(
                viewer.left() + viewer.size.width * fraction,
                viewer.center().y,
            );
            window.pointer_move(position, None, cx);
            for id in ["page-edge-left", "page-edge-right"] {
                let hint = window.try_find(id).filter(|node| node.visible());
                assert_eq!(hint.is_some(), expected == Some(id), "{id} at {fraction}");
                if let Some(hint) = hint {
                    let bounds = hint.bounds();
                    assert_eq!(bounds.size, size(px(32.), px(32.)));
                    assert_eq!(bounds.center().y, viewer.center().y);
                    let inset = if id == "page-edge-left" {
                        bounds.left() - viewer.left()
                    } else {
                        viewer.right() - bounds.right()
                    };
                    assert_eq!(inset, px(12.));
                }
            }
        };
        let left = Some("page-edge-left");
        let right = Some("page-edge-right");
        hover(window, 0.94, None, cx);
        hover(window, 0.115, left, cx);
        hover(window, 0.125, None, cx);
        hover(window, 0.06, left, cx);
        assert_eq!(fixture.view.read(cx).reader.current, 0);
        window.click("page-edge-left", cx);
        assert_eq!(fixture.view.read(cx).reader.current, 2);
        hover(window, 0.875, None, cx);
        hover(window, 0.885, right, cx);
        window.click("page-edge-right", cx);
        assert_eq!(fixture.view.read(cx).reader.current, 0);
        window.press("d", cx);
        hover(window, 0.07, None, cx);
        hover(window, 0.93, right, cx);
        window.press("end", cx);
        hover(window, 0.96, None, cx);
        hover(window, 0.04, left, cx);
        let outside = window.find("page-input").bounds().center();
        window.pointer_move(outside, None, cx);
        assert!(
            !window
                .try_find("page-edge-left")
                .is_some_and(|node| node.visible())
        );
        window.click("mode-continuous", cx);
        hover(window, 0.04, None, cx);
        hover(window, 0.96, None, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn edge_hints_stay_inside_a_narrow_canvas_and_out_of_popovers(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "turn-overlays", 6)])
        .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("expand-sidebar", cx)
    })
    .unwrap();
    resize(&fixture, 800., 540., cx);
    cx.update_window(fixture.window, |_, window, cx| {
        let viewer = window.find("viewer").bounds();
        let position = point(viewer.left() + px(20.), viewer.center().y);
        window.pointer_move(position, None, cx);
        let left = window.find("page-edge-left");
        assert!(left.visible());
        inside(left.bounds(), viewer);
        assert!(left.bounds().right() <= viewer.left() + viewer.size.width * 0.12 + px(0.5));
        window.click("page-edge-left", cx);
        assert_eq!(fixture.view.read(cx).reader.current, 1);
    })
    .unwrap();
    for trigger in ["zoom-trigger", "info-trigger", "main-menu"] {
        cx.update_window(fixture.window, |_, window, cx| {
            let viewer = window.find("viewer").bounds();
            let position = point(viewer.left() + px(20.), viewer.center().y);
            window.click(trigger, cx);
            window.pointer_move(position, None, cx);
            assert!(
                !window
                    .try_find("page-edge-left")
                    .is_some_and(|node| node.visible()),
                "{trigger}"
            );
            window.press("escape", cx);
        })
        .unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            let viewer = window.find("viewer").bounds();
            window.pointer_move(point(viewer.left() + px(20.), viewer.center().y), None, cx);
            assert!(
                window.find("page-edge-left").visible(),
                "{trigger} dismissed"
            );
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn desktop_direction_mirrors_buttons_and_slider_without_moving_the_page(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "page-direction", 9)])
        .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("mode-spread", cx);
        window.click("next", cx);
    })
    .unwrap();
    let position = |cx: &App| fixture.view.read(cx).page_slider.read(cx).value().start();
    for (left, right, start, end) in [
        ("next", "previous", 75., 25.),
        ("previous", "next", 25., 75.),
    ] {
        let release = cx
            .update_window(fixture.window, |_, window, cx| {
                let input = window.find("page-input").bounds();
                assert!(window.find(left).bounds().right() <= input.left());
                assert!(window.find(right).bounds().left() >= input.right());
                assert_eq!(window.find("page-input").value(), Some("3"));
                assert_eq!(
                    window.find("reading-progress").label(),
                    Some(progress_label(33).as_str())
                );
                assert_eq!(position(cx), start);

                window.click_at("viewer", point(px(12.), px(100.)), cx);
                let expected = if left == "next" { 4 } else { 0 };
                assert_eq!(fixture.view.read(cx).reader.current, expected);
                window.press("right", cx);
                window.click(left, cx);
                assert_eq!(fixture.view.read(cx).reader.current, expected);
                window.click(right, cx);
                assert_eq!(fixture.view.read(cx).reader.current, 2);

                let track = window
                    .within("status-navigation")
                    .find_by_label(Language::TraditionalChinese.text(Text::PagePosition))
                    .bounds();
                let at = |percent: f32| {
                    point(
                        track.left() + track.size.width * (percent / 100.),
                        track.center().y,
                    )
                };
                window.pointer_move(at(start), None, cx);
                window.pointer_down(at(start), MouseButton::Left, cx);
                for percent in [(start + 50.) / 2., 50., end] {
                    window.pointer_move(at(percent), Some(MouseButton::Left), cx);
                }
                at(end)
            })
            .unwrap();
        cx.update_window(fixture.window, |_, window, cx| {
            assert_eq!(fixture.view.read(cx).reader.current, 2);
            assert_eq!(fixture.view.read(cx).page_seek, PageSeek::Drag(6));
            window.pointer_up(release, MouseButton::Left, cx);
        })
        .unwrap();
        cx.update_window(fixture.window, |_, window, cx| {
            assert_eq!(fixture.view.read(cx).reader.current, 6);
            assert_eq!(position(cx), end);
            window.click("previous", cx);
            window.click("previous", cx);
            window.press("d", cx);
        })
        .unwrap();
    }
    cx.update_window(fixture.window, |_, window, cx| {
        assert_eq!(position(cx), 75.);
        window.click("direction", cx);
        assert_eq!(position(cx), 25.);
    })
    .unwrap();
    open_preferences(&fixture, cx);
    click_preference(&fixture, "reading-direction-rtl", cx);
    fixture.view.read_with(cx, |view, cx| {
        assert_eq!(view.reader.current, 2);
        assert_eq!(view.page_slider.read(cx).value().start(), 75.);
    });
}

#[gpui_kit::test]
fn desktop_page_entry_applies_on_enter_progress_rounds_and_boundaries_are_safe(
    cx: &mut TestAppContext,
) {
    let fixture = fixture(cx);
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        for id in ["previous", "next", "info-trigger"] {
            assert_eq!(window.find(id).disabled(), Some(true), "{id}");
        }
        assert!(
            fixture
                .view
                .read(cx)
                .page_input
                .read(cx)
                .presentation()
                .is_disabled()
        );
        window.click("page-input", cx);
        window.input("999", cx);
        window.press("enter", cx);
        assert_eq!(window.find("page-input").value(), Some("—"));
        assert_eq!(fixture.view.read(cx).reader.current, 0);
        assert_eq!(window.find("reading-progress").label(), Some("—"));
    })
    .unwrap();
    fixture
        .sender
        .send(vec![book(&fixture, "progress", 6)])
        .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        assert_eq!(
            window.find("reading-progress").label(),
            Some(progress_label(17).as_str())
        );
        assert_eq!(window.find("previous").disabled(), Some(true));
        replace_input(window, "page-input", "4", cx);
        assert_eq!(fixture.view.read(cx).reader.current, 0);
        window.press("tab", cx);
        assert_eq!(
            fixture.view.read(cx).reader.current,
            0,
            "Blur must not apply page entry"
        );
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        assert_eq!(window.find("page-input").value(), Some("1"));
        window.click("page-input", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.input("4", cx);
        window.press("enter", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        assert_eq!(fixture.view.read(cx).reader.current, 3);
        assert_eq!(
            window.find("reading-progress").label(),
            Some(progress_label(67).as_str())
        );
        window.press("end", cx);
        assert_eq!(
            window.find("reading-progress").label(),
            Some(progress_label(100).as_str())
        );
        assert_eq!(window.find("next").disabled(), Some(true));
        window.click("next", cx);
        assert_eq!(fixture.view.read(cx).reader.current, 5);
        window.press("home", cx);
        window.click("previous", cx);
        assert_eq!(fixture.view.read(cx).reader.current, 0);
        replace_input(window, "page-input", "999999", cx);
        window.press("enter", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    fixture
        .view
        .read_with(cx, |view, _| assert_eq!(view.reader.current, 5));
    fixture
        .sender
        .send(vec![book(&fixture, "one-page", 1)])
        .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        assert_eq!(
            window.find("reading-progress").label(),
            Some(progress_label(100).as_str())
        );
        for id in ["previous", "next"] {
            assert_eq!(window.find(id).disabled(), Some(true));
            window.click(id, cx);
        }
        assert_eq!(fixture.view.read(cx).reader.current, 0);
        assert!(!fixture.view.read(cx).message_error);
    })
    .unwrap();
}

#[gpui_kit::test]
fn desktop_information_updates_real_data_and_closes_on_replacement_and_close(
    cx: &mut TestAppContext,
) {
    let fixture = fixture(cx);
    let folder = book(&fixture, "information", 2);
    let name =
        "2-a-very-long-日本語-正體中文-filename-that-must-not-be-truncated-in-information.png";
    std::fs::rename(folder.join("2.png"), folder.join(name)).unwrap();
    image::RgbaImage::from_pixel(240, 160, image::Rgba([80, 160, 220, 255]))
        .save(folder.join(name))
        .unwrap();
    let replacement = book(&fixture, "replacement", 1);
    fixture.sender.send(vec![folder.clone()]).unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("info-trigger", cx);
        assert!(window.find("info-panel").visible());
        assert_eq!(window.find("info-name").label(), Some("1.png"));
        assert_eq!(window.find("info-dimensions").label(), Some("120×200"));
        let bytes = std::fs::metadata(folder.join("1.png")).unwrap().len();
        let expected = format!("{:.1} KiB", bytes as f32 / 1024.);
        assert_eq!(window.find("info-size").label(), Some(expected.as_str()));
        fixture
            .view
            .update(cx, |view, cx| view.navigate(1, window, cx));
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        assert!(fixture.view.read(cx).info_open);
        assert_eq!(window.find("info-name").label(), Some(name));
        assert_eq!(window.find("info-dimensions").label(), Some("240×160"));
        let bytes = std::fs::metadata(folder.join(name)).unwrap().len();
        let expected = format!("{:.1} KiB", bytes as f32 / 1024.);
        assert_eq!(window.find("info-size").label(), Some(expected.as_str()));
        fixture.view.update(cx, |view, cx| {
            view.open_path(replacement.clone(), window, cx)
        });
        window.render_frame(cx);
        assert!(!fixture.view.read(cx).info_open);
        assert!(window.try_find("info-panel").is_none());
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        assert_eq!(
            fixture.view.read(cx).reader.book.as_ref().unwrap().path,
            replacement.canonicalize().unwrap()
        );
        assert!(!fixture.view.read(cx).info_open);
        assert!(window.try_find("info-panel").is_none());
        window.click("info-trigger", cx);
        assert_eq!(window.find("info-name").label(), Some("1.png"));
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-w"
            } else {
                "ctrl-w"
            },
            cx,
        );
        assert!(!fixture.view.read(cx).info_open);
        assert!(window.try_find("info-panel").is_none());
        assert!(window.try_find("info-name").is_none());
        assert_eq!(window.find("info-trigger").disabled(), Some(true));
        assert!(fixture.view.read(cx).focus.is_focused(window));
    })
    .unwrap();
}

#[gpui_kit::test]
fn desktop_information_lists_both_pages_in_reading_order_and_tracks_the_last_page(
    cx: &mut TestAppContext,
) {
    let fixture = fixture(cx);
    let folder = book(&fixture, "spread-info", 3);
    let long_name = "2-a-very-long-日本語-正體中文-filename-for-the-second-page.png";
    std::fs::remove_file(folder.join("2.png")).unwrap();
    image::RgbaImage::new(333, 172)
        .save(folder.join(long_name))
        .unwrap();
    let expected = |name: &str| {
        let bytes = std::fs::metadata(folder.join(name)).unwrap().len();
        format!("{:.1} KiB", bytes as f64 / 1024.)
    };
    fixture.sender.send(vec![folder.clone()]).unwrap();
    pump(&fixture, cx);
    resize(&fixture, 800., 540., cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("mode-spread", cx);
        window.click("info-trigger", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    for language in Language::ALL {
        cx.update_window(fixture.window, |_, window, cx| {
            fixture
                .view
                .update(cx, |view, cx| view.set_language(language, window, cx));
            for _ in 0..2 {
                window.render_frame(cx);
                let panel = window.find("info-panel").bounds();
                assert!(panel.bottom() <= window.find("reader-status").bounds().top());
                let mut last = panel.top();
                for (i, name, dimensions) in
                    [(0usize, "1.png", "120×200"), (1, long_name, "333×172")]
                {
                    let row = window.find(("info-page", i));
                    let label = language.format(Text::PageLabel, &[("page", (i + 1).to_string())]);
                    assert_eq!(row.label(), Some(label.as_str()));
                    inside(row.bounds(), panel);
                    assert!(row.bounds().top() >= last);
                    last = row.bounds().bottom();
                    let row = window.within(("info-page", i));
                    let file = row.find("info-name");
                    let dims = row.find("info-dimensions");
                    let bytes = row.find("info-size");
                    assert_eq!(file.label(), Some(name));
                    assert_eq!(dims.label(), Some(dimensions));
                    assert_eq!(bytes.label(), Some(expected(name).as_str()));
                    disjoint(file.bounds(), dims.bounds());
                    disjoint(dims.bounds(), bytes.bounds());
                    inside(bytes.bounds(), panel);
                }
                fixture
                    .view
                    .update(cx, |view, cx| view.perform(Command::Direction, window, cx));
            }
        })
        .unwrap();
    }
    cx.update_window(fixture.window, |_, window, cx| {
        fixture
            .view
            .update(cx, |view, cx| view.navigate(2, window, cx));
        window.render_frame(cx);
        assert!(window.try_find(("info-page", 1usize)).is_none());
        assert_eq!(window.find("info-name").label(), Some("3.png"));
        fixture.view.update(cx, |view, cx| {
            view.navigate(0, window, cx);
            view.set_reading_mode(ReadingMode::Continuous, window, cx);
        });
        window.render_frame(cx);
        assert_eq!(window.find("info-name").label(), Some("1.png"));
        assert!(window.try_find(("info-page", 1usize)).is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn desktop_unknown_information_does_not_fabricate_dimensions_or_decode_more_pages(
    cx: &mut TestAppContext,
) {
    let fixture = fixture(cx);
    let folder = book(&fixture, "unknown-info", 40);
    cx.update_window(fixture.window, |_, window, cx| {
        fixture.view.update(cx, |view, cx| {
            view.reader
                .set_book(Arc::new(Book::open(&folder, false).unwrap()), None);
            view.content_mode = ContentMode::Reading;
            view.errors.insert((0, false), "Invalid image data".into());
            cx.notify();
        });
        window.render_frame(cx);
        let inflight = fixture.view.read(cx).inflight.clone();
        window.click("info-trigger", cx);
        assert_eq!(window.find("info-name").label(), Some("1.png"));
        let dimensions = window.find("info-dimensions");
        let bytes = window.find("info-size");
        assert_eq!(
            dimensions.label(),
            Some(Language::TraditionalChinese.text(Text::NotAvailable))
        );
        assert_eq!(
            bytes.label(),
            Some(Language::TraditionalChinese.text(Text::NotAvailable))
        );
        fixture.view.update(cx, |view, cx| {
            view.reader.set_mode(ReadingMode::Spread);
            cx.notify();
        });
        window.render_frame(cx);
        let row = window.within(("info-page", 1usize));
        assert_eq!(row.find("info-name").label(), Some("2.png"));
        for id in ["info-dimensions", "info-size"] {
            assert_eq!(
                row.find(id).label(),
                Some(Language::TraditionalChinese.text(Text::NotAvailable))
            );
        }
        assert_eq!(fixture.view.read(cx).inflight, inflight);
        assert!(fixture.view.read(cx).pages.is_empty());
        assert!(fixture.view.read(cx).geometry.is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn verbatim_paths_are_display_only_in_recent_and_opening_status(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    pump(&fixture, cx);
    for (native, readable) in [
        (r"\\?\C:\漫画", r"C:\漫画"),
        (r"\\?\UNC\server\share\漫画", r"\\server\share\漫画"),
    ] {
        let path = Path::new(native).join("book.cbz");
        let display = Path::new(readable)
            .join("book.cbz")
            .to_string_lossy()
            .into_owned();
        fixture.view.update(cx, |view, cx| {
            view.reader.settings.recent = vec![path.clone()];
            view.reader.settings.preferences.sidebar_mode = SidebarMode::Recent;
            cx.notify();
        });
        render_windows(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            let recent = window.find(SharedString::from(format!("recent:{}", path.display())));
            assert_eq!(recent.label(), Some("book.cbz"));
            assert_eq!(recent.description(), Some(display.as_str()));
            fixture.view.update(cx, |view, cx| {
                assert_eq!(
                    view.reader.settings.recent.as_slice(),
                    std::slice::from_ref(&path)
                );
                // Do not open a synthetic UNC path or contact a network share.
                if !native.starts_with(r"\\?\UNC\") {
                    view.open_path(path.clone(), window, cx);
                    assert_eq!(
                        view.message,
                        view.language()
                            .format(Text::BookOpening, &[("path", display.clone())])
                    );
                    assert_eq!(view.message_translation.1, [("path", display.clone())]);
                }
            });
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn desktop_thumbnail_rail_preserves_the_spread_and_expanded_width(cx: &mut TestAppContext) {
    let mut settings = AppSettings::default();
    settings.preferences.panel_layout.sidebar_width = 272;
    settings.preferences.mode = ReadingMode::Spread;
    let fixture = fixture_with_settings(cx, settings);
    let folder = book(&fixture, "rail", 24);
    fixture.sender.send(vec![folder]).unwrap();
    pump(&fixture, cx);
    resize(&fixture, 960., 640., cx);
    cx.update_window(fixture.window, |_, window, cx| {
        assert_layout(window);
        assert!(window.try_find("inspector").is_none());
        assert_eq!(
            window.find("viewer").bounds().size,
            size(px(880.), px(524.))
        );
        assert!(window.try_find("sidebar-tabs").is_none());
        let book = fixture.view.read(cx).reader.book.clone().unwrap();
        let id = |i: usize| {
            SharedString::from(format!(
                "thumb:{}:{}",
                book.path.display(),
                book.pages[i].name
            ))
        };
        for i in 0..3 {
            let button = window.find(id(i));
            assert_eq!(button.checked(), Some(i < 2));
            let thumb = window.within(id(i));
            assert!(thumb.try_find(("thumbnail-name", i)).is_none());
            let preview = thumb.find("thumbnail-container").bounds();
            let number = thumb.find(("thumbnail-page", i)).bounds();
            assert_eq!(preview.size, size(px(52.), px(78.)));
            inside(preview, button.bounds());
            inside(number, button.bounds());
            disjoint(preview, number);
        }
        window.click(id(2), cx);
        assert_eq!(window.find("page-input").value(), Some("3"));
        assert_eq!(window.find(id(2)).checked(), Some(true));
        assert_eq!(window.find(id(3)).checked(), Some(true));
        window.click("expand-sidebar", cx);
        assert_layout(window);
        assert_eq!(window.find("sidebar").bounds().size.width, px(272.));
        assert!(window.find(("thumbnail-name", 2usize)).visible());
        assert_eq!(window.find(id(2)).checked(), Some(true));
        assert_eq!(window.find(id(3)).checked(), Some(false));
        window.click("最近開啟", cx);
        window.click("collapse-sidebar", cx);
        assert_eq!(window.find("sidebar").bounds().size.width, px(80.));
        window.press("tab", cx);
        assert!(window.try_find("sidebar").is_none());
        window.press("t", cx);
        assert!(window.find("expand-sidebar").visible());
        assert_eq!(window.find("page-input").value(), Some("3"));
        assert_eq!(
            fixture
                .view
                .read(cx)
                .reader
                .settings
                .preferences
                .panel_layout
                .sidebar_width,
            272
        );
        window.press("end", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, _| {
        let last = window.find(("thumbnail-page", 23usize));
        inside(last.bounds(), window.find("sidebar").bounds());
    })
    .unwrap();
}

#[gpui_kit::test]
fn desktop_thumbnail_frames_names_selection_and_virtualization_survive_navigation(
    cx: &mut TestAppContext,
) {
    let fixture = fixture(cx);
    let folder = book(&fixture, "desktop-thumbnails", 40);
    let long_name = "1-a-very-long-日本語-正體中文-thumbnail-filename.png";
    std::fs::rename(folder.join("1.png"), folder.join(long_name)).unwrap();
    for (name, width, height) in [(long_name, 600, 100), ("2.png", 100, 600)] {
        image::RgbaImage::from_pixel(width, height, image::Rgba([80, 160, 220, 255]))
            .save(folder.join(name))
            .unwrap();
    }
    fixture.sender.send(vec![folder]).unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("expand-sidebar", cx);
        let view = fixture.view.read(cx);
        let book = view.reader.book.as_ref().unwrap();
        for index in 0..2 {
            let id = SharedString::from(format!(
                "thumb:{}:{}",
                book.path.display(),
                book.pages[index].name
            ));
            let button = window.find(id.clone());
            assert_eq!(button.checked(), Some(index == 0));
            let scope = window.within(id);
            let container = scope.find("thumbnail-container").bounds();
            assert_eq!(container.size, size(px(110.), px(156.)));
            inside(container, button.bounds());
            let number = scope.find(("thumbnail-page", index));
            let name = scope.find(("thumbnail-name", index));
            assert_eq!(number.label(), Some((index + 1).to_string().as_str()));
            assert_eq!(name.label(), Some(book.pages[index].name.as_str()));
            inside(number.bounds(), button.bounds());
            inside(name.bounds(), button.bounds());
            disjoint(number.bounds(), name.bounds());
            disjoint(container, number.bounds());
            let thumb = &view.thumbs[&index];
            let expected = if index == 0 { 6. } else { 1. / 6. };
            assert!((thumb.width as f32 / thumb.height as f32 - expected).abs() < 0.02);
        }
        assert!(view.visible_thumbnails.borrow().len() < 10);
        assert!(
            view.thumbs.len() < 40,
            "thumbnail rendering must remain virtualized"
        );
        window.click("mode-continuous", cx);
        window.click("zoom-trigger", cx);
        window.click("zoom-original", cx);
        window.click("viewer", cx);
        window.press("end", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        let view = fixture.view.read(cx);
        assert_eq!(view.reader.current, 39);
        let book = view.reader.book.as_ref().unwrap();
        let id = SharedString::from(format!(
            "thumb:{}:{}",
            book.path.display(),
            book.pages[39].name
        ));
        assert!(
            window.find(id.clone()).visible(),
            "selected thumbnail must be revealed"
        );
        assert_eq!(window.find(id).checked(), Some(true));
        let before = view.continuous.logical_scroll_top();
        window.scroll("sidebar", ScrollDelta::Lines(point(0., 30.)), cx);
        let after = fixture.view.read(cx).continuous.logical_scroll_top();
        assert_eq!(before.item_ix, after.item_ix);
        assert_eq!(before.offset_in_item, after.offset_in_item);
        assert_eq!(fixture.view.read(cx).reader.current, 39);
        assert!(fixture.view.read(cx).visible_thumbnails.borrow().len() < 10);
    })
    .unwrap();
}

#[gpui_kit::test]
fn desktop_panel_drags_and_visibility_preserve_continuous_page_and_scroll_anchor(
    cx: &mut TestAppContext,
) {
    let fixture = fixture(cx);
    let folder = book(&fixture, "desktop-anchor", 6);
    for index in 1..=6 {
        image::RgbaImage::from_pixel(320, 1200, image::Rgba([80, 160, 220, 255]))
            .save(folder.join(format!("{index}.png")))
            .unwrap();
    }
    fixture.sender.send(vec![folder]).unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("expand-sidebar", cx);
        window.click("mode-continuous", cx);
        window.click("zoom-trigger", cx);
        window.click("zoom-original", cx);
        replace_input(window, "page-input", "3", cx);
        window.press("enter", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.scroll("viewer", ScrollDelta::Pixels(point(px(0.), px(-150.))), cx);
    })
    .unwrap();
    pump(&fixture, cx);
    let before = fixture.view.read_with(cx, |view, _| {
        assert_eq!(view.reader.current, 2);
        let top = view.continuous.logical_scroll_top();
        assert!(top.offset_in_item > px(0.));
        top
    });
    for change in 0..6 {
        cx.update_window(fixture.window, |_, window, cx| match change {
            0 => drag_panel(window, true, 32., cx),
            1 => drag_panel(window, false, -24., cx),
            2 | 3 => window.click("sidebar-toggle", cx),
            _ => window.click("inspector-toggle", cx),
        })
        .unwrap();
        pump(&fixture, cx);
        fixture.view.read_with(cx, |view, _| {
            assert_eq!(view.reader.current, 2);
            assert_eq!(view.reader.settings.preferences.fit, FitMode::Original);
            let top = view.continuous.logical_scroll_top();
            assert_eq!(top.item_ix, before.item_ix);
            assert!((f32::from(top.offset_in_item - before.offset_in_item)).abs() < 1.);
        });
    }
}

#[gpui_kit::test]
fn desktop_text_inputs_isolate_reading_keys_and_playback_interval_clamps_on_enter_and_blur(
    cx: &mut TestAppContext,
) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "desktop-inputs", 4)])
        .unwrap();
    pump(&fixture, cx);
    for id in ["page-input", "path-input", "interval-input"] {
        cx.update_window(fixture.window, |_, window, cx| {
            if id == "path-input" {
                window.click("expand-sidebar", cx);
                window.click("檔案", cx);
                window.click("files-current-folder", cx);
            }
            if id == "interval-input" {
                window.click("inspector-playback", cx);
            }
            replace_input(window, id, "17", cx);
            let view = fixture.view.read(cx);
            let before = (
                view.reader.current,
                view.reader.settings.preferences.mode,
                view.reader.settings.preferences.rtl,
                view.reader.settings.preferences.sidebar,
                view.reader.rotation,
                view.reader.slideshow,
                view.reader.settings.bookmarks.clone(),
            );
            for key in [
                "s", "c", "d", "b", "p", "[", "]", "left", "right", "up", "down", "pagedown",
                "pageup",
            ] {
                window.press(key, cx);
                let view = fixture.view.read(cx);
                assert_eq!(
                    (
                        view.reader.current,
                        view.reader.settings.preferences.mode,
                        view.reader.settings.preferences.rtl,
                        view.reader.settings.preferences.sidebar,
                        view.reader.rotation,
                        view.reader.slideshow,
                        view.reader.settings.bookmarks.clone()
                    ),
                    before,
                    "{id} leaked {key}"
                );
                assert_eq!(window.find(id).focused(), Some(true));
            }
            replace_input(window, id, "17", cx);
        })
        .unwrap();
    }
    for (draft, expected, enter) in [("0", 1, true), ("999", 120, false), ("17", 17, true)] {
        cx.update_window(fixture.window, |_, window, cx| {
            replace_input(window, "interval-input", draft, cx);
            if enter {
                window.press("enter", cx);
            } else {
                window.click("inspector-image", cx);
            }
        })
        .unwrap();
        pump(&fixture, cx);
        fixture.view.read_with(cx, |view, _| {
            assert_eq!(view.reader.settings.preferences.interval, expected)
        });
        cx.update_window(fixture.window, |_, window, cx| {
            window.click("inspector-playback", cx)
        })
        .unwrap();
    }
    cx.update_window(fixture.window, |_, window, cx| {
        replace_input(window, "interval-input", "invalid", cx);
        window.press("enter", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    fixture.view.read_with(cx, |view, _| {
        assert_eq!(view.reader.settings.preferences.interval, 17);
        assert!(view.message_error);
    });
}

#[gpui_kit::test]
fn desktop_noop_constrained_overdrag_preserves_preferred_width_and_settings_bytes(
    cx: &mut TestAppContext,
) {
    let mut settings = AppSettings::default();
    settings.preferences.panel_layout.inspector_visible = true;
    settings.preferences.panel_layout.sidebar_width = 320;
    settings.preferences.panel_layout.inspector_width = 300;
    let fixture = fixture_with_settings(cx, settings);
    pump(&fixture, cx);
    resize(&fixture, 800., 540., cx);
    fixture
        .view
        .update(cx, |view, _| view.flush_settings().unwrap());
    let path = fixture.directory.path().join("settings.json");
    let bytes = std::fs::read(&path).unwrap();
    cx.update_window(fixture.window, |_, window, cx| {
        assert_eq!(window.find("inspector").bounds().size.width, px(240.));
        drag_panel(window, false, -2000., cx);
    })
    .unwrap();
    pump(&fixture, cx);
    fixture.view.read_with(cx, |view, _| {
        let prefs = &view.reader.settings.preferences.panel_layout;
        assert_eq!((prefs.sidebar_width, prefs.inspector_width), (320, 300));
    });
    assert_eq!(
        std::fs::read(&path).unwrap(),
        bytes,
        "no visible width change must not save"
    );
    resize(&fixture, 1280., 800., cx);
    cx.update_window(fixture.window, |_, window, _| {
        assert_eq!(window.find("inspector").bounds().size.width, px(300.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn desktop_consecutive_clamped_drags_preserve_untouched_preferences_and_reconcile_overdrag(
    cx: &mut TestAppContext,
) {
    let mut settings = AppSettings::default();
    settings.preferences.panel_layout.inspector_visible = true;
    settings.preferences.panel_layout.sidebar_width = 320;
    settings.preferences.panel_layout.inspector_width = 360;
    let fixture = fixture_with_settings(cx, settings);
    pump(&fixture, cx);
    resize(&fixture, 800., 540., cx);
    for delta in [-22., -10.] {
        let before = cx
            .update_window(fixture.window, |_, window, cx| {
                let width = window.find("sidebar").bounds().size.width;
                drag_panel(window, true, delta, cx);
                width
            })
            .unwrap();
        pump(&fixture, cx);
        cx.update_window(fixture.window, |_, window, cx| {
            let view = fixture.view.read(cx);
            let layout = &view.reader.settings.preferences.panel_layout;
            assert_eq!(
                layout.inspector_width, 360,
                "untouched preferred width must survive"
            );
            assert!((layout.sidebar_width as f32 - f32::from(before) - delta).abs() < 1.);
            assert_layout(window);
        })
        .unwrap();
    }
    resize(&fixture, 1280., 800., cx);
    cx.update_window(fixture.window, |_, window, cx| {
        drag_panel(window, false, -2000., cx)
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        let view = fixture.view.read(cx);
        assert_eq!(
            view.reader
                .settings
                .preferences
                .panel_layout
                .inspector_width,
            360
        );
        assert!(
            (view.panel_state.read(cx).sizes().last().unwrap().as_f32()
                - f32::from(window.find("inspector").bounds().size.width))
            .abs()
                < 1.
        );
    })
    .unwrap();
    let before = fixture.view.read_with(cx, |view, _| {
        view.reader.settings.preferences.panel_layout.sidebar_width
    });
    cx.update_window(fixture.window, |_, window, cx| {
        drag_panel(window, true, 20., cx)
    })
    .unwrap();
    pump(&fixture, cx);
    fixture.view.read_with(cx, |view, _| {
        assert_eq!(
            view.reader.settings.preferences.panel_layout.sidebar_width,
            before + 20
        );
        assert_eq!(
            view.reader
                .settings
                .preferences
                .panel_layout
                .inspector_width,
            360
        );
    });
}

#[gpui_kit::test]
fn desktop_information_isolates_keys_wheel_and_coordinates_zoom_and_focus(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    fixture
        .sender
        .send(vec![book(&fixture, "info-events", 4)])
        .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("info-trigger", cx);
        let reader = fixture.view.read(cx);
        let before = (
            reader.reader.current,
            reader.reader.settings.preferences.clone(),
            reader.reader.zoom,
            reader.reader.rotation,
            reader.paged_scroll.offset(),
            reader.horizontal_scroll.offset(),
        );
        for key in [
            "space", "left", "right", "up", "down", "pagedown", "pageup", "s", "c", "d", "b", "p",
            "tab", "f", "w", "h", "1", "+", "-", "0",
        ] {
            window.press(key, cx);
            let view = fixture.view.read(cx);
            assert_eq!(
                (
                    view.reader.current,
                    view.reader.settings.preferences.clone(),
                    view.reader.zoom,
                    view.reader.rotation,
                    view.paged_scroll.offset(),
                    view.horizontal_scroll.offset()
                ),
                before,
                "reader received {key}"
            );
            assert!(view.info_open);
        }
        let panel = window.find("info-panel").bounds();
        let viewer = window.find("viewer").bounds();
        let overlap = Bounds::from_corners(
            point(
                panel.left().max(viewer.left()),
                panel.top().max(viewer.top()),
            ),
            point(
                panel.right().min(viewer.right()),
                panel.bottom().min(viewer.bottom()),
            ),
        );
        assert!(overlap.size.width > px(0.) && overlap.size.height > px(0.));
        let position = overlap.center();
        assert!(panel.contains(&position) && viewer.contains(&position));
        ctrl_wheel(window, position, cx);
        assert_eq!(fixture.view.read(cx).reader.zoom, before.2);
        assert_eq!(
            fixture.view.read(cx).reader.settings.preferences.fit,
            before.1.fit
        );
        window.press("escape", cx);
        assert!(!fixture.view.read(cx).info_open);
        assert!(window.try_find("info-panel").is_none());
        assert!(
            fixture.view.read(cx).focus.is_focused(window)
                || window.find("info-trigger").focused() == Some(true)
        );
        window.click("info-trigger", cx);
        window.click("page-input", cx);
        assert!(!fixture.view.read(cx).info_open);
        assert_eq!(window.find("page-input").focused(), Some(true));
        window.click("zoom-trigger", cx);
        assert!(fixture.view.read(cx).zoom_open);
        window.click("info-trigger", cx);
        assert!(!fixture.view.read(cx).zoom_open);
        assert!(fixture.view.read(cx).info_open);
        window.click("zoom-trigger", cx);
        assert!(!fixture.view.read(cx).info_open);
        assert!(fixture.view.read(cx).zoom_open);
        window.press("escape", cx);
    })
    .unwrap();
}
