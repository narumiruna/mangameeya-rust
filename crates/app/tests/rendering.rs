//! Production-window integration checks. macOS uses the real Metal renderer.
//! Run explicitly with `cargo test -p mangameeya-rust --test rendering`.

#[path = "support/browser_sort_scroll.rs"]
mod browser_sort_scroll;
#[path = "support/browser_visual.rs"]
mod browser_visual;
#[path = "support/reader_menu.rs"]
mod reader_menu;

use gpui_kit::component::WindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, HeadlessAppContext, Modifiers, OwnedMenuItem,
    PlatformInput, ScrollDelta, ScrollEvent, Window, WindowBounds, WindowOptions, point, px, size,
    test::TestWindowExt,
};
use mangameeya_rust::{
    i18n::{Language, Text},
    settings::AppSettings,
    ui::{self, ReaderView},
};
use std::{
    io::{Read, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::Duration,
};

fn settle(cx: &mut HeadlessAppContext, window: AnyWindowHandle) {
    settle_windows(cx, &[window]);
}

fn settle_windows(cx: &mut HeadlessAppContext, windows: &[AnyWindowHandle]) {
    const TICKS: usize = 8;
    for tick in 0..TICKS {
        cx.advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        // GPUI's test mode redraws invalidated windows between forced frames.
        if tick == 0 || tick + 1 == TICKS {
            for window in windows {
                cx.update_window(*window, |_, window, cx| window.render_frame(cx))
                    .unwrap();
            }
        }
    }
    cx.run_until_parked();
}

fn open_preferences(
    cx: &mut HeadlessAppContext,
    reader: AnyWindowHandle,
    view: &Entity<ReaderView>,
) -> AnyWindowHandle {
    let geometry = |window: &mut Window| {
        (
            window.find("viewer").bounds(),
            window.try_find("sidebar").map(|node| node.bounds()),
            window.try_find("inspector").map(|node| node.bounds()),
            window
                .try_find("inspector-image")
                .map(|node| node.checked()),
            window
                .try_find("inspector-playback")
                .map(|node| node.checked()),
            window.find("page-input").value().unwrap().to_owned(),
        )
    };
    let before = cx
        .update_window(reader, |_, window, _| geometry(window))
        .unwrap();
    cx.update_window(reader, |_, window, cx| window.click("preferences", cx))
        .unwrap();
    cx.run_until_parked();
    let preferences = cx.update(|cx| view.read(cx).preferences_window().unwrap());
    assert_ne!(reader, preferences);
    settle_windows(cx, &[reader, preferences]);
    let after = cx
        .update_window(reader, |_, window, _| geometry(window))
        .unwrap();
    assert_eq!(
        before, after,
        "Preferences must not change reader geometry or state"
    );
    cx.update_window(reader, |_, window, cx| window.click("preferences", cx))
        .unwrap();
    settle_windows(cx, &[reader, preferences]);
    assert_eq!(
        cx.update(|cx| view.read(cx).preferences_window()),
        Some(preferences)
    );
    preferences
}

fn contains_bounds(outer: Bounds<gpui_kit::Pixels>, inner: Bounds<gpui_kit::Pixels>) -> bool {
    inner.size.width > px(0.)
        && inner.size.height > px(0.)
        && inner.left() >= outer.left() - px(0.5)
        && inner.top() >= outer.top() - px(0.5)
        && inner.right() <= outer.right() + px(0.5)
        && inner.bottom() <= outer.bottom() + px(0.5)
}

fn preference_in_view(window: &Window, id: &str) -> bool {
    let control = window.find(id.to_owned());
    control.visible()
        && contains_bounds(
            window.find("preferences-content").bounds(),
            control.bounds(),
        )
}

fn scroll_preferences(
    cx: &mut HeadlessAppContext,
    reader: AnyWindowHandle,
    preferences: AnyWindowHandle,
    delta: f32,
) {
    cx.update_window(preferences, |_, window, cx| {
        window.scroll(
            "preferences-content",
            ScrollDelta::Pixels(point(px(0.), px(delta))),
            cx,
        );
        // Headless windows have no native invalidation callback. Keep observations
        // current after the real scroll event; do not mutate the scroll handle.
        window.refresh();
    })
    .unwrap();
    settle_windows(cx, &[reader, preferences]);
}

fn reach_preference(
    cx: &mut HeadlessAppContext,
    reader: AnyWindowHandle,
    preferences: AnyWindowHandle,
    id: &str,
) {
    scroll_preferences(cx, reader, preferences, 10_000.);
    for _ in 0..48 {
        if cx
            .update_window(preferences, |_, window, _| preference_in_view(window, id))
            .unwrap()
        {
            return;
        }
        scroll_preferences(cx, reader, preferences, -64.);
    }
    let bounds = cx
        .update_window(preferences, |_, w, _| {
            (
                w.find(id.to_owned()).bounds(),
                w.find("preferences-content").bounds(),
            )
        })
        .unwrap();
    panic!("Preferences control must be scroll-reachable: {id}: {bounds:?}");
}

fn assert_preferences_hierarchy(window: &mut Window, language: Language, error: bool) {
    let viewport = Bounds::new(Default::default(), window.viewport_size());
    let root = window.find("preferences-window");
    assert_eq!(root.label(), Some(language.text(Text::Preferences)));
    assert!(contains_bounds(viewport, root.bounds()));
    let content = window
        .within("preferences-window")
        .find("preferences-content");
    let tip = window
        .within("preferences-window")
        .find("settings-save-tip");
    assert_eq!(tip.label(), Some(language.text(Text::PreferencesAutosave)));
    assert!(tip.visible() && contains_bounds(viewport, tip.bounds()));
    assert!(content.bounds().bottom() <= tip.bounds().top() + px(0.5));
    let reading = window
        .within("preferences-content")
        .find("reading-preferences");
    let general = window
        .within("preferences-content")
        .find("general-preferences");
    assert_eq!(reading.label(), Some(language.text(Text::ReadingTab)));
    assert_eq!(general.label(), Some(language.text(Text::GeneralSettings)));
    assert!(reading.bounds().bottom() < general.bounds().top());
    let resume = window
        .within("general-preferences")
        .find("resume-on-startup");
    assert!(contains_bounds(general.bounds(), resume.bounds()));
    assert_eq!(resume.label(), Some(language.text(Text::ResumeOnStartup)));
    assert_eq!(resume.checked(), Some(true));
    let browser = window
        .within("general-preferences")
        .find("file-browser-preferences");
    assert_eq!(browser.label(), Some(language.text(Text::FileBrowser)));
    assert!(contains_bounds(general.bounds(), browser.bounds()));
    for (id, text) in browser_sort_scroll::OPTIONS {
        let control = window.within("file-browser-preferences").find(id);
        assert_eq!(control.label(), Some(language.text(text)));
        assert_eq!(control.checked(), Some(id == "browser-sort-scroll-anchor"));
        assert!(contains_bounds(browser.bounds(), control.bounds()));
    }
    let releases = window
        .within("preferences-content")
        .find("release-preferences");
    assert_eq!(
        releases.label(),
        Some(language.text(Text::ReleaseNotifications))
    );
    assert!(general.bounds().bottom() < releases.bounds().top());
    for (id, text) in [
        ("release-check-on-startup", Text::ReleaseCheckOnStartup),
        ("check-for-updates", Text::CheckForUpdates),
    ] {
        let control = window.within("release-preferences").find(id);
        assert_eq!(control.label(), Some(language.text(text)));
        assert!(contains_bounds(releases.bounds(), control.bounds()));
    }
    for id in [
        "remember-position",
        "reading-direction-rtl",
        "reading-direction-ltr",
        "黑色",
        "深灰",
        "紙色",
    ] {
        let control = window.within("reading-preferences").find(id);
        assert!(
            contains_bounds(reading.bounds(), control.bounds()),
            "Reading child: {id}"
        );
    }
    for choice in Language::ALL {
        let id = format!("language-{}", choice.code());
        let control = window.within("general-preferences").find(id);
        assert_eq!(control.label(), Some(choice.native_name()));
        assert_eq!(control.checked(), Some(choice == language));
        assert!(contains_bounds(general.bounds(), control.bounds()));
    }
    for (id, text) in [
        ("remember-position", Text::RememberPosition),
        ("reading-direction-rtl", Text::DirectionRtl),
        ("reading-direction-ltr", Text::DirectionLtr),
        ("黑色", Text::Black),
        ("深灰", Text::Gray),
        ("紙色", Text::Paper),
    ] {
        assert_eq!(window.find(id).label(), Some(language.text(text)));
    }
    assert_eq!(window.try_find("reset-corrupt-settings").is_some(), error);
    if error {
        let warning = window.find("settings-save-error");
        assert_eq!(warning.role(), Some(gpui_kit::Role::Alert));
        assert!(warning.label().unwrap().contains("settings.json"));
        assert_eq!(
            window.find("reset-corrupt-settings").label(),
            Some(language.text(Text::BackupReset))
        );
    }
    assert!(window.try_find("inspector-image").is_none());
    assert!(window.try_find("page-input").is_none());
}

fn capture_preferences_sizes(
    cx: &mut HeadlessAppContext,
    reader: AnyWindowHandle,
    preferences: AnyWindowHandle,
    language: Language,
    error: bool,
) {
    let mut controls = vec![
        "remember-position",
        "reading-direction-rtl",
        "reading-direction-ltr",
        "黑色",
        "深灰",
        "紙色",
        "language-en",
        "language-ja",
        "language-zh-Hant",
        "resume-on-startup",
        "browser-sort-scroll-anchor",
        "browser-sort-scroll-top",
        "browser-sort-scroll-offset",
        "release-check-on-startup",
        "check-for-updates",
    ];
    if error {
        controls.extend(["settings-save-error", "reset-corrupt-settings"]);
    }
    for (width, height, suffix) in [(560., 520., "560x520"), (440., 360., "440x360")] {
        cx.update_window(preferences, |_, window, cx| {
            window.resize(size(px(width), px(height)));
            window.bounds_changed(cx);
        })
        .unwrap();
        scroll_preferences(cx, reader, preferences, 10_000.);
        let name = format!(
            "preferences-{}-{suffix}-{}",
            language.code(),
            if error { "error" } else { "healthy" }
        );
        cx.update_window(preferences, |_, window, _| {
            assert_eq!(window.viewport_size(), size(px(width), px(height)));
            assert_preferences_hierarchy(window, language, error);
        })
        .unwrap();
        snapshot(cx, preferences, &name);
        let mut reached = vec![false; controls.len()];
        for _ in 0..48 {
            cx.update_window(preferences, |_, window, _| {
                for (index, id) in controls.iter().enumerate() {
                    reached[index] |= preference_in_view(window, id);
                    let a = window.find(*id).bounds();
                    for other in &controls[index + 1..] {
                        let b = window.find(*other).bounds();
                        assert!(
                            a.right() <= b.left() + px(0.5)
                                || b.right() <= a.left() + px(0.5)
                                || a.bottom() <= b.top() + px(0.5)
                                || b.bottom() <= a.top() + px(0.5),
                            "Preferences controls overlap: {id}, {other}"
                        );
                    }
                }
            })
            .unwrap();
            if reached.iter().all(|reached| *reached) {
                break;
            }
            scroll_preferences(cx, reader, preferences, -64.);
        }
        for (id, reached) in controls.iter().zip(reached) {
            assert!(
                reached,
                "{language:?} {suffix}: control must be fully visible or scroll-reachable: {id}"
            );
        }
        if width == 440. && !error {
            browser_sort_scroll::exercise_options(cx, reader, preferences);
        }
        scroll_preferences(cx, reader, preferences, -10_000.);
        snapshot(cx, preferences, &format!("{name}-scrolled"));
    }
}

fn capture_preferences_states(
    cx: &mut HeadlessAppContext,
    reader: AnyWindowHandle,
    view: &Entity<ReaderView>,
) {
    let preferences = open_preferences(cx, reader, view);
    // Exercise selected states through production callbacks, not direct model mutation.
    for (id, selected) in [
        ("remember-position", false),
        ("remember-position", true),
        ("resume-on-startup", false),
        ("resume-on-startup", true),
        ("reading-direction-ltr", true),
        ("reading-direction-ltr", true),
        ("reading-direction-rtl", true),
        ("深灰", true),
        ("紙色", true),
        ("黑色", true),
    ] {
        reach_preference(cx, reader, preferences, id);
        cx.update_window(preferences, |_, window, cx| window.click(id, cx))
            .unwrap();
        settle_windows(cx, &[reader, preferences]);
        cx.update_window(preferences, |_, window, _| {
            assert_eq!(window.find(id).checked(), Some(selected))
        })
        .unwrap();
    }
    for language in Language::ALL {
        let id = format!("language-{}", language.code());
        reach_preference(cx, reader, preferences, &id);
        cx.update_window(preferences, |_, window, cx| window.click(id, cx))
            .unwrap();
        settle_windows(cx, &[reader, preferences]);
        cx.update_window(preferences, |_, window, _| {
            assert_eq!(window.find("remember-position").checked(), Some(true));
            assert_eq!(window.find("reading-direction-rtl").checked(), Some(true));
            assert_eq!(window.find("reading-direction-ltr").checked(), Some(false));
            for id in ["黑色", "深灰", "紙色"] {
                assert_eq!(window.find(id).checked(), Some(id == "黑色"));
            }
        })
        .unwrap();
        capture_preferences_sizes(cx, reader, preferences, language, false);
    }
    // Reader input remains live while Preferences is open, and updates both views.
    for rtl in [false, true] {
        cx.update_window(reader, |_, window, cx| window.click("direction", cx))
            .unwrap();
        settle_windows(cx, &[reader, preferences]);
        cx.update_window(preferences, |_, window, _| {
            assert_eq!(window.find("reading-direction-rtl").checked(), Some(rtl));
            assert_eq!(window.find("reading-direction-ltr").checked(), Some(!rtl));
        })
        .unwrap();
    }
    let before = page(cx, reader);
    cx.update_window(preferences, |_, window, cx| {
        for key in ["space", "right", "left", "+", "b"] {
            window.press(key, cx);
        }
    })
    .unwrap();
    settle_windows(cx, &[reader, preferences]);
    assert_eq!(
        page(cx, reader),
        before,
        "Preferences keys must not navigate the reader"
    );
    // Native Preferences close must leave the reader geometry and book intact.
    let viewport = cx
        .update_window(reader, |_, window, _| window.find("viewer").bounds())
        .unwrap();
    cx.update_window(preferences, |_, window, cx| window.press("escape", cx))
        .unwrap();
    settle(cx, reader);
    assert_eq!(page(cx, reader), before);
    assert_eq!(
        cx.update_window(reader, |_, window, _| window.find("viewer").bounds())
            .unwrap(),
        viewport
    );
    assert!(cx.update_window(preferences, |_, _, _| ()).is_err());
    let reopened = open_preferences(cx, reader, view);
    assert_ne!(reopened, preferences);
}

fn page(cx: &mut HeadlessAppContext, window: AnyWindowHandle) -> String {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("page-input").value().unwrap().to_string()
    })
    .unwrap()
}

