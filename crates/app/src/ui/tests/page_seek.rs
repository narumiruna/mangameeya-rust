use super::*;
use gpui_kit::{Point, test::TestEventExt};

fn track(fixture: &Fixture, cx: &mut TestAppContext) -> impl Fn(f32) -> Point<Pixels> + use<> {
    let bounds = cx
        .update_window(fixture.window, |_, window, _| {
            window
                .within("status-navigation")
                .find_by_label(Language::TraditionalChinese.text(Text::PagePosition))
                .bounds()
        })
        .unwrap();
    move |fraction| {
        point(
            bounds.left() + bounds.size.width * fraction,
            bounds.center().y,
        )
    }
}

fn open(fixture: &Fixture, count: usize, cx: &mut TestAppContext) {
    fixture
        .sender
        .send(vec![book(fixture, "preview", count)])
        .unwrap();
    pump(fixture, cx);
}

#[gpui_kit::test]
fn hover_loads_only_the_target_thumbnail_with_the_sidebar_hidden(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    open(&fixture, 33, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("sidebar-toggle", cx);
    })
    .unwrap();
    let at = track(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.pointer_move(at(0.125), None, cx);
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        let view = fixture.view.read(cx);
        assert_eq!(view.reader.current, 0);
        assert_eq!(view.page_slider.read(cx).value().start(), 100.);
        assert!(view.thumbs.contains_key(&28));
        assert!(!view.pages.contains_key(&28));
        let card = window.find("page-preview");
        assert_eq!(card.label(), Some("第 29 頁 · 按一下跳頁"));
        assert!(card.bounds().bottom() < window.find("page-seek").bounds().top());
        let center = window.find("viewer").bounds().center();
        window.pointer_move(center, None, cx);
        assert!(window.try_find("page-preview").is_none());
    })
    .unwrap();
    pump(&fixture, cx);
    fixture.view.read_with(cx, |view, _| {
        assert!(view.visible_thumbnails.borrow().is_empty())
    });
}

#[gpui_kit::test]
fn drag_and_escape_leave_the_saved_page_and_thumb_at_the_origin(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    open(&fixture, 9, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("next", cx);
        window.click("next", cx);
        window.press("b", cx);
        window.press("p", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    let settings = fixture.directory.path().join("settings.json");
    let at = track(&fixture, cx);
    let before = std::fs::read(&settings).unwrap();
    cx.update_window(fixture.window, |_, window, cx| {
        window.pointer_down(at(0.75), MouseButton::Left, cx);
        for x in [0.65, 0.5, 0.25] {
            window.pointer_move(at(x), Some(MouseButton::Left), cx);
        }
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        assert_eq!(
            window.find("page-preview").label(),
            Some("第 7 頁 · 放開跳頁 · Esc 取消")
        );
        assert_eq!(window.find("page-input").value(), Some("3"));
        assert!(!fixture.view.read(cx).reader.slideshow);
        window.press("escape", cx);
        assert!(window.try_find("page-preview").is_none());
        window.pointer_move(at(0.), Some(MouseButton::Left), cx);
    })
    .unwrap();
    cx.update_window(fixture.window, |_, window, cx| {
        assert!(window.try_find("page-preview").is_none());
        window.pointer_up(at(0.), MouseButton::Left, cx);
    })
    .unwrap();
    pump(&fixture, cx);
    assert_eq!(std::fs::read(&settings).unwrap(), before);
    cx.update_window(fixture.window, |_, window, cx| {
        let view = fixture.view.read(cx);
        assert_eq!(view.reader.current, 2);
        assert_eq!(window.find("status-message").label(), Some("書籤：第 3 頁"));
        assert_eq!(view.page_slider.read(cx).value().start(), 75.);
        window.pointer_down(at(0.25), MouseButton::Left, cx);
    })
    .unwrap();
    cx.update_window(fixture.window, |_, window, cx| {
        assert_eq!(fixture.view.read(cx).reader.current, 2);
        window.pointer_up(at(0.25), MouseButton::Left, cx);
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, _| {
        assert_eq!(window.find("status-message").label(), Some("preview"));
    })
    .unwrap();
    fixture.view.read_with(cx, |view, _| {
        assert_eq!(view.reader.current, 6);
        assert_eq!(
            view.reader.settings.positions[&view.reader.book.as_ref().unwrap().path],
            6
        );
    });
}

#[gpui_kit::test]
fn escape_cancels_a_track_press_before_any_drag_motion(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    open(&fixture, 9, cx);
    let at = track(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.pointer_move(at(0.25), None, cx);
        window.pointer_down(at(0.25), MouseButton::Left, cx);
    })
    .unwrap();
    pump(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        assert!(fixture.view.read(cx).focus.is_focused(window));
        window.press("escape", cx);
        assert!(window.try_find("page-preview").is_none());
        window.pointer_up(at(0.25), MouseButton::Left, cx);
    })
    .unwrap();
    pump(&fixture, cx);
    fixture.view.read_with(cx, |view, cx| {
        assert_eq!(view.reader.current, 0);
        assert_eq!(view.page_slider.read(cx).value().start(), 100.);
    });
}

#[gpui_kit::test]
fn fast_drag_from_the_thumb_uses_the_release_position(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    open(&fixture, 9, cx);
    let at = track(&fixture, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.pointer_move(at(1.), None, cx);
        window.pointer_down(at(1.), MouseButton::Left, cx);
    })
    .unwrap();
    cx.update_window(fixture.window, |_, window, cx| {
        window.pointer_move(at(0.5), Some(MouseButton::Left), cx);
        window.pointer_up(at(0.25), MouseButton::Left, cx);
    })
    .unwrap();
    pump(&fixture, cx);
    fixture
        .view
        .read_with(cx, |view, _| assert_eq!(view.reader.current, 6));
}

#[gpui_kit::test]
fn focused_slider_previews_each_page_until_enter_escape_or_blur(cx: &mut TestAppContext) {
    let fixture = fixture(cx);
    open(&fixture, 9, cx);
    cx.update_window(fixture.window, |_, window, cx| {
        window.click("mode-spread", cx);
        for _ in 0..64 {
            if fixture.view.read(cx).seek_focus.is_focused(window) {
                break;
            }
            window.focus_next(cx);
            window.render_frame(cx);
        }
        assert!(fixture.view.read(cx).seek_focus.is_focused(window));
        window.press("left", cx);
        assert_eq!(
            window.find("page-preview").label(),
            Some("第 2 頁 · Enter 跳頁 · Esc 取消")
        );
        window.press("end", cx);
        assert_eq!(window.find("page-input").value(), Some("1"));
        window.press("escape", cx);
        assert!(window.try_find("page-preview").is_none());
        assert_eq!(
            fixture.view.read(cx).page_slider.read(cx).value().start(),
            100.
        );
        window.press("d", cx);
        fixture.view.read(cx).seek_focus.clone().focus(window, cx);
        window.press("right", cx);
        window.press("right", cx);
        window.press("enter", cx);
        assert_eq!(window.find("page-input").value(), Some("3"));
        assert!(window.try_find("page-preview").is_none());
        fixture.view.read(cx).seek_focus.clone().focus(window, cx);
        window.press("end", cx);
        window.click("page-input", cx);
    })
    .unwrap();
    pump(&fixture, cx);
    fixture.view.read_with(cx, |view, cx| {
        assert_eq!(view.reader.current, 2);
        assert_eq!(view.page_seek, PageSeek::Idle);
        assert_eq!(view.page_slider.read(cx).value().start(), 25.);
    });
}
