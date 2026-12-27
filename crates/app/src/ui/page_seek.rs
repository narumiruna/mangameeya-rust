//! Preview page positions without navigating or saving a reading position.

use super::*;

const TRACK_WIDTH: f32 = 137.;
const CARD_WIDTH: f32 = 154.;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum PageSeek {
    #[default]
    Idle,
    Hover(usize),
    Drag(usize),
    Keyboard(usize),
    // The native slider can still send changes and a release after Escape.
    Cancelled,
}

impl PageSeek {
    pub(super) fn index(self) -> Option<usize> {
        match self {
            Self::Hover(index) | Self::Drag(index) | Self::Keyboard(index) => Some(index),
            Self::Idle | Self::Cancelled => None,
        }
    }
}

impl ReaderView {
    // Slider::reverse mirrors only the fill. The thumb and pointer still use
    // left-to-right coordinates, so the same conversion applies both ways.
    fn orient_page_percent(&self, percent: f32) -> f32 {
        if self.reader.settings.preferences.rtl {
            100. - percent
        } else {
            percent
        }
    }

    fn page_position(&self, index: usize) -> f32 {
        let last = self.page_count().saturating_sub(1).max(1);
        self.orient_page_percent(index as f32 / last as f32 * 100.)
    }

    fn page_at_position(&self, percent: f32) -> usize {
        let last = self.page_count().saturating_sub(1);
        (self.orient_page_percent(percent.clamp(0., 100.)) / 100. * last as f32).round() as usize
    }

    fn position_thumb(&self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let position = self.page_position(index);
        self.page_slider
            .update(cx, |slider, cx| slider.set_value(position, window, cx));
    }