fn smoke_output_dir() -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ui-smoke");
    std::fs::create_dir_all(&path).unwrap();
    path
}

fn snapshot(
    cx: &mut HeadlessAppContext,
    window: AnyWindowHandle,
    name: &str,
) -> Option<image::RgbaImage> {
    #[cfg(target_os = "macos")]
    {
        use image::{
            ExtendedColorType, ImageEncoder,
            codecs::png::{CompressionType, FilterType, PngEncoder},
        };
        use std::{fs::File, io::BufWriter};

        let screenshot = cx
            .capture_screenshot(window)
            .expect("Metal offscreen rendering is required");
        let file = File::create(smoke_output_dir().join(format!("{name}.png"))).unwrap();
        let mut output = BufWriter::new(file);
        PngEncoder::new_with_quality(&mut output, CompressionType::Fast, FilterType::Sub)
            .write_image(
                screenshot.as_raw(),
                screenshot.width(),
                screenshot.height(),
                ExtendedColorType::Rgba8,
            )
            .unwrap();
        output.flush().unwrap();
        Some(screenshot)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (cx, window, name);
        None
    }
}

fn assert_zoom_closed(window: &Window, label: &str) {
    assert_eq!(window.find_all("zoom-trigger").len(), 1);
    assert_eq!(window.find("zoom-trigger").label(), Some(label));
    assert!(window.try_find("zoom-panel").is_none());
    assert!(window.try_find("zoom-input").is_none());
}

fn assert_zoom_panel_in_viewport(window: &Window) {
    assert_eq!(window.find_all("zoom-panel").len(), 1);
    let panel = window.find("zoom-panel");
    assert!(panel.visible());
    let bounds = panel.bounds();
    let viewport = window.viewport_size();
    assert!(bounds.size.width > px(0.) && bounds.size.height > px(0.));
    assert!(
        bounds.left() >= px(0.)
            && bounds.top() >= px(0.)
            && bounds.right() <= viewport.width
            && bounds.bottom() <= viewport.height,
        "zoom popup must stay inside the window: {bounds:?}, viewport: {viewport:?}"
    );
    for id in [
        "zoom-input",
        "zoom-in",
        "zoom-out",
        "zoom-fit-window",
        "zoom-fit-width",
        "zoom-fit-height",
        "zoom-original",
    ] {
        assert!(
            window.find(id).visible(),
            "popup control must be visible: {id}"
        );
    }
}

fn capture_zoom_states(cx: &mut HeadlessAppContext, window: AnyWindowHandle) {
    for (width, height, suffix) in [(1280., 800., "1280x800"), (960., 640., "960x640")] {
        cx.update_window(window, |_, window, cx| {
            window.resize(size(px(width), px(height)));
            // TestPlatform changes its bounds without a native resize callback.
            window.bounds_changed(cx);
        })
        .unwrap();
        settle(cx, window);
        cx.update_window(window, |_, window, _| {
            assert_eq!(window.viewport_size(), size(px(width), px(height)));
            assert_zoom_closed(window, "縮放設定，適合視窗，100%");
        })
        .unwrap();
        snapshot(cx, window, &format!("zoom-closed-{suffix}"));

        cx.update_window(window, |_, window, cx| window.click("zoom-trigger", cx))
            .unwrap();
        settle(cx, window);
        cx.update_window(window, |_, window, _| {
            assert_zoom_panel_in_viewport(window);
            let viewer = window.find("viewer").bounds().size;
            let scale = 1.0_f64
                .min(f64::from(f32::from(viewer.width) - 24.) / 320.)
                .min(f64::from(f32::from(viewer.height) - 24.) / 480.);
            let input: f64 = window.find("zoom-input").value().unwrap().parse().unwrap();
            assert!(
                (input - scale * 100.).abs() < 0.0051,
                "zoom input must match the fitted page, including fractional percentages"
            );
        })
        .unwrap();
        snapshot(cx, window, &format!("zoom-open-{suffix}"));

        cx.update_window(window, |_, window, cx| {
            window.click("zoom-in", cx);
            assert_zoom_panel_in_viewport(window);
            window.click("zoom-out", cx);
            assert_zoom_panel_in_viewport(window);
            window.click("zoom-input", cx);
            window.press(
                if cfg!(target_os = "macos") {
                    "cmd-a"
                } else {
                    "ctrl-a"
                },
                cx,
            );
            window.input("200%", cx);
            window.press("enter", cx);
        })
        .unwrap();
        settle(cx, window);
        cx.update_window(window, |_, window, _| {
            assert_zoom_closed(window, "縮放設定，自訂縮放，200%");
        })
        .unwrap();
        snapshot(cx, window, &format!("zoom-custom-{suffix}"));

        cx.update_window(window, |_, window, cx| {
            window.click("zoom-trigger", cx);
            window.click("zoom-fit-window", cx);
            assert_zoom_closed(window, "縮放設定，適合視窗，100%");
        })
        .unwrap();
        settle(cx, window);
    }
    // Keep the existing rendering workflows at their original size and state.
    cx.update_window(window, |_, window, cx| {
        window.resize(size(px(1280.), px(800.)));
        window.bounds_changed(cx);
        window.press("home", cx);
    })
    .unwrap();
    settle(cx, window);
    cx.update_window(window, |_, window, _| {
        assert_eq!(window.viewport_size(), size(px(1280.), px(800.)));
        assert_eq!(window.find("page-input").value(), Some("1"));
        assert_zoom_closed(window, "縮放設定，適合視窗，100%");
    })
    .unwrap();
}

fn assert_sidebar_tabs_in_bounds(window: &Window, language: Language) {
    let sidebar = window.find("sidebar");
    assert_eq!(sidebar.label(), Some(language.text(Text::Sidebar)));
    let bounds = sidebar.bounds();
    for (id, text) in [
        ("檔案", Text::File),
        ("縮圖", Text::Thumbnails),
        ("最近開啟", Text::Recent),
    ] {
        let tab = window.find(id);
        assert_eq!(tab.label(), Some(language.text(text)));
        assert!(tab.visible());
        let tab_bounds = tab.bounds();
        assert!(
            tab_bounds.left() >= bounds.left()
                && tab_bounds.top() >= bounds.top()
                && tab_bounds.right() <= bounds.right()
                && tab_bounds.bottom() <= bounds.bottom(),
            "translated sidebar tab must stay inside the sidebar: {language:?}, {id}, {tab_bounds:?}, sidebar: {bounds:?}"
        );
    }
}

