//! Single-row reader toolbar and grouped application menu.

use super::*;

impl ReaderView {
    fn menu_button(&self, id: &'static str, label: &'static str, icon: IconName) -> Button {
        Button::new(id)
            .small()
            .ghost()
            .size(px(CONTROL_HEIGHT))
            .icon(icon)
            .accessibility_label(label)
            .tooltip(label)
            .when_some(self.developer.reader_picker.as_ref(), |button, picker| {
                button
                    .relative()
                    .when(picker.active(), |button| button.block_mouse_except_scroll())
            })
            .children(self.developer.marker(
                id,
                label,
                "crates/app/src/ui/chrome.rs::ReaderView::menu_button",
            ))
    }

    fn main_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let language = self.language();
        let owner = cx.entity().downgrade();
        let focus = self.focus.clone();
        self.menu_button("main-menu", language.text(Text::MainMenu), IconName::Menu)
            .dropdown_menu(move |mut menu, window, cx| {
                for (group, section) in [
                    Text::File,
                    Text::View,
                    Text::Zoom,
                    Text::Navigate,
                    Text::Bookmarks,
                    Text::Tools,
                    Text::Help,
                ]
                .into_iter()
                .enumerate()
                {
                    let owner = owner.clone();
                    menu = menu.submenu(language.text(section), window, cx, move |menu, _, cx| {
                        if let Some(view) = owner.upgrade() {
                            view.read(cx).menu_items(group, menu)
                        } else {
                            menu
                        }
                    });
                }
                // The submenu is gone by the time GPUI dispatches its action.
                menu.action_context(focus.clone())
            })
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.main_menu_open = *open;
                cx.notify();
            }))
    }

    fn bookmark_menu(
        &self,
        button: Button,
        bookmark: Option<usize>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let language = self.language();
        let focus = self.focus.clone();
        let current = self.reader.current + 1;
        let jump = match bookmark {
            Some(index) => language.format(Text::JumpToPage, &[("page", (index + 1).to_string())]),
            None => language.text(Text::GoToBookmark).to_owned(),
        };
        let update = language.format(Text::UpdateBookmarkPage, &[("page", current.to_string())]);
        button
            .when_some(bookmark, |button, index| {
                let label =
                    language.format(Text::BookmarkMenu, &[("page", (index + 1).to_string())]);
                button.accessibility_label(label.clone()).tooltip(label)
            })
            .dropdown_menu(move |menu, _, _| {
                menu.action_context(focus.clone())
                    .min_w(px(206.))
                    .menu(jump.clone(), Box::new(Command::Resume))
                    .menu(update.clone(), Box::new(Command::Bookmark))
                    .separator()
                    .menu(
                        language.text(Text::DeleteBookmark),
                        Box::new(Command::ClearBookmark),
                    )
            })
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.bookmark_menu_open = *open;
                cx.notify();
            }))
    }

    pub(super) fn render_chrome(
        &self,
        width: Pixels,
        bookmark: Option<usize>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let language = self.language();
        let prefs = &self.reader.settings.preferences;
        let browsing = self.content_mode == ContentMode::Browsing;
        let opened = self.reader.book.is_some() && !browsing;
        // Drop decorative icons before shortening the visible labels. Tooltips and
        // screen reader names stay the same at every width.
        let show_icons = width >= px(1240.);
        let narrow = width < px(960.);
        let tight = width < px(1120.) && language == Language::English;
        let dense = narrow || tight;
        let primary = cx.theme().primary;
        let foreground = cx.theme().primary_foreground;
        let toggle = |button: Button, active| {
            button
                .selected(active)
                .toggled(active)
                .when(active, |button| button.bg(primary).text_color(foreground))
        };
        // A missing image still has a saved bookmark. Do not overwrite it on the first click.
        let saved = opened
            && self
                .reader
                .book
                .as_ref()
                .is_some_and(|book| self.reader.settings.bookmarks.contains_key(&book.path));
        let label = language.text(Text::Bookmark);
        let button = if saved {
            self.menu_button("bookmark", label, IconName::Bookmark)
        } else {
            self.icon_button(
                "bookmark",
                language.text(Text::SetBookmark),
                IconName::Bookmark,
                Command::Bookmark,
                cx,
            )
            .disabled(!opened)
        };
        let button = toggle(button, bookmark == Some(self.reader.current));
        let bookmark_button = if saved {
            self.bookmark_menu(button, bookmark, cx).into_any_element()
        } else {
            button.into_any_element()
        };
        let border = cx.theme().border;
        let separator = || div().w(px(1.)).h_6().flex_none().bg(border);
        let cluster = || {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_1()
                .when(dense, |group| group.gap_0())
        };
        let mut modes = cluster()
            .id("reading-modes")
            .test_support()
            .role(gpui_kit::Role::TabList)
            .aria_label(language.text(Text::ReadingMode))
            .p_1()
            .rounded_md()
            .bg(cx.theme().muted);
        for (id, mode, text, short, icon, command) in [
            (
                "mode-single",
                ReadingMode::Single,
                Text::SinglePage,
                Text::CompactSingle,
                IconName::FileText,
                Command::Single,
            ),
            (
                "mode-spread",
                ReadingMode::Spread,
                Text::TwoPages,
                Text::CompactSpread,
                IconName::Columns2,
                Command::SetSpread,
            ),
            (
                "mode-continuous",
                ReadingMode::Continuous,
                Text::Continuous,
                Text::CompactContinuous,
                IconName::Rows3,
                Command::SetContinuous,
            ),
        ] {
            let label = language.text(text);
            let title = if narrow { language.text(short) } else { label };
            let button = self
                .command_button(id, label, command, cx)
                .role(gpui_kit::Role::Tab)
                .tooltip(label)
                .disabled(!opened)
                .h(px(CONTROL_HEIGHT))
                .min_w(px(CONTROL_HEIGHT))
                .when(show_icons, |button| button.icon(icon))
                .when(dense, |button| button.px_1())
                .when(tight, |button| button.xsmall())
                .child(title.test_text(title));
            modes = modes.child(toggle(button, prefs.mode == mode));
        }
        let direction = direction_label(language, prefs.rtl);
        let direction_label = language.text(Text::ReadingDirection);
        let direction_title = if narrow {
            language.text(if prefs.rtl {
                Text::CompactRtl
            } else {
                Text::CompactLtr
            })
        } else {
            direction
        };
        div()
            .id("reader-toolbar")
            .test_support()
            .role(gpui_kit::Role::Group)
            .flex()
            .items_center()
            .h(px(TOOLBAR_HEIGHT))
            .flex_none()
            .gap_3()
            .px_4()
            .when(!show_icons, |bar| bar.gap_2().px_2())
            .when(dense, |bar| bar.gap_1().px_1())
            .when(tight && self.developer.enabled, |bar| bar.gap(px(2.)))
            .border_b_1()
            .border_color(border)
            .child(
                cluster()
                    .child(self.main_menu(cx))
                    .child(self.icon_button(
                        "open",
                        language.text(Text::Open),
                        IconName::FolderOpen,
                        Command::OpenFile,
                        cx,
                    ))
                    .child(toggle(
                        self.icon_button(
                            "sidebar-toggle",
                            language.text(Text::Sidebar),
                            IconName::PanelLeft,
                            Command::Sidebar,
                            cx,
                        ),
                        prefs.sidebar,
                    ))
                    .child(
                        self.icon_button(
                            "browser-toggle",
                            language.text(if browsing {
                                Text::ContinueReading
                            } else {
                                Text::BrowseFiles
                            }),
                            if browsing {
                                IconName::FileText
                            } else {
                                IconName::Library
                            },
                            if browsing {
                                Command::ContinueReading
                            } else {
                                Command::Browse
                            },
                            cx,
                        )
                        .disabled(browsing && self.reader.book.is_none()),
                    ),
            )
            .child(separator())
            .child(modes)
            .child(separator())
            .child(self.render_zoom_control(cx))
            .child(
                self.command_button("direction", direction_label, Command::Direction, cx)
                    .h(px(CONTROL_HEIGHT))
                    .min_w(px(CONTROL_HEIGHT))
                    .when(show_icons, |button| button.icon(IconName::ArrowLeftRight))
                    .when(dense, |button| button.px_1())
                    .when(tight, |button| button.xsmall())
                    .child(direction_title.test_text(direction_title))
                    .tooltip(format!("{direction_label}: {direction}")),
            )
            .child(div().flex_1().min_w_0())
            .child(
                cluster()
                    .child(bookmark_button)
                    .child(toggle(
                        self.icon_button(
                            "inspector-toggle",
                            language.text(Text::ReadingTools),
                            IconName::SlidersHorizontal,
                            Command::Inspector,
                            cx,
                        ),
                        prefs.panel_layout.inspector_visible,
                    ))
                    .child(self.icon_button(
                        "fullscreen",
                        language.text(Text::Fullscreen),
                        IconName::Maximize,
                        Command::Fullscreen,
                        cx,
                    ))
                    .child(self.icon_button(
                        "preferences",
                        language.text(Text::Preferences),
                        IconName::Ellipsis,
                        Command::Settings,
                        cx,
                    ))
                    .when(self.developer.enabled, |group| {
                        group.child(self.icon_button(
                            "developer-picker",
                            language.text(
                                if self.developer.state_text() == Text::DeveloperConnected {
                                    Text::DeveloperSelect
                                } else {
                                    Text::DeveloperCopy
                                },
                            ),
                            IconName::LocateFixed,
                            Command::DeveloperSelect,
                            cx,
                        ))
                    }),
            )
            .into_any_element()
    }
}
