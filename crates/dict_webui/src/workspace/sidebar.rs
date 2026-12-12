use gpui::{App, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

pub fn render_sidebar<F>(
    history: &[SharedString],
    current_word: Option<&str>,
    on_select: F,
) -> impl IntoElement
where
    F: Fn(&SharedString, &mut Window, &mut App) + 'static,
{
    let on_select = Rc::new(on_select);

    div()
        .id("history-sidebar")
        .w(px(240.0))
        .h_full()
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .bg(rgb(0x1e1e22))
        .border_r_1()
        .border_color(rgb(0x36363e))
        .overflow_y_scroll()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0x9a9aa6))
                .child("查詢歷史紀錄"),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(history.iter().rev().map(|word| {
                    let is_active = current_word == Some(word.as_ref());
                    let word_clone = word.clone();
                    let on_select = on_select.clone();

                    div()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .text_base()
                        .cursor_pointer()
                        .bg(if is_active {
                            rgb(0x2b4c7e)
                        } else {
                            rgb(0x28282e)
                        })
                        .hover(|style| style.bg(rgb(0x3a3a44)))
                        .text_color(if is_active {
                            rgb(0xffffff)
                        } else {
                            rgb(0xd0d0dc)
                        })
                        .on_mouse_down(MouseButton::Left, move |_event, window, cx| {
                            on_select(&word_clone.clone(), window, cx);
                        })
                        .child(word.clone())
                })),
        )
}