fn capture_language_states(
    cx: &mut HeadlessAppContext,
    window: AnyWindowHandle,
    view: &Entity<ReaderView>,
) {
    const LANGUAGES: [(Language, &str, &str, &str); 3] = [
        (Language::English, "language-en", "English", "en"),
        (Language::Japanese, "language-ja", "日本語", "ja"),
        (
            Language::TraditionalChinese,
            "language-zh-Hant",
            "正體中文",
            "zh-TW",
        ),
    ];
    cx.update_window(window, |_, window, cx| window.click("expand-sidebar", cx))
        .unwrap();
    settle(cx, window);
    let preferences = open_preferences(cx, window, view);
    for (language, id, _, component_locale) in LANGUAGES {
        reach_preference(cx, window, preferences, id);
        cx.update_window(preferences, |_, window, cx| window.click(id, cx))
            .unwrap();
        settle_windows(cx, &[window, preferences]);
        cx.update_window(preferences, |_, window, _| {
            assert_eq!(&*gpui_kit::component::locale(), component_locale);
            for (choice, choice_id, label, _) in LANGUAGES {
                assert_eq!(window.find(choice_id).label(), Some(label));
                assert_eq!(window.find(choice_id).checked(), Some(choice == language));
            }
        })
        .unwrap();
        cx.update_window(window, |_, window, cx| {
            assert_eq!(
                window.find("preferences").label(),
                Some(language.text(Text::Preferences))
            );
            assert_eq!(
                window.find("page-input").label(),
                Some(language.text(Text::PageNumber))
            );
            assert_eq!(window.find("page-input").value(), Some("1"));
            assert_sidebar_tabs_in_bounds(window, language);
            let trigger = window.find("zoom-trigger");
            let label = trigger.label().unwrap();
            assert!(label.starts_with(language.text(Text::ZoomSettings)), "{label}");
            assert!(label.contains(language.text(Text::FitWindow)), "{label}");
            assert!(label.contains("100%"), "{label}");
            if let Some(menus) = cx.get_menus() {
                for text in [Text::Preferences, Text::FitWindow] {
                    assert!(menus.iter().flat_map(|menu| &menu.items).any(|item| {
                        matches!(item, OwnedMenuItem::Action { name, .. } if name == language.text(text))
                    }));
                }
            }
            // Also check the accessible reader menu on every platform.
            reader_menu::open_menu_section(window, language.text(Text::Zoom), cx);
        })
        .unwrap();
        settle(cx, window);
        cx.update_window(window, |_, window, cx| {
            assert!(
                window
                    .within("submenu")
                    .find_by_label(language.text(Text::FitWindow))
                    .visible()
            );
            window.press("escape", cx);
        })
        .unwrap();
        settle(cx, window);
        cx.update_window(window, |_, window, cx| {
            window.click("zoom-trigger", cx);
            assert_zoom_panel_in_viewport(window);
            assert_eq!(
                window.find("zoom-panel").label(),
                Some(language.text(Text::ZoomSettings))
            );
            assert_eq!(
                window.find("zoom-fit-window").label(),
                Some(language.text(Text::FitWindow))
            );
        })
        .unwrap();
        settle(cx, window);
        snapshot(cx, window, &format!("i18n-{}", language.code()));
        for (width, height, suffix) in [(960., 640., "960x640"), (800., 540., "800x540")] {
            cx.update_window(window, |_, window, cx| {
                window.resize(size(px(width), px(height)));
                window.bounds_changed(cx);
            })
            .unwrap();
            settle(cx, window);
            cx.update_window(window, |_, window, _| {
                assert_sidebar_tabs_in_bounds(window, language);
                assert_zoom_panel_in_viewport(window);
            })
            .unwrap();
            snapshot(cx, window, &format!("i18n-{}-{suffix}", language.code()));
        }
        cx.update_window(window, |_, window, cx| {
            window.resize(size(px(1280.), px(800.)));
            window.bounds_changed(cx);
            window.press("escape", cx);
        })
        .unwrap();
        settle(cx, window);
    }
    // Retain the Traditional Chinese baseline for the existing workflow.
    cx.update_window(window, |_, window, cx| {
        window.click("inspector-image", cx);
        assert_zoom_closed(window, "縮放設定，適合視窗，100%");
    })
    .unwrap();
    settle(cx, window);
}

fn assert_desktop_geometry(window: &Window, language: Language) {
    let viewport = Bounds::new(Default::default(), window.viewport_size());
    let inside = |inner: Bounds<_>, outer: Bounds<_>| {
        assert!(
            inner.left() >= outer.left() - px(0.5)
                && inner.top() >= outer.top() - px(0.5)
                && inner.right() <= outer.right() + px(0.5)
                && inner.bottom() <= outer.bottom() + px(0.5),
            "desktop bounds must stay inside their owner: {inner:?}, {outer:?}"
        );
    };
    let disjoint = |a: Bounds<_>, b: Bounds<_>| {
        assert!(
            a.right() <= b.left() + px(0.5)
                || b.right() <= a.left() + px(0.5)
                || a.bottom() <= b.top() + px(0.5)
                || b.bottom() <= a.top() + px(0.5),
            "desktop controls overlap: {a:?}, {b:?}"
        );
    };
    let viewer = window.find("viewer").bounds();
    assert!(
        viewer.size.width >= px(280.),
        "reader must keep 280 logical pixels: {viewer:?}"
    );
    inside(viewer, viewport);
    for (owner, ids) in [
        (
            "reader-toolbar",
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
            ][..],
        ),
        (
            "reader-status",
            &[
                "previous",
                "page-input",
                "next",
                "reading-progress",
                "info-trigger",
            ][..],
        ),
    ] {
        let bounds = window.find(owner).bounds();
        inside(bounds, viewport);
        disjoint(bounds, viewer);
        for (index, id) in ids.iter().enumerate() {
            let button = window.find(*id);
            assert!(button.visible(), "{id}");
            inside(button.bounds(), bounds);
            for other in &ids[index + 1..] {
                disjoint(button.bounds(), window.find(*other).bounds());
            }
        }
    }
    if let Some(sidebar) = window.try_find("sidebar") {
        inside(sidebar.bounds(), viewport);
        disjoint(sidebar.bounds(), viewer);
        if let Some(expand) = window.try_find("expand-sidebar") {
            assert_eq!(sidebar.bounds().size.width, px(80.));
            inside(expand.bounds(), sidebar.bounds());
            assert_eq!(expand.label(), Some(language.text(Text::ExpandSidebar)));
        } else {
            assert_sidebar_tabs_in_bounds(window, language);
        }
    }
    if let Some(inspector) = window.try_find("inspector") {
        inside(inspector.bounds(), viewport);
        disjoint(inspector.bounds(), viewer);
        assert!(window.try_find("inspector-reading").is_none());
        let tabs = ["inspector-image", "inspector-playback"];
        for (index, id) in tabs.iter().enumerate() {
            inside(window.find(*id).bounds(), inspector.bounds());
            for other in &tabs[index + 1..] {
                disjoint(window.find(*id).bounds(), window.find(*other).bounds());
            }
        }
    }
}

fn assert_info_in_viewport(window: &Window) {
    let panel = window.find("info-panel");
    assert!(panel.visible());
    let bounds = panel.bounds();
    let viewport = window.viewport_size();
    assert!(bounds.size.width > px(0.) && bounds.size.height > px(0.));
    assert!(
        bounds.left() >= px(0.)
            && bounds.top() >= px(0.)
            && bounds.right() <= viewport.width
            && bounds.bottom() <= viewport.height
    );
    assert_eq!(window.find("info-name").label(), Some("1.png"));
    assert_eq!(window.find("info-dimensions").label(), Some("320×480"));
    assert!(window.find("info-size").label().unwrap().ends_with(" KiB"));
}

