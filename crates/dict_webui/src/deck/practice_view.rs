use crate::models::{DeckAction, UiAction};
use gpui::{App, Context, MouseButton, Window, div, prelude::*, rgb};
use std::rc::Rc;

pub struct PracticeView {
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
}

impl PracticeView {
    pub fn new(on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>) -> Self {
        Self { on_action }
    }
}

impl Render for PracticeView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let on_act = self.on_action.clone();
        div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .bg(rgb(0x1b1b1f))
            .child(
                div()
                    .text_base()
                    .text_color(rgb(0x90cdf4))
                    .child("⌨️ 拼寫與發音練習卡片即將在此登場..."),
            )
            .child(
                div()
                    .px_3()
                    .py_1p5()
                    .rounded_md()
                    .bg(rgb(0x28282e))
                    .hover(|s| s.bg(rgb(0x3a3a44)))
                    .text_xs()
                    .text_color(rgb(0xd0d0dc))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                        on_act(UiAction::Deck(DeckAction::BackToList), window, cx);
                    })
                    .child("← 返回單字列表"),
            )
    }
}
