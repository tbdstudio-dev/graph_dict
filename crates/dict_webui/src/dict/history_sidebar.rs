use crate::models::{DictAction, UiAction};
use gpui::{App, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

pub(super) fn render(
    history: &[SharedString],
    active_word: Option<&str>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    div()
        .w(px(240.0))
        .h_full()
        .bg(rgb(0x131317))
        .border_r_1()
        .border_color(rgb(0x28282e))
        .p_3()
        .flex()
        .flex_col()
        .gap_2()
        .overflow_hidden()
        .child(
            div()
                .px_1()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0x9a9aa6))
                .child(format!("🕒 查詢歷史 ({})", history.len())),
        )
        .child(
            div()
                .id("sidebar-history-scroll")
                .flex_1()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1()
                .children(history.iter().rev().map(|item| {
                    let is_current = active_word == Some(item.as_ref());
                    let w_select = item.to_string();
                    let act_select = on_action.clone();

                    div()
                        .px_3()
                        .py_1p5()
                        .rounded_md()
                        .bg(if is_current {
                            rgb(0x252530)
                        } else {
                            rgb(0x18181d)
                        })
                        .hover(|s| s.bg(rgb(0x22222a)))
                        .text_sm()
                        .text_color(if is_current {
                            rgb(0x63b3ed)
                        } else {
                            rgb(0xd0d0dc)
                        })
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                            act_select(
                                UiAction::Dict(DictAction::SearchWord(w_select.clone())),
                                window,
                                cx,
                            );
                        })
                        .child(item.clone())
                })),
        )
}