fn capture_desktop_states(
    cx: &mut HeadlessAppContext,
    window: AnyWindowHandle,
    view: &Entity<ReaderView>,
    sender: &mpsc::Sender<Vec<PathBuf>>,
    folder: &std::path::Path,
) {
    for (language, language_id) in [
        (Language::English, "language-en"),
        (Language::Japanese, "language-ja"),
        (Language::TraditionalChinese, "language-zh-Hant"),
    ] {
        let preferences = open_preferences(cx, window, view);
        reach_preference(cx, window, preferences, language_id);
        cx.update_window(preferences, |_, window, cx| window.click(language_id, cx))
            .unwrap();
        settle_windows(cx, &[window, preferences]);
        for (width, height, suffix) in [
            (1280., 800., "1280x800"),
            (960., 640., "960x640"),
            (800., 540., "800x540"),
        ] {
            cx.update_window(window, |_, window, cx| {
                window.resize(size(px(width), px(height)));
                window.bounds_changed(cx);
            })
            .unwrap();
            settle(cx, window);
            for (id, name) in [
                ("inspector-image", "image"),
                ("inspector-playback", "playback"),
            ] {
                cx.update_window(window, |_, window, cx| {
                    window.click(id, cx);
                    assert_desktop_geometry(window, language);
                    assert!(window.try_find("inspector-reading").is_none());
                    for choice in ["inspector-image", "inspector-playback"] {
                        assert_eq!(window.find(choice).checked(), Some(choice == id));
                    }
                    assert_eq!(window.try_find("reset-filters").is_some(), name == "image");
                    assert!(window.try_find("remember-position").is_none());
                    assert_eq!(
                        window.try_find("interval-input").is_some(),
                        name == "playback"
                    );
                })
                .unwrap();
                settle(cx, window);
                snapshot(
                    cx,
                    window,
                    &format!("desktop-{}-{suffix}-{name}", language.code()),
                );
            }
            for (toggle, absent, name) in [
                ("sidebar-toggle", "sidebar", "sidebar-closed"),
                ("inspector-toggle", "inspector", "both-closed"),
                ("sidebar-toggle", "inspector", "inspector-closed"),
            ] {
                cx.update_window(window, |_, window, cx| {
                    window.click(toggle, cx);
                    assert!(window.try_find(absent).is_none());
                    assert_desktop_geometry(window, language);
                })
                .unwrap();
                settle(cx, window);
                snapshot(
                    cx,
                    window,
                    &format!("desktop-{}-{suffix}-{name}", language.code()),
                );
            }
            cx.update_window(window, |_, window, cx| {
                window.click("inspector-toggle", cx);
                window.click("info-trigger", cx);
                assert_info_in_viewport(window);
                let before = window.find("zoom-trigger").label().unwrap().to_owned();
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
                assert_eq!(window.find("zoom-trigger").label(), Some(before.as_str()));
                window.dispatch_event(
                    PlatformInput::ModifiersChanged(gpui_kit::ModifiersChangedEvent::default()),
                    cx,
                );
            })
            .unwrap();
            settle(cx, window);
            snapshot(
                cx,
                window,
                &format!("desktop-{}-{suffix}-information", language.code()),
            );
            cx.update_window(window, |_, window, cx| {
                window.press("escape", cx);
                assert!(window.try_find("info-panel").is_none());
            })
            .unwrap();
            sender
                .send(vec![folder.join("missing-desktop.cbz")])
                .unwrap();
            settle(cx, window);
            cx.update_window(window, |_, window, _| {
                let status = window.find("status-message");
                assert!(status.visible());
                assert!(status.label().unwrap().contains("missing-desktop.cbz"));
                assert_eq!(window.find("page-input").value(), Some("1"));
                assert_desktop_geometry(window, language);
            })
            .unwrap();
            snapshot(
                cx,
                window,
                &format!("desktop-{}-{suffix}-error", language.code()),
            );
            sender.send(vec![folder.to_path_buf()]).unwrap();
            settle(cx, window);
        }
        cx.update_window(window, |_, window, cx| {
            window.resize(size(px(1280.), px(800.)));
            window.bounds_changed(cx);
        })
        .unwrap();
        settle(cx, window);
        for (left, delta) in [(true, 24.), (false, -24.), (true, -24.), (false, 24.)] {
            cx.update_window(window, |_, window, cx| {
                let viewer = window.find("viewer").bounds();
                let x = if left { viewer.left() } else { viewer.right() };
                window.drag(
                    point(x, viewer.center().y),
                    point(x + px(delta), viewer.center().y),
                    cx,
                );
                assert_desktop_geometry(window, language);
            })
            .unwrap();
            settle(cx, window);
            snapshot(
                cx,
                window,
                &format!(
                    "desktop-{}-1280x800-drag-{}-{}",
                    language.code(),
                    if left { "sidebar" } else { "inspector" },
                    if delta > 0. { "right" } else { "left" }
                ),
            );
        }
    }
    cx.update_window(window, |_, window, cx| {
        window.click("inspector-image", cx);
        assert_zoom_closed(window, "縮放設定，適合視窗，100%");
        assert_eq!(window.find("page-input").value(), Some("1"));
    })
    .unwrap();
    settle(cx, window);
}

fn capture_preferences_errors(cx: &mut HeadlessAppContext, temporary: &Path, folder: &Path) {
    const INVALID: &[u8] = b"{broken\n";
    for language in Language::ALL {
        let directory = temporary.join(format!("preferences-error-{}", language.code()));
        std::fs::create_dir(&directory).unwrap();
        let settings_path = directory.join("settings.json");
        std::fs::write(&settings_path, INVALID).unwrap();
        let warning = AppSettings::load_from(&settings_path).unwrap_err();
        let mut settings = AppSettings::default();
        settings.preferences.language = language;
        let (sender, launches) = mpsc::channel();
        let expected_warning = language.format(Text::SettingsError, &[("error", warning.clone())]);
        let (reader, view) =
            open_reader_fixture(cx, settings_path.clone(), settings, Some(warning), launches);
        sender.send(vec![folder.to_path_buf()]).unwrap();
        settle(cx, reader);
        assert_eq!(page(cx, reader), "1");
        let preferences = open_preferences(cx, reader, &view);
        cx.update_window(preferences, |_, window, _| {
            assert_eq!(
                window.find("settings-save-error").label(),
                Some(expected_warning.as_str())
            );
        })
        .unwrap();
        capture_preferences_sizes(cx, reader, preferences, language, true);
        assert_eq!(
            std::fs::read(&settings_path).unwrap(),
            INVALID,
            "rendering and navigation must not replace corrupt settings"
        );
        reach_preference(cx, reader, preferences, "reset-corrupt-settings");
        cx.update_window(preferences, |_, window, cx| {
            window.click("reset-corrupt-settings", cx)
        })
        .unwrap();
        settle_windows(cx, &[reader, preferences]);
        let backups: Vec<_> = std::fs::read_dir(&directory)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path != &settings_path)
            .collect();
        assert_eq!(
            backups.len(),
            1,
            "explicit reset must create exactly one backup"
        );
        assert_eq!(
            std::fs::read(&backups[0]).unwrap(),
            INVALID,
            "backup must preserve the exact original bytes"
        );
        assert_eq!(
            AppSettings::load_from(&settings_path).unwrap(),
            AppSettings::default()
        );
        cx.update_window(preferences, |_, window, _| {
            assert!(window.try_find("reset-corrupt-settings").is_none())
        })
        .unwrap();
        scroll_preferences(cx, reader, preferences, 10_000.);
        snapshot(
            cx,
            preferences,
            &format!("preferences-{}-reset", language.code()),
        );
        // Remove fixture windows directly. Do not dispatch the application Quit command.
        for handle in [preferences, reader] {
            cx.update_window(handle, |_, window, _| window.remove_window())
                .unwrap();
        }
        cx.run_until_parked();
        drop(view);
    }
}

fn browser_shell_bounds(window: &Window) -> Vec<Option<Bounds<gpui_kit::Pixels>>> {
    let mut bounds: Vec<_> = [
        "reader-toolbar",
        "reader-status",
        "sidebar",
        "inspector",
        "viewer",
    ]
    .into_iter()
    .map(|id| window.try_find(id).map(|node| node.bounds()))
    .collect();
    bounds.push(Some(window.find("main-menu").bounds()));
    bounds
}

fn browser_controls_in_bounds(window: &Window, language: Language) {
    assert_desktop_geometry(window, language);
    let disjoint = |a: Bounds<_>, b: Bounds<_>| {
        assert!(
            a.right() <= b.left() + px(0.5)
                || b.right() <= a.left() + px(0.5)
                || a.bottom() <= b.top() + px(0.5)
                || b.bottom() <= a.top() + px(0.5),
            "browser controls overlap: {a:?}, {b:?}"
        );
    };
    let toolbar = window.find("reader-toolbar").bounds();
    let toggle = window.find("browser-toggle");
    assert!(contains_bounds(toolbar, toggle.bounds()));
    assert!(!toggle.label().unwrap_or_default().is_empty());
    for id in [
        "open",
        "sidebar-toggle",
        "mode-single",
        "mode-spread",
        "mode-continuous",
        "zoom-trigger",
        "direction",
        "bookmark",
        "inspector-toggle",
        "fullscreen",
        "preferences",
    ] {
        disjoint(toggle.bounds(), window.find(id).bounds());
    }
    let central = window.find("viewer").bounds();
    let grid = window.find("browser-grid").bounds();
    assert!(contains_bounds(central, grid));
    let header = window.find("browser-header").bounds();
    let location = window.find("browser-location").bounds();
    let actions = window.find("browser-actions").bounds();
    if central.size.width >= px(760.) {
        assert!(header.size.height <= px(36.));
        assert!((location.center().y - actions.center().y).abs() < px(1.));
        assert!(location.right() <= actions.left());
    } else {
        assert!(header.size.height <= px(72.));
        assert!(location.bottom() <= actions.top());
    }
    let ids = [
        "browser-search",
        "browser-parent",
        "browser-sort",
        "browser-refresh",
    ];
    assert!(window.try_find("browser-open").is_none());
    for (index, id) in ids.iter().enumerate() {
        let control = window.find(*id);
        assert!(control.visible(), "browser control: {language:?}, {id}");
        assert!(
            !control.label().unwrap_or_default().is_empty(),
            "{id} needs a name"
        );
        assert!(
            contains_bounds(central, control.bounds()),
            "{language:?}: {id} {:?} must stay in the central slot {central:?}",
            control.bounds(),
        );
        disjoint(control.bounds(), grid);
        for other in &ids[index + 1..] {
            disjoint(control.bounds(), window.find(*other).bounds());
        }
    }
    if let Some(inspector) = window.try_find("inspector") {
        let tab = window.find("inspector-browser");
        assert!(contains_bounds(inspector.bounds(), tab.bounds()));
        for id in ["inspector-image", "inspector-playback"] {
            disjoint(tab.bounds(), window.find(id).bounds());
        }
    }
}

