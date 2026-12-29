//! Files sidebar breadcrumbs and the editable native path.

use super::*;

fn segment(id: impl Into<gpui_kit::ElementId>, path: &Path) -> Button {
    let full = display_path(path);
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| full.clone());
    Button::new(id)
        .small()
        .ghost()
        .h(px(28.))
        .px_1()
        .label(name)
        .accessibility_label(full.clone())
        .tooltip(full)
}

impl ReaderView {
    fn files_edit_path(
        &mut self,
        _: &gpui_kit::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.files_ui.editing_path = true;
        self.path_input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        cx.notify();
    }

    fn files_ancestors(&self, path: &Path, cx: &Context<Self>) -> impl IntoElement + use<> {
        let owner = cx.entity().downgrade();
        let label = self.language().text(Text::BrowserAncestors);
        let path = path.to_path_buf();
        Button::new("files-ancestors")
            .when_some(self.developer.reader_picker.as_ref(), |button, picker| {
                button
                    .relative()
                    .when(picker.active(), |button| button.block_mouse_except_scroll())
            })
            .children(self.developer.marker(
                "files-ancestors",
                "Ancestor folders",
                "crates/app/src/ui/files/path.rs::files_ancestors",
            ))
            .small()
            .ghost()
            .size(px(28.))
            .icon(IconName::Ellipsis)
            .accessibility_label(label)
            .tooltip(label)
            .dropdown_menu(move |mut menu, _, _| {
                let all: Vec<_> = path.ancestors().skip(1).collect();
                for ancestor in all.into_iter().rev() {
                    let owner = owner.clone();
                    let target = ancestor.to_path_buf();
                    let item = PopupMenuItem::new(display_path(ancestor));
                    menu = menu.item(item.on_click(move |_, window, cx| {
                        _ = owner.update(cx, |view, cx| {
                            view.files_browse(target.clone(), true, window, cx);
                        });
                    }));
                }
                menu.scrollable(true)
            })
    }

    pub(super) fn render_files_path(
        &self,
        width: f32,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let language = self.language();
        let mut row = div()
            .id("files-path-control")
            .test_support()
            .role(gpui_kit::Role::Group)
            .aria_label(language.text(Text::FolderPath))
            .aria_description(language.text(Text::FilesPathTip))
            .h(px(28.))
            .min_w_0()
            .flex_none()
            .when_some(self.developer.reader_picker.as_ref(), |row, picker| {
                row.relative()
                    .block_mouse_except_scroll()
                    .child(picker.mark(super::super::developer_session::metadata(
                        "files-path",
                        "Folder path",
                        "crates/app/src/ui/files/path.rs::render_files_path",
                        crate::developer::TargetKind::Region,
                    )))
            });
        let location = self.files_ui.model.location();
        let Some(path) = location.filter(|_| !self.files_ui.editing_path) else {
            return row
                .child(
                    Input::new(&self.path_input)
                        .id("path-input")
                        .aria_label(language.text(Text::FolderPath))
                        .small()
                        .h(px(28.)),
                )
                .into_any_element();
        };

        let shown = if width >= 288. { 2 } else { 1 };
        let mut ancestors = path.ancestors().skip(1);
        let visible: Vec<_> = ancestors.by_ref().take(shown).collect();
        let chevron = || {
            Icon::new(IconName::ChevronRight)
                .xsmall()
                .text_color(cx.theme().muted_foreground)
                .flex_none()
        };
        row = row.flex().items_center();
        if ancestors.next().is_some() {
            row = row.child(self.files_ancestors(path, cx)).child(chevron());
        }
        for (index, ancestor) in visible.into_iter().enumerate().rev() {
            let target = ancestor.to_path_buf();
            row = row
                .child(
                    segment(("files-ancestor", index), ancestor)
                        .max_w(px(60.))
                        .on_click(cx.listener(move |view, _, window, cx| {
                            view.files_browse(target.clone(), true, window, cx);
                        })),
                )
                .child(chevron());
        }
        let edit = language.text(Text::FilesEditPath);
        row.child(
            div().flex().flex_1().min_w_0().child(
                segment("files-current-folder", path)
                    .min_w_0()
                    .flex_shrink(1.)
                    .selected(true)
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .on_click(cx.listener(Self::files_edit_path)),
            ),
        )
        .child(
            Button::new("files-edit-path")
                .small()
                .ghost()
                .size(px(28.))
                .icon(IconName::Pencil)
                .accessibility_label(edit)
                .tooltip(edit)
                .on_click(cx.listener(Self::files_edit_path)),
        )
        .into_any_element()
    }
}
