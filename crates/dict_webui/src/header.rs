use crate::text_input::TextInput;
use gpui::{Entity, FontWeight, SharedString, div, prelude::*, px, rgb};

pub fn render_header(text_input: Entity<TextInput>, history: &[SharedString]) -> impl IntoElement {
    div()
        .h(px(64.0))
        .w_full()
        .px_5()
        .flex()
        .items_center()
        .justify_between()
        .bg(rgb(0x1e1e22))
        .border_b_1()
        .border_color(rgb(0x36363e))
        .child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0x4a90e2))
                        .child("LexicalGraph"),
                )
                .child(div().w(px(380.0)).child(text_input)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .text_color(rgb(0x9a9aa6))
                .child("最近查詢：")
                .children(history.iter().map(|word| {
                    div()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .bg(rgb(0x28282e))
                        .child(word.clone())
                })),
        )
}