// Use separate windows and settings files. Do not change the existing reader workflow.
fn capture_browser_states(cx: &mut HeadlessAppContext, temporary: &Path, folder: &Path) {
    let source = folder.join("2.png").canonicalize().unwrap();
    let original_bytes = std::fs::read(&source).unwrap();
    let original_windows = cx.update(|cx| cx.windows().len());
    for language in Language::ALL {
        let mut settings = AppSettings::default();
        settings.preferences.language = language;
        settings.preferences.panel_layout.inspector_visible = true;
        settings.preferences.panel_layout.sidebar_width = 272;
        settings.preferences.panel_layout.inspector_width = 300;
        let (sender, launches) = mpsc::channel();
        let (reader, view) = open_reader_fixture(
            cx,
            temporary.join(format!("browser-{}.json", language.code())),
            settings,
            None,
            launches,
        );
        settle(cx, reader);
        cx.update_window(reader, |_, window, cx| {
            assert!(window.find("browser-grid").visible());
            assert_eq!(window.find("browser-toggle").disabled(), Some(true));
            assert!(window.try_find("browser-resume").is_none());
            assert!(window.try_find("browser-shuffle").is_none());
            window.press("escape", cx);
            assert!(window.find("browser-grid").visible());
        })
        .unwrap();
        sender.send(vec![source.clone()]).unwrap();
        settle(cx, reader);
        assert_eq!(page(cx, reader), "2");
        for (width, height, suffix) in [
            (1280., 800., "1280x800"),
            (960., 640., "960x640"),
            (800., 540., "800x540"),
        ] {
            cx.update_window(reader, |_, window, cx| {
                window.resize(size(px(width), px(height)));
                window.bounds_changed(cx);
            })
            .unwrap();
            settle(cx, reader);
            for (toggle, panels) in [
                (None, "both"),
                (Some("sidebar-toggle"), "right"),
                (Some("inspector-toggle"), "neither"),
                (Some("sidebar-toggle"), "left"),
            ] {
                if let Some(toggle) = toggle {
                    cx.update_window(reader, |_, window, cx| window.click(toggle, cx))
                        .unwrap();
                    settle(cx, reader);
                }
                let before = cx
                    .update_window(reader, |_, window, cx| {
                        window.click("viewer", cx);
                        assert_desktop_geometry(window, language);
                        assert_eq!(window.find("page-input").value(), Some("2"));
                        browser_shell_bounds(window)
                    })
                    .unwrap();
                snapshot(
                    cx,
                    reader,
                    &format!("browser-{}-{suffix}-{panels}-reading", language.code()),
                );
                cx.update_window(reader, |_, window, cx| window.press("backspace", cx))
                    .unwrap();
                settle(cx, reader);
                cx.update_window(reader, |_, window, _| {
                    assert_eq!(
                        browser_shell_bounds(window),
                        before,
                        "only central content can change"
                    );
                    browser_controls_in_bounds(window, language);
                    assert_eq!(window.find("browser-search").value(), Some(""));
                    assert_eq!(
                        window
                            .within("browser-grid")
                            .find_by_label("2.png")
                            .checked(),
                        Some(true)
                    );
                    assert_eq!(window.find("next").disabled(), Some(true));
                    assert_eq!(window.find("zoom-trigger").disabled(), Some(true));
                })
                .unwrap();
                snapshot(
                    cx,
                    reader,
                    &format!("browser-{}-{suffix}-{panels}-browsing", language.code()),
                );
                // Text editing must not run the browser Backspace or Enter commands.
                cx.update_window(reader, |_, window, cx| {
                    window.click("browser-search", cx);
                    let search = window.find("browser-search");
                    assert_eq!(
                        search.focused(),
                        Some(true),
                        "search center must focus the field: {language:?} {suffix} {panels}, {:?}",
                        search.bounds(),
                    );
                    window.input("2.pngx", cx);
                    window.press("backspace", cx);
                    window.press("enter", cx);
                    assert_eq!(window.find("browser-search").value(), Some("2.png"));
                    assert!(window.find("browser-grid").visible());
                    window.press(
                        if cfg!(target_os = "macos") {
                            "cmd-a"
                        } else {
                            "ctrl-a"
                        },
                        cx,
                    );
                    window.press("backspace", cx);
                    // Resume explicitly. Clicking the grid's center can select
                    // a different tile and is not a neutral way to blur search.
                    window.click("browser-toggle", cx);
                })
                .unwrap();
                settle(cx, reader);
                cx.update_window(reader, |_, window, _| {
                    assert!(window.try_find("browser-grid").is_none());
                    assert_eq!(window.find("page-input").value(), Some("2"));
                    assert_eq!(browser_shell_bounds(window), before);
                })
                .unwrap();
            }
            cx.update_window(reader, |_, window, cx| window.click("inspector-toggle", cx))
                .unwrap();
            settle(cx, reader);
        }
        // Browser tools use the existing inspector, not a new window or overlay.
        cx.update_window(reader, |_, window, cx| {
            window.click("browser-toggle", cx);
            window.click("inspector-browser", cx);
            assert!(window.find("browser-tools").visible());
            assert_eq!(window.find("inspector-browser").checked(), Some(true));
            assert!(contains_bounds(
                window.find("inspector").bounds(),
                window.find("inspector-content").bounds()
            ));
        })
        .unwrap();
        // The existing inspector is scrollable. At minimum window height its
        // content may be taller than the pane; each control must be reachable.
        for id in [
            "browser-tile-width",
            "browser-show-names",
            "browser-metadata",
        ] {
            let mut reached = false;
            for _ in 0..16 {
                reached = cx
                    .update_window(reader, |_, window, _| {
                        contains_bounds(
                            window.find("inspector-content").bounds(),
                            window.find(id).bounds(),
                        )
                    })
                    .unwrap();
                if reached {
                    break;
                }
                cx.update_window(reader, |_, window, cx| {
                    window.scroll(
                        "inspector-content",
                        ScrollDelta::Pixels(point(px(0.), px(-64.))),
                        cx,
                    );
                })
                .unwrap();
                settle(cx, reader);
            }
            assert!(reached, "browser tool must be scroll-reachable: {id}");
        }
        cx.update_window(reader, |_, window, cx| window.click("browser-toggle", cx))
            .unwrap();
        settle(cx, reader);
        assert_eq!(page(cx, reader), "2");
        assert_eq!(cx.update(|cx| cx.windows().len()), original_windows + 1);
        cx.update_window(reader, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();
        drop(view);
        drop(sender);
        assert_eq!(cx.update(|cx| cx.windows().len()), original_windows);
    }
    assert_eq!(std::fs::read(source).unwrap(), original_bytes);
}

// Files coverage uses separate windows and native fixtures. Keep the original
// reader and central-browser capture workflows unchanged.
fn capture_files_states(cx: &mut HeadlessAppContext, temporary: &Path, source_folder: &Path) {
    let root = temporary.join("files-native-漫畫");
    std::fs::create_dir(&root).unwrap();
    let source = root.join("1.png");
    std::fs::copy(source_folder.join("2.png"), &source).unwrap();
    let series = format!("長い名前-漫畫-{}", "readable-name-".repeat(10));
    let long_name = format!("{series}-10 [修訂] [繁中].png");
    std::fs::copy(&source, root.join(format!("{series}-10 [初版] [繁中].png"))).unwrap();
    std::fs::copy(source_folder.join("1.png"), root.join(&long_name)).unwrap();
    let a = root.join("folder2");
    let b = root.join("folder10");
    for folder in [&a, &b] {
        std::fs::create_dir(folder).unwrap();
        std::fs::copy(&source, folder.join("child.png")).unwrap();
    }
    let root = root.canonicalize().unwrap();
    let source = root.join("1.png");
    let bytes = std::fs::read(&source).unwrap();
    let entry =
        |path: &Path| gpui_kit::SharedString::from(format!("files-entry:{:?}", path.as_os_str()));
    let toggle =
        |path: &Path| gpui_kit::SharedString::from(format!("files-toggle:{:?}", path.as_os_str()));
    let original_windows = cx.update(|cx| cx.windows().len());
    for language in Language::ALL {
        for sidebar_width in [216, 224, 320] {
            let mut settings = AppSettings::default();
            settings.preferences.language = language;
            settings.preferences.sidebar = true;
            settings.preferences.sidebar_mode = mangameeya_rust::settings::SidebarMode::Files;
            settings.preferences.panel_layout.sidebar_width = sidebar_width;
            // The minimum viewport cannot contain a 320 px Files panel, the
            // inspector, and the required 280 px central slot at the same time.
            settings.preferences.panel_layout.inspector_visible = false;
            let (sender, launches) = mpsc::channel();
            let (reader, view) = open_reader_fixture(
                cx,
                temporary.join(format!("files-{}-{sidebar_width}.json", language.code())),
                settings,
                None,
                launches,
            );
            sender.send(vec![source.clone()]).unwrap();
            settle(cx, reader);
            for folder in [root.join("folder2"), root.join("folder10")] {
                cx.update_window(reader, |_, window, cx| window.click(toggle(&folder), cx))
                    .unwrap();
                settle(cx, reader);
            }
            for (width, height, suffix) in [
                (1280., 800., "1280x800"),
                (960., 640., "960x640"),
                (800., 540., "800x540"),
            ] {
                cx.update_window(reader, |_, window, cx| {
                    window.resize(size(px(width), px(height)));
                    window.bounds_changed(cx);
                    window.click("files-locate", cx);
                })
                .unwrap();
                settle(cx, reader);
                let shell = cx
                    .update_window(reader, |_, window, _| browser_shell_bounds(window))
                    .unwrap();
                for browsing in [false, true] {
                    if browsing {
                        cx.update_window(reader, |_, window, cx| {
                            window.click("browser-toggle", cx)
                        })
                        .unwrap();
                        settle(cx, reader);
                    }
                    cx.update_window(reader, |_, window, cx| window.click("files-locate", cx))
                        .unwrap();
                    settle(cx, reader);
                    cx.update_window(reader, |_, window, _| {
                        assert_desktop_geometry(window, language);
                        assert_eq!(
                            browser_shell_bounds(window),
                            shell,
                            "Files must not alter the shell between central modes"
                        );
                        assert_eq!(window.try_find("browser-grid").is_some(), browsing);
                        assert_eq!(window.find("page-input").value(), Some("1"));
                        let sidebar = window.find("sidebar").bounds();
                        assert!(
                            (f32::from(sidebar.size.width) - sidebar_width as f32).abs() < 1.,
                            "requested Files width: {sidebar_width}, {sidebar:?}"
                        );
                        let panel = window.find("files-panel").bounds();
                        assert!(contains_bounds(sidebar, panel));
                        let tree = window.find("files-tree");
                        assert_eq!(tree.role(), Some(gpui_kit::Role::Tree));
                        assert_eq!(tree.label(), Some(language.text(Text::FilesTree)));
                        assert!(contains_bounds(panel, tree.bounds()));
                        assert!(window.try_find("sidebar-heading").is_none());
                        assert!(window.try_find("sidebar-book-title").is_none());
                        assert!(
                            tree.bounds().size.height >= px(7. * 32.),
                            "Files needs seven complete rows at minimum height"
                        );
                        let controls = [
                            "files-back",
                            "files-parent",
                            "files-locate",
                            "files-hidden",
                            "files-more",
                            "files-ancestors",
                            "files-current-folder",
                            "files-edit-path",
                            "files-search",
                            "files-read-selected",
                        ];
                        for (index, id) in controls.iter().enumerate() {
                            let control = window.find(*id);
                            assert!(
                                control.visible(),
                                "Files control: {language:?} {suffix} {sidebar_width} {id}"
                            );
                            assert!(
                                contains_bounds(panel, control.bounds()),
                                "Files control must fit at every width: {id}"
                            );
                            for other in &controls[index + 1..] {
                                let a = control.bounds();
                                let b = window.find(*other).bounds();
                                assert!(
                                    a.right() <= b.left() + px(0.5)
                                        || b.right() <= a.left() + px(0.5)
                                        || a.bottom() <= b.top() + px(0.5)
                                        || b.bottom() <= a.top() + px(0.5),
                                    "Files controls overlap: {id}, {other}"
                                );
                            }
                        }
                        for (id, text) in [
                            ("files-back", Text::FilesBack),
                            ("files-parent", Text::ParentFolder),
                            ("files-locate", Text::FilesLocate),
                            ("files-hidden", Text::FilesHidden),
                            ("files-more", Text::FilesMore),
                            ("files-edit-path", Text::FilesEditPath),
                            ("files-search", Text::FilesFilterScope),
                        ] {
                            assert_eq!(
                                window.find(id).label(),
                                Some(language.text(text)),
                                "localized Files label: {id}"
                            );
                        }
                        assert_eq!(
                            window.find("files-search-hint").label(),
                            Some(language.text(Text::FilesSearchHint))
                        );
                        let search = window.find("files-search");
                        assert_eq!(
                            search.placeholder(),
                            Some(language.text(Text::FilesSearchLoaded))
                        );
                        assert!(contains_bounds(
                            search.bounds(),
                            window.find("files-search-hint").bounds()
                        ));
                        assert_ne!(window.find("files-read-selected").disabled(), Some(true));
                        let label =
                            language.format(Text::FilesStartAt, &[("name", "1.png".into())]);
                        assert_eq!(
                            window.find("files-read-selected").label(),
                            Some(label.as_str())
                        );
                        assert!(window.find("files-selection-check").visible());
                        let active = window.find(entry(&source));
                        assert!(
                            active.visible() && contains_bounds(tree.bounds(), active.bounds()),
                            "current source must be reachable"
                        );
                        assert_eq!(active.checked(), Some(true));
                        assert!(window.find("files-current-marker").visible());
                        assert!(
                            window.try_find(entry(&root)).is_none(),
                            "location is not a duplicate tree row"
                        );
                    })
                    .unwrap();
                    snapshot(
                        cx,
                        reader,
                        &format!(
                            "files-{}-{suffix}-w{sidebar_width}-{}",
                            language.code(),
                            if browsing { "browsing" } else { "reading" }
                        ),
                    );
                    // Reveal the first siblings independently of the selected row.
                    cx.update_window(reader, |_, window, cx| {
                        window.click("files-locate", cx);
                        window.press("home", cx);
                    })
                    .unwrap();
                    settle(cx, reader);
                    cx.update_window(reader, |_, window, _| {
                        let icon = |path: &Path| {
                            gpui_kit::SharedString::from(format!(
                                "files-icon:{:?}",
                                path.as_os_str()
                            ))
                        };
                        let first = window.find(icon(&root.join("folder2"))).bounds();
                        let second = window.find(icon(&root.join("folder10"))).bounds();
                        assert!(
                            (f32::from(first.left() - second.left())).abs() < 0.5,
                            "sibling icon columns must align"
                        );
                        assert!(contains_bounds(window.find("files-tree").bounds(), first));
                    })
                    .unwrap();
                    // Move past the first folder's child to its sibling.
                    cx.update_window(reader, |_, window, cx| {
                        window.press("down", cx);
                        window.press("down", cx);
                    })
                    .unwrap();
                    settle(cx, reader);
                    cx.update_window(reader, |_, window, _| {
                        let second = window.find(entry(&root.join("folder10")));
                        assert!(second.visible() && contains_bounds(window.find("files-tree").bounds(), second.bounds()), "sibling must be keyboard-reachable: {language:?} {suffix} w{sidebar_width}");
                    }).unwrap();
                    cx.update_window(reader, |_, window, cx| window.press("end", cx))
                        .unwrap();
                    settle(cx, reader);
                    cx.update_window(reader, |_, window, _| {
                        let long = window.find(entry(&root.join(&long_name)));
                        let tree = gpui_kit::ElementId::from("files-tree");
                        let texts = gpui_kit::base::test_support::texts(window);
                        for edition in ["初版", "修訂"] {
                            assert!(
                                texts.iter().any(|text| {
                                    text.path().contains(&tree)
                                        && text.visible()
                                        && text.text().contains(edition)
                                        && text.text().ends_with(".png")
                                }),
                                "compact labels must distinguish {edition} at {sidebar_width}px"
                            );
                        }
                        assert_eq!(
                            long.label(),
                            Some(long_name.as_str()),
                            "long names must retain their complete accessible names"
                        );
                        assert!(
                            long.visible()
                                && contains_bounds(
                                    window.find("files-tree").bounds(),
                                    long.bounds()
                                )
                        );
                        assert_eq!(
                            window.find("page-input").value(),
                            Some("1"),
                            "Files End must not navigate the reader"
                        );
                    })
                    .unwrap();
                    snapshot(
                        cx,
                        reader,
                        &format!(
                            "files-{}-{suffix}-w{sidebar_width}-{}-end",
                            language.code(),
                            if browsing { "browsing" } else { "reading" }
                        ),
                    );
                }
                cx.update_window(reader, |_, window, cx| window.click("browser-toggle", cx))
                    .unwrap();
                settle(cx, reader);
            }
            cx.update_window(reader, |_, window, _| window.remove_window())
                .unwrap();
            cx.run_until_parked();
            drop(view);
            drop(sender);
            assert_eq!(cx.update(|cx| cx.windows().len()), original_windows);
        }
    }
    assert_eq!(
        std::fs::read(source).unwrap(),
        bytes,
        "Files captures must not modify source pages"
    );
}

fn write_developer_frame(stream: &mut TcpStream, value: serde_json::Value) {
    let bytes = serde_json::to_vec(&value).unwrap();
    stream
        .write_all(&(bytes.len() as u32).to_be_bytes())
        .unwrap();
    stream.write_all(&bytes).unwrap();
}

fn read_developer_frame(stream: &mut TcpStream) -> serde_json::Value {
    let mut length = [0; 4];
    stream.read_exact(&mut length).unwrap();
    let length = u32::from_be_bytes(length) as usize;
    assert!(length <= 65536);
    let mut bytes = vec![0; length];
    stream.read_exact(&mut bytes).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

// Enabled sidecars are isolated from every existing disabled-mode scenario.
fn capture_developer_states(cx: &mut HeadlessAppContext, temporary: &Path, folder: &Path) {
    for language in Language::ALL {
        let directory = temporary.join(format!("developer-{}", language.code()));
        std::fs::create_dir(&directory).unwrap();
        mangameeya_rust::developer::DeveloperPreferences { enabled: true }
            .save_to(&directory.join("developer-mode.json"))
            .unwrap();
        let mut settings = AppSettings::default();
        settings.preferences.language = language;
        let (sender, launches) = mpsc::channel();
        let (reader, view) = open_reader_fixture(
            cx,
            directory.join("settings.json"),
            settings,
            None,
            launches,
        );
        sender.send(vec![folder.to_path_buf()]).unwrap();
        settle(cx, reader);
        for section in [
            Text::File,
            Text::View,
            Text::Zoom,
            Text::Navigate,
            Text::Bookmarks,
            Text::Tools,
            Text::Help,
        ] {
            cx.update_window(reader, |_, w, cx| {
                reader_menu::open_menu_section(w, language.text(section), cx);
                w.press("escape", cx);
            })
            .unwrap();
            settle(cx, reader);
        }
        for (trigger, panel) in [
            ("zoom-trigger", "zoom-panel"),
            ("info-trigger", "info-panel"),
        ] {
            cx.update_window(reader, |_, w, cx| {
                w.click(trigger, cx);
                assert!(
                    w.try_find(panel).is_some_and(|panel| panel.visible()),
                    "developer mode must not block {trigger}"
                );
                w.press("escape", cx);
            })
            .unwrap();
            settle(cx, reader);
        }
        let preferences = open_preferences(cx, reader, &view);
        for (width, height) in [(560., 520.), (440., 360.)] {
            cx.update_window(preferences, |_, w, cx| {
                w.resize(size(px(width), px(height)));
                w.bounds_changed(cx);
            })
            .unwrap();
            settle_windows(cx, &[reader, preferences]);
            for (id, text) in [
                ("developer-mode", Text::DeveloperMode),
                ("developer-copy", Text::DeveloperCopy),
                ("developer-select", Text::DeveloperSelect),
                ("developer-disconnect", Text::DeveloperDisconnect),
            ] {
                reach_preference(cx, reader, preferences, id);
                cx.update_window(preferences, |_, w, _| {
                    assert!(preference_in_view(w, id));
                    assert_eq!(w.find(id).label(), Some(language.text(text)));
                })
                .unwrap();
            }
            snapshot(
                cx,
                preferences,
                &format!("developer-{}-{width}x{height}", language.code()),
            );
            reach_preference(cx, reader, preferences, "developer-select");
            cx.update_window(preferences, |_, w, cx| w.click("developer-select", cx))
                .unwrap();
            settle_windows(cx, &[reader, preferences]);
            reach_preference(cx, reader, preferences, "reading-direction-ltr");
            cx.update_window(preferences, |_, w, cx| w.click("reading-direction-ltr", cx))
                .unwrap();
            settle_windows(cx, &[reader, preferences]);
            assert_developer_dialog(cx, preferences);
            snapshot(
                cx,
                preferences,
                &format!("developer-dialog-{}-{width}x{height}", language.code()),
            );
            cx.update_window(preferences, |_, w, cx| w.press("escape", cx))
                .unwrap();
            settle_windows(cx, &[reader, preferences]);
            cx.update_window(preferences, |_, w, _| {
                assert_eq!(w.find("reading-direction-rtl").checked(), Some(true))
            })
            .unwrap();
        }
        cx.update_window(reader, |_, w, cx| {
            w.click("developer-picker", cx);
            assert!(w.try_find("developer-feedback-input").is_none());
        })
        .unwrap();
        let command = cx.update(|cx| cx.read_from_clipboard().unwrap().text().unwrap());
        let parts: Vec<_> = command.split_whitespace().collect();
        assert_eq!(parts[0], "/mangameeya-connect");
        let mut connection =
            TcpStream::connect(("127.0.0.1", parts[1].parse::<u16>().unwrap())).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        write_developer_frame(
            &mut connection,
            serde_json::json!({"v":1,"id":"pair","type":"hello","token":parts[2],"session_id":"rendering-test","workspace":"rendering-test"}),
        );
        let hello = read_developer_frame(&mut connection);
        assert_eq!(hello["type"], "hello_ok");
        let instance = hello["capture_id"].as_str().unwrap().to_owned();
        drop(connection);
        let mut connection =
            TcpStream::connect(("127.0.0.1", parts[1].parse::<u16>().unwrap())).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        let mut probe = 0;
        loop {
            write_developer_frame(
                &mut connection,
                serde_json::json!({"v":1,"id":format!("discover-{probe}"),"type":"discover","instance_id":instance}),
            );
            let discovered = read_developer_frame(&mut connection);
            assert_eq!(discovered["type"], "discovery_result");
            assert_eq!(discovered["instance_id"], instance);
            if discovered["available"] == true {
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
            probe += 1;
        }
        write_developer_frame(
            &mut connection,
            serde_json::json!({"v":1,"id":"approve","type":"pair_request","instance_id":instance,"session_id":"rendering-test","workspace":"rendering-test"}),
        );
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        loop {
            settle_windows(cx, &[reader, preferences]);
            if cx
                .update_window(reader, |_, window, _| {
                    window.try_find("developer-pairing-request").is_some()
                })
                .unwrap()
            {
                break;
            }
            if std::time::Instant::now() >= deadline {
                let state = cx
                    .update_window(reader, |_, window, cx| {
                        (
                            window.has_active_dialog(cx),
                            window.find_all("dialog").len(),
                            window.try_find("developer-feedback-input").is_some(),
                        )
                    })
                    .unwrap();
                panic!("pairing dialog did not appear: {state:?}");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        cx.update_window(preferences, |_, window, _| {
            assert!(window.try_find("developer-pairing-request").is_none());
        })
        .unwrap();
        snapshot(
            cx,
            reader,
            &format!("developer-pairing-{}", language.code()),
        );
        cx.update_window(reader, |_, window, cx| {
            assert_eq!(
                window.find("ok").label(),
                Some(language.text(Text::DeveloperPairAllow))
            );
            assert_eq!(
                window.find("cancel").label(),
                Some(language.text(Text::DeveloperPairDeny))
            );
            window.click("ok", cx);
        })
        .unwrap();
        assert_eq!(read_developer_frame(&mut connection)["type"], "hello_ok");
        settle_windows(cx, &[reader, preferences]);
        for (width, height) in [(1280., 800.), (800., 540.)] {
            cx.update_window(reader, |_, w, cx| {
                w.resize(size(px(width), px(height)));
                w.bounds_changed(cx);
            })
            .unwrap();
            settle(cx, reader);
            let before = page(cx, reader);
            cx.update_window(reader, |_, w, cx| w.click("developer-picker", cx))
                .unwrap();
            settle(cx, reader);
            cx.update_window(reader, |_, w, cx| w.click("next", cx))
                .unwrap();
            settle(cx, reader);
            assert_eq!(page(cx, reader), before, "picker must not turn the page");
            assert_developer_dialog(cx, reader);
            cx.update_window(reader, |_, w, cx| {
                w.click("developer-feedback-input", cx);
                w.input("First", cx);
                w.press("enter", cx);
                w.input("Second", cx);
                w.click("developer-send", cx);
            })
            .unwrap();
            let feedback = read_developer_frame(&mut connection);
            assert_eq!(feedback["type"], "feedback");
            assert_eq!(feedback["feedback"]["text"], "First\nSecond");
            write_developer_frame(
                &mut connection,
                serde_json::json!({"v":1,"id":feedback["id"],"type":"ack","feedback_id":feedback["id"],"outcome":"failed"}),
            );
            let deadline = std::time::Instant::now() + Duration::from_secs(3);
            loop {
                settle(cx, reader);
                if cx
                    .update_window(reader, |_, w, _| {
                        w.try_find("developer-feedback-status").is_some()
                    })
                    .unwrap()
                {
                    break;
                }
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(
                page(cx, reader),
                before,
                "multiline feedback must not navigate"
            );
            cx.update_window(reader, |_, w, _| {
                assert!(w.find("developer-feedback-status").visible())
            })
            .unwrap();
            snapshot(
                cx,
                reader,
                &format!("developer-reader-{}-{width}x{height}", language.code()),
            );
            cx.update_window(reader, |_, w, cx| w.press("escape", cx))
                .unwrap();
            settle(cx, reader);
        }
        for handle in [preferences, reader] {
            cx.update_window(handle, |_, w, _| w.remove_window())
                .unwrap();
        }
        cx.run_until_parked();
        drop(view);
    }
}

fn assert_developer_dialog(cx: &mut HeadlessAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, w, _| {
        let viewport = Bounds::new(Default::default(), w.viewport_size());
        for id in [
            "dialog",
            "developer-feedback-content",
            "developer-feedback-input",
            "developer-send",
        ] {
            let control = w.find(id);
            assert!(control.visible(), "developer dialog control: {id}");
            assert!(
                contains_bounds(viewport, control.bounds()),
                "developer dialog bounds: {id}, {:?}, {viewport:?}",
                control.bounds()
            );
        }
    })
    .unwrap();
}

fn open_reader(
    cx: &mut HeadlessAppContext,
    settings_path: PathBuf,
    launches: mpsc::Receiver<Vec<PathBuf>>,
) -> (AnyWindowHandle, Entity<ReaderView>) {
    let mut settings = AppSettings::default();
    settings.preferences.language = Language::TraditionalChinese;
    settings.preferences.panel_layout.inspector_visible = true;
    open_reader_fixture(cx, settings_path, settings, None, launches)
}

fn open_reader_fixture(
    cx: &mut HeadlessAppContext,
    settings_path: PathBuf,
    settings: AppSettings,
    warning: Option<String>,
    launches: mpsc::Receiver<Vec<PathBuf>>,
) -> (AnyWindowHandle, Entity<ReaderView>) {
    cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(1280.), px(800.)),
                ))),
                show: false,
                focus: true,
                ..Default::default()
            },
            cx,
            |window, cx| {
                cx.new(|cx| {
                    ReaderView::new(settings, settings_path, warning, None, launches, window, cx)
                })
            },
        )
        .unwrap()
    })
}