    pub(super) fn sync_page_slider(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.page_seek, PageSeek::Drag(_) | PageSeek::Cancelled) {
            self.page_seek = PageSeek::Cancelled;
        } else {
            self.page_seek = PageSeek::Idle;
        }
        self.position_thumb(self.reader.current, window, cx);
    }

    pub(super) fn cancel_seek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page_seek.index().is_some() {
            self.sync_page_slider(window, cx);
            cx.notify();
        }
    }

    pub(super) fn page_slider_event(
        &mut self,
        event: &SliderEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.content_mode != ContentMode::Reading
            || self.page_count() < 2
            || self.developer.busy()
        {
            return;
        }
        match event {
            SliderEvent::Change(value) if self.page_seek != PageSeek::Cancelled => {
                self.reader.slideshow = false;
                let index = self.page_at_position(value.start());
                if self.page_seek != PageSeek::Drag(index) {
                    self.page_seek = PageSeek::Drag(index);
                    cx.notify();
                }
            }
            SliderEvent::Release(_) => {
                let seek = std::mem::take(&mut self.page_seek);
                if let PageSeek::Drag(index) = seek
                    && index != self.reader.current
                {
                    self.navigate(index, window, cx);
                } else {
                    self.sync_page_slider(window, cx);
                    cx.notify();
                }
            }
            SliderEvent::Change(_) => self.position_thumb(self.reader.current, window, cx),
        }
    }

    fn seek_key_down(
        &mut self,
        event: &gpui_kit::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = match self.page_seek {
            PageSeek::Keyboard(index) => index,
            PageSeek::Drag(_) => return,
            _ => self.reader.current,
        };
        let last = self.page_count().saturating_sub(1);
        let key = event.keystroke.key.as_str();
        let target = match key {
            "left" | "right" => {
                let side = if key == "left" {
                    PageDirection::Left
                } else {
                    PageDirection::Right
                };
                if self.reader.is_forward(side) {
                    (current + 1).min(last)
                } else {
                    current.saturating_sub(1)
                }
            }
            "up" => (current + 1).min(last),
            "down" => current.saturating_sub(1),
            "pageup" => (current + 3).min(last),
            "pagedown" => current.saturating_sub(3),
            "home" => 0,
            "end" => last,
            "enter" | "escape" => {
                if key == "enter" && current != self.reader.current {
                    self.navigate(current, window, cx);
                } else {
                    self.cancel_seek(window, cx);
                }
                self.focus.focus(window, cx);
                cx.stop_propagation();
                return;
            }
            _ => return,
        };
        self.reader.slideshow = false;
        self.page_seek = PageSeek::Keyboard(target);
        self.position_thumb(target, window, cx);
        cx.notify();
        cx.stop_propagation();
    }

    fn seek_pointer(&mut self, x: Pixels, pressed: bool, cx: &mut Context<Self>) {
        let bounds = self.page_slider.read(cx).bounds();
        if bounds.size.width <= px(0.) || self.developer.busy() {
            return;
        }
        let percent = (x - bounds.left()) / bounds.size.width * 100.;
        let index = self.page_at_position(percent);
        let preview = if pressed {
            PageSeek::Drag(index)
        } else {
            PageSeek::Hover(index)
        };
        if preview != self.page_seek {
            self.page_seek = preview;
            cx.notify();
        }
    }

    fn seek_mouse_up(
        &mut self,
        event: &gpui_kit::MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button == MouseButton::Left && matches!(self.page_seek, PageSeek::Drag(_)) {
            // A fast flick may end before the thumb emits its first drag move.
            // Sample the final position before the slider emits Release.
            self.page_slider.update(cx, |slider, cx| {
                slider.update_value_by_position(
                    gpui_kit::Axis::Horizontal,
                    event.position,
                    false,
                    window,
                    cx,
                );
            });
        }
    }

    pub(super) fn render_page_seek(
        &self,
        opened: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let enabled = opened && self.page_count() > 1;
        div()
            .id("page-seek")
            .test_support()
            .relative()
            .w(px(TRACK_WIDTH + 8.))
            .px(px(3.))
            .border_1()
            .border_color(cx.theme().transparent)
            .when(enabled, |track| {
                track
                    .track_focus(&self.seek_focus)
                    .key_context("PageSeek")
                    .rounded_md()
                    .focus(|style| style.border_color(cx.theme().ring))
                    .capture_key_down(cx.listener(Self::seek_key_down))
                    .capture_any_mouse_down(cx.listener(
                        |this, event: &gpui_kit::MouseDownEvent, window, cx| {
                            if event.button == MouseButton::Left && !this.developer.busy() {
                                // Keep Escape and subsequent arrow keys on the reader, even on a track click.
                                window.prevent_default();
                                this.focus.focus(window, cx);
                                this.reader.slideshow = false;
                                this.seek_pointer(event.position.x, true, cx);
                            }
                        },
                    ))
                    .capture_any_mouse_up(cx.listener(Self::seek_mouse_up))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::seek_mouse_up))
                    .on_mouse_move(
                        cx.listener(|this, event: &gpui_kit::MouseMoveEvent, _, cx| {
                            if event.pressed_button.is_none()
                                && !matches!(
                                    this.page_seek,
                                    PageSeek::Drag(_) | PageSeek::Keyboard(_)
                                )
                            {
                                this.seek_pointer(event.position.x, false, cx);
                            }
                        }),
                    )
                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                        if !hovered && matches!(this.page_seek, PageSeek::Hover(_)) {
                            this.page_seek = PageSeek::Idle;
                            cx.notify();
                        }
                    }))
            })
            .child(
                Slider::new(&self.page_slider)
                    .when(self.reader.settings.preferences.rtl, |slider| {
                        slider.reverse()
                    })
                    .disabled(!enabled)
                    .accessibility_label(self.language().text(Text::PagePosition)),
            )
            .when_some(
                self.page_seek.index().filter(|_| enabled),
                |track, index| track.child(self.seek_card(index, cx)),
            )
    }

    fn seek_card(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let language = self.language();
        let label = language.format(Text::PageLabel, &[("page", (index + 1).to_string())]);
        let hint = language.text(match self.page_seek {
            PageSeek::Keyboard(_) => Text::SeekEnter,
            PageSeek::Drag(_) => Text::SeekRelease,
            _ => Text::SeekClick,
        });
        let center = 4. + self.page_position(index) / 100. * TRACK_WIDTH;
        div()
            .id("page-preview")
            .test_support()
            .role(gpui_kit::Role::Status)
            .aria_label(format!("{label} · {hint}"))
            .absolute()
            .bottom(px(40.))
            .left(px(center - CARD_WIDTH / 2.))
            .w(px(CARD_WIDTH))
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .p_2()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar)
            .shadow_lg()
            .child(self.thumbnail_picture(index, 136., 204., || {
                language.text(Text::CoverLoading).to_owned()
            }))
            .child(
                div()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(label),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(hint),
            )
    }
}
