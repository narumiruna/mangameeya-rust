//! Pointer navigation shared by the reader's window and rendering tests.

use gpui_kit::{App, Window, test::TestWindowExt};

pub fn open_menu_section(window: &mut Window, label: &str, cx: &mut App) {
    window.click("main-menu", cx);
    click_item(window, "popup-menu", label, cx);
    assert!(window.find("submenu").visible(), "{label} must open");
}

pub fn click_submenu_item(window: &mut Window, label: &str, cx: &mut App) {
    click_item(window, "submenu", label, cx);
}

pub fn click_item(window: &mut Window, menu: &'static str, label: &str, cx: &mut App) {
    let item = window.within(menu).find_by_label(label);
    let origin = window.find(menu).bounds().origin;
    window.click_at(menu, item.bounds().center() - origin, cx);
}