fn main() {
    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(ui::ReaderAssets),
        || {
            #[cfg(target_os = "macos")]
            {
                gpui_kit::platform::current_headless_renderer()
            }
            #[cfg(not(target_os = "macos"))]
            {
                Ok(None)
            }
        },
    );
    cx.update(ui::init);
    let temporary = tempfile::tempdir().unwrap();
    let folder = temporary.path().join("book");
    std::fs::create_dir(&folder).unwrap();
    let colors = [
        [220, 90, 70, 255],
        [70, 170, 120, 255],
        [70, 110, 220, 255],
        [210, 170, 60, 255],
        [170, 90, 190, 255],
        [90, 190, 210, 255],
    ];
    for (index, color) in colors.into_iter().enumerate() {
        let mut image = image::RgbaImage::from_pixel(320, 480, image::Rgba(color));
        for y in 0..480 {
            for x in 0..320 {
                if x < 12 || y < 12 || x >= 308 || y >= 468 || (x / 40 + y / 40) % 7 == 0 {
                    image.put_pixel(x, y, image::Rgba([245, 240, 230, 255]));
                }
            }
        }
        image
            .save(folder.join(format!("{}.png", index + 1)))
            .unwrap();
    }
    browser_sort_scroll::capture(&mut cx, temporary.path());
    eprintln!("Native browser sort scroll geometry checks passed for all three policies.");
    capture_developer_states(&mut cx, temporary.path(), &folder);
    capture_browser_states(&mut cx, temporary.path(), &folder);
    browser_visual::capture(&mut cx, temporary.path());
    capture_files_states(&mut cx, temporary.path(), &folder);
    reader_workflow(&mut cx, &temporary, folder);
}

