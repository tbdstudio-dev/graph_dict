use gpui::{
    Context, EventEmitter, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb,
};

/// 選單項目被選中時發出的事件（與 TextInput 的 SubmitEvent 同款設計）
#[derive(Debug, Clone)]
pub struct SelectEvent(pub String);

pub struct Select {
    pub options: Vec<String>,
    pub selected: Option<String>,
    pub placeholder: SharedString,
    pub is_open: bool,
}

impl EventEmitter<SelectEvent> for Select {}

impl Select {
    pub fn new(placeholder: impl Into<SharedString>) -> Self {
        Self {
            options: Vec::new(),
            selected: None,
            placeholder: placeholder.into(),
            is_open: false,
        }
    }

    pub fn set_options(
        &mut self,
        options: Vec<String>,
        selected: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.options = options;
        self.selected = selected;
        self.is_open = false;
        cx.notify();
    }

    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub fn has_options(&self) -> bool {
        !self.options.is_empty()
    }
}

impl Render for Select {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_options = !self.options.is_empty();
        let display = self
            .selected
            .clone()
            .unwrap_or_else(|| self.placeholder.to_string());

        div()
            .relative()
            .child(
                div()
                    .id("entity-select-trigger")
                    .px(px(8.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(rgb(0x2e1065))
                    .border_1()
                    .border_color(if self.is_open {
                        rgb(0x8b5cf6)
                    } else {
                        rgb(0x5b21b6)
                    })
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xe9d5ff))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .when(has_options, |el| {
                        el.cursor_pointer()
                            .hover(|s| s.bg(rgb(0x4c1d95)).text_color(rgb(0xffffff)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _e, _w, cx| {
                                    cx.stop_propagation();
                                    this.is_open = !this.is_open;
                                    cx.notify();
                                }),
                            )
                    })
                    .child(display)
                    .when(has_options, |el| {
                        el.child(if self.is_open { "▴" } else { "▾" })
                    }),
            )
            .when(self.is_open && has_options, |el| {
                el.child(
                    div()
                        .id("entity-select-dropdown")
                        .absolute()
                        .top(px(24.0))
                        .left_0()
                        .min_w(px(68.0))
                        .p(px(4.0))
                        .rounded(px(6.0))
                        .bg(rgb(0x1f1f23))
                        .border_1()
                        .border_color(rgb(0x6d28d9))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .children(self.options.iter().enumerate().map(|(i, opt)| {
                            let val = opt.clone();
                            let is_curr = self.selected.as_deref() == Some(opt.as_str());

                            div()
                                .id(SharedString::from(format!("entity-select-opt-{}", i)))
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(4.0))
                                .bg(if is_curr {
                                    rgb(0x4c1d95)
                                } else {
                                    rgb(0x1f1f23)
                                })
                                .text_xs()
                                .font_weight(if is_curr {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if is_curr {
                                    rgb(0xffffff)
                                } else {
                                    rgb(0xd4d4d8)
                                })
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(0x3b0764)).text_color(rgb(0xffffff)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _e, _w, cx| {
                                        cx.stop_propagation();
                                        this.selected = Some(val.clone());
                                        this.is_open = false;
                                        cx.emit(SelectEvent(val.clone()));
                                        cx.notify();
                                    }),
                                )
                                .child(opt.clone())
                        })),
                )
            })
    }
}