fn reader_workflow(
    mut cx: &mut HeadlessAppContext,
    temporary: &tempfile::TempDir,
    folder: PathBuf,
) {
    let settings_path = temporary.path().join("settings.json");
    let (sender, launches) = mpsc::channel();
    let (window, view) = open_reader(&mut cx, settings_path.clone(), launches);
    settle(&mut cx, window);
    cx.update_window(window, |_, window, cx| {
        assert_eq!(window.find("next").disabled(), Some(true));
        assert_eq!(window.find("zoom-trigger").disabled(), Some(true));
        assert!(window.try_find("zoom-panel").is_none());
        assert!(window.try_find("zoom-input").is_none());
        window.click("zoom-trigger", cx);
        assert!(window.try_find("zoom-panel").is_none());
        window.click("next", cx);
        assert_eq!(window.find("page-input").value(), Some("—"));
    })
    .unwrap();
    snapshot(&mut cx, window, "01-empty");

    // Exercise the same launch queue used by macOS document-open events.
    sender.send(vec![folder.clone()]).unwrap();
    settle(&mut cx, window);
    assert_eq!(page(&mut cx, window), "1");
    let single = snapshot(&mut cx, window, "02-single");
    if let Some(image) = &single {
        let red = image
            .pixels()
            .filter(|p| p[0].abs_diff(220) <= 2 && p[1].abs_diff(90) <= 2 && p[2].abs_diff(70) <= 2)
            .count();
        assert!(
            red > 20_000,
            "The decoded source page must reach the Metal scene, not a placeholder: {red}"
        );
    }
    capture_zoom_states(&mut cx, window);
    capture_preferences_states(&mut cx, window, &view);
    capture_preferences_errors(&mut cx, temporary.path(), &folder);
    capture_language_states(&mut cx, window, &view);
    capture_desktop_states(&mut cx, window, &view, &sender, &folder);

    // Cover archive indexing, natural order, extraction, decoding, and Metal in
    // one workflow, with central-directory order different from reading order.
    let archive_path = temporary.path().join("reader.cbz");
    let mut archive = zip::ZipWriter::new(std::fs::File::create(&archive_path).unwrap());
    for (name, source) in [("10.png", "1.png"), ("2.png", "2.png")] {
        archive
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        archive
            .write_all(&std::fs::read(folder.join(source)).unwrap())
            .unwrap();
    }
    archive.finish().unwrap();
    sender.send(vec![archive_path]).unwrap();
    settle(&mut cx, window);
    if let Some(image) = snapshot(&mut cx, window, "10-cbz-natural-order") {
        assert!(
            image
                .pixels()
                .filter(|p| p[0].abs_diff(70) <= 2
                    && p[1].abs_diff(170) <= 2
                    && p[2].abs_diff(120) <= 2)
                .count()
                > 20_000
        );
    }
    sender.send(vec![folder.clone()]).unwrap();
    settle(&mut cx, window);
    cx.update_window(window, |_, window, cx| {
        window.click("next", cx);
        assert_eq!(window.find("page-input").value(), Some("2"));
        window.press("b", cx);
        window.press("space", cx);
        assert_eq!(window.find("page-input").value(), Some("3"));
        window.press("shift-b", cx);
        assert_eq!(window.find("page-input").value(), Some("2"));
        window.press("home", cx);
        window.click("mode-spread", cx);
        window.press("space", cx);
        assert_eq!(window.find("page-input").value(), Some("3"));
        window.press("home", cx);
    })
    .unwrap();
    settle(&mut cx, window);
    let spread = snapshot(&mut cx, window, "03-spread");
    if let (Some(single), Some(spread)) = (&single, &spread) {
        assert_ne!(single, spread);
    }

    // Input focus must not trigger single-letter reading commands.
    cx.update_window(window, |_, window, cx| window.click("page-input", cx))
        .unwrap();
    settle(&mut cx, window);
    cx.update_window(window, |_, window, cx| {
        window.input("5", cx);
        assert_eq!(window.find("page-input").value(), Some("5"));
        assert!(
            !window
                .try_find("spread-end")
                .is_some_and(|end| end.visible())
        );
        window.press("escape", cx);
    })
    .unwrap();
    settle(&mut cx, window);
    cx.update_window(window, |_, window, cx| {
        assert_eq!(window.find("page-input").value(), Some("1"));
        assert!(window.find("spread-end").visible());
        window.click("page-input", cx);
    })
    .unwrap();
    settle(&mut cx, window);
    cx.update_window(window, |_, window, cx| {
        window.input("5", cx);
        window.press("enter", cx);
    })
    .unwrap();
    settle(&mut cx, window);
    cx.update_window(window, |_, window, cx| {
        assert_eq!(window.find("page-input").value(), Some("5"));
        window.click("zoom-trigger", cx);
        assert_zoom_panel_in_viewport(window);
        window.click("zoom-input", cx);
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        window.input("200", cx);
        window.press("enter", cx);
    })
    .unwrap();
    settle(&mut cx, window);
    cx.update_window(window, |_, window, cx| {
        assert_zoom_closed(window, "縮放設定，自訂縮放，200%");
        let before = window.find("page-input").value().unwrap().to_string();
        window.scroll("viewer", ScrollDelta::Lines(point(0., -8.)), cx);
        assert_eq!(
            window.find("page-input").value(),
            Some(before.as_str()),
            "ordinary wheel input must not turn a page"
        );
        let bounds = window.find("viewer").bounds();
        window.dispatch_event(
            PlatformInput::Scroll(ScrollEvent {
                position: bounds.center(),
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
        assert_zoom_closed(window, "縮放設定，自訂縮放，220%");
        window.dispatch_event(
            PlatformInput::ModifiersChanged(gpui_kit::ModifiersChangedEvent::default()),
            cx,
        );
        window.press("f", cx);
        window.press("home", cx);
        window.click("mode-continuous", cx);
    })
    .unwrap();
    settle(&mut cx, window);
    snapshot(&mut cx, window, "04-continuous");
    cx.update_window(window, |_, window, cx| {
        window.scroll("viewer", ScrollDelta::Pixels(point(px(0.), px(-700.))), cx);
    })
    .unwrap();
    settle(&mut cx, window);
    assert_ne!(
        page(&mut cx, window),
        "1",
        "continuous scrolling must update the active page"
    );
    cx.update_window(window, |_, window, cx| {
        window.press("end", cx);
        assert_eq!(window.find("page-input").value(), Some("6"));
        window.press("home", cx);
        window.press("]", cx);
    })
    .unwrap();
    let preferences = open_preferences(&mut cx, window, &view);
    reach_preference(&mut cx, window, preferences, "remember-position");
    for selected in [false, true] {
        cx.update_window(preferences, |_, window, cx| {
            assert!(window.find("remember-position").visible());
            window.click("remember-position", cx);
        })
        .unwrap();
        settle_windows(&mut cx, &[window, preferences]);
        cx.update_window(preferences, |_, window, _| {
            assert_eq!(window.find("remember-position").checked(), Some(selected));
        })
        .unwrap();
    }
    for _ in 0..2 {
        cx.update_window(window, |_, window, cx| {
            let language = Language::TraditionalChinese;
            reader_menu::open_menu_section(window, language.text(Text::File), cx);
            reader_menu::click_submenu_item(window, language.text(Text::IncludeSubfolders), cx);
        })
        .unwrap();
        settle(&mut cx, window);
    }
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find("recursive-folder").is_none());
    })
    .unwrap();
    reach_preference(&mut cx, window, preferences, "紙色");
    cx.update_window(preferences, |_, window, cx| window.click("紙色", cx))
        .unwrap();
    settle_windows(&mut cx, &[window, preferences]);
    cx.update_window(window, |_, window, cx| {
        window.click("inspector-playback", cx);
        window.click("interval-input", cx);
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        window.input("2", cx);
        window.press("enter", cx);
    })
    .unwrap();
    settle(&mut cx, window);
    snapshot(&mut cx, window, "05-settings-rotation");
    let saved = AppSettings::load_from(&settings_path).unwrap();
    assert_eq!(saved.preferences.interval, 2);
    assert_eq!(
        saved.preferences.background,
        mangameeya_rust::settings::Background::Paper
    );
    assert!(saved.preferences.remember_position);
    assert_eq!(saved.bookmarks.values().copied().collect::<Vec<_>>(), [1]);
    assert_eq!(saved.recent.len(), 2);

    // A new document-open event can select a concrete image over saved position.
    sender.send(vec![folder.join("4.png")]).unwrap();
    settle(&mut cx, window);
    assert_eq!(page(&mut cx, window), "4");
    sender
        .send(vec![temporary.path().join("missing.cbz")])
        .unwrap();
    settle(&mut cx, window);
    assert_eq!(
        page(&mut cx, window),
        "4",
        "a failed open must keep the previous usable book"
    );
    // Native file drops must work over chrome, not only over the reading area.
    cx.update_window(window, |_, window, cx| {
        let position = point(px(30.), px(20.));
        window.dispatch_event(
            PlatformInput::FileDrop(gpui_kit::FileDropEvent::Entered {
                position,
                paths: gpui_kit::ExternalPaths(vec![folder.join("2.png")].into()),
            }),
            cx,
        );
        window.render_frame(cx);
        window.dispatch_event(
            PlatformInput::FileDrop(gpui_kit::FileDropEvent::Submit { position }),
            cx,
        );
    })
    .unwrap();
    settle(&mut cx, window);
    assert_eq!(
        page(&mut cx, window),
        "2",
        "drops over the toolbar must open documents"
    );

    let long_folder = temporary.path().join("long");
    std::fs::create_dir(&long_folder).unwrap();
    image::RgbaImage::from_pixel(80, 20_000, image::Rgba([160, 70, 180, 255]))
        .save(long_folder.join("long.png"))
        .unwrap();
    sender.send(vec![long_folder]).unwrap();
    settle(&mut cx, window);
    cx.update_window(window, |_, window, cx| window.press("w", cx))
        .unwrap();
    settle(&mut cx, window);
    if let Some(image) = snapshot(&mut cx, window, "06-long-tiled-page") {
        assert!(
            image
                .pixels()
                .filter(|p| p[0].abs_diff(160) <= 2
                    && p[1].abs_diff(70) <= 2
                    && p[2].abs_diff(180) <= 2)
                .count()
                > 10_000
        );
    }
    cx.update_window(window, |_, window, cx| {
        window.scroll(
            "viewer",
            ScrollDelta::Pixels(point(px(0.), px(-100_000.))),
            cx,
        );
    })
    .unwrap();
    settle(&mut cx, window);
    if let Some(image) = snapshot(&mut cx, window, "07-long-page-bottom") {
        assert!(
            image
                .pixels()
                .filter(|p| p[0].abs_diff(160) <= 2
                    && p[1].abs_diff(70) <= 2
                    && p[2].abs_diff(180) <= 2)
                .count()
                > 10_000
        );
    }

    let animated_folder = temporary.path().join("animated");
    std::fs::create_dir(&animated_folder).unwrap();
    let mut encoder = image::codecs::gif::GifEncoder::new(
        std::fs::File::create(animated_folder.join("animation.gif")).unwrap(),
    );
    encoder
        .encode_frames(
            [[220, 40, 50, 255], [40, 80, 220, 255]]
                .into_iter()
                .map(|color| {
                    image::Frame::from_parts(
                        image::RgbaImage::from_pixel(160, 240, image::Rgba(color)),
                        0,
                        0,
                        image::Delay::from_numer_denom_ms(500, 1),
                    )
                }),
        )
        .unwrap();
    drop(encoder);
    sender.send(vec![animated_folder]).unwrap();
    settle(&mut cx, window);
    cx.update_window(window, |_, window, cx| window.press("f", cx))
        .unwrap();
    settle(&mut cx, window);
    let sample_point = cx
        .update_window(window, |_, window, _| {
            let bounds = window.find("viewer").bounds();
            (f32::from(bounds.center().x), f32::from(bounds.top()) + 60.)
        })
        .unwrap();
    cx.update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, _| {
        assert!(
            window.is_window_active(),
            "animation requires an active reader"
        );
    })
    .unwrap();
    let before_animation = snapshot(&mut cx, window, "08-animation-first");
    if let Some(before) = before_animation {
        let sample = |image: &image::RgbaImage| {
            let scale = image.width() as f32 / 1280.;
            image
                .get_pixel(
                    (sample_point.0 * scale) as u32,
                    (sample_point.1 * scale) as u32,
                )
                .0
        };
        let colors = [[220u8, 40, 50, 255], [40u8, 80, 220, 255]];
        let source_frame = |pixel: [u8; 4]| {
            colors
                .iter()
                .position(|color| color.iter().zip(pixel).all(|(a, b)| a.abs_diff(b) <= 2))
        };
        let first = sample(&before);
        let first_frame = source_frame(first).expect("animated source color must reach the scene");
        // A fixed sleep can sample the same phase when rendering or animation
        // callbacks are delayed. Render and observe a different decoded source
        // frame within a fixed bound instead of assuming one exact phase.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut advanced = false;
        while std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(73));
            cx.update_window(window, |_, window, cx| window.render_frame(cx))
                .unwrap();
            let after = snapshot(&mut cx, window, "09-animation-next").unwrap();
            let next = sample(&after);
            let next_frame =
                source_frame(next).expect("animation must keep painting decoded source colors");
            if next_frame != first_frame {
                advanced = true;
                break;
            }
        }
        assert!(
            advanced,
            "animated page source pixels must advance in the real Metal renderer"
        );
    }

    cx.update_window(window, |_, window, cx| {
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-w"
            } else {
                "ctrl-w"
            },
            cx,
        );
        assert_eq!(window.find("next").disabled(), Some(true));
        assert_eq!(window.find("zoom-trigger").disabled(), Some(true));
        assert!(window.try_find("zoom-panel").is_none());
        assert!(window.try_find("zoom-input").is_none());
    })
    .unwrap();
    settle(&mut cx, window);
    drop(view);
    println!(
        "Native reader UI checks passed: launch, decoded pixels, navigation, spread, bookmarks, input focus, zoom, wheel, continuous pages, rotation, preferences, language switching, translated labels and menus, persistence, errors, and close."
    );
}
