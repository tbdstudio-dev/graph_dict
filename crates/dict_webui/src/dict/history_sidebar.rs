use crate::models::{DeckAction, DictAction, UiAction, VocabItem};
use gpui::{App, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::collections::HashMap;
use std::rc::Rc;

pub(super) fn render(
    history: &[SharedString],
    active_word: Option<&str>,
    vocab_book: &HashMap<String, VocabItem>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let act_clear = on_action.clone();
    let has_history = !history.is_empty();
    let act_reset = on_action.clone();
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
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0x9a9aa6))
                        .child(format!("🕒 查詢歷史 ({})", history.len())),
                )
                .when(has_history, |d| {
                    d.child(
                        div()
                            .px_1p5()
                            .py(px(1.0))
                            .rounded_sm()
                            .hover(|s| s.bg(rgb(0x522b32)).text_color(rgb(0xfc8181)))
                            .text_xs()
                            .text_color(rgb(0x718096))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                act_clear(UiAction::Dict(DictAction::ClearHistory), window, cx);
                            })
                            .child("清空"),
                    )
                }),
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
                    let word_str = item.to_string();
                    let is_current = active_word == Some(item.as_ref());
                    let is_saved = vocab_book.contains_key(&word_str);

                    let w_select = word_str.clone();
                    let act_select = on_action.clone();

                    let w_star = word_str.clone();
                    let act_star = on_action.clone();

                    let w_del = word_str.clone();
                    let act_del = on_action.clone();

                    div()
                        .px_2p5()
                        .py_1p5()
                        .rounded_md()
                        .bg(if is_current {
                            rgb(0x252530)
                        } else if is_saved {
                            rgb(0x1e1c18)
                        } else {
                            rgb(0x18181d)
                        })
                        .border_1()
                        .border_color(if is_saved {
                            rgb(0x4a3d1f)
                        } else {
                            rgb(0x222228)
                        })
                        .hover(|s| s.bg(rgb(0x24242e)))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_1p5()
                        .child(
                            div()
                                .flex_1()
                                .overflow_hidden()
                                .text_sm()
                                .font_weight(if is_saved {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if is_current {
                                    rgb(0x63b3ed)
                                } else if is_saved {
                                    rgb(0xfaf089)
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
                                .child(item.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .px_1p5()
                                        .py(px(1.0))
                                        .rounded_sm()
                                        .bg(if is_saved {
                                            rgb(0x3d321c)
                                        } else {
                                            rgb(0x22222a)
                                        })
                                        .hover(|s| {
                                            if is_saved {
                                                s.bg(rgb(0x522b32)).text_color(rgb(0xfc8181))
                                            } else {
                                                s.bg(rgb(0x5c481c)).text_color(rgb(0xf6e05e))
                                            }
                                        })
                                        .text_xs()
                                        .text_color(if is_saved {
                                            rgb(0xf6e05e)
                                        } else {
                                            rgb(0x718096)
                                        })
                                        .cursor_pointer()
                                        .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                            let action = if is_saved {
                                                DeckAction::RequestRemoveWord(w_star.clone())
                                            } else {
                                                DeckAction::QuickAddFromHistory(w_star.clone())
                                            };
                                            act_star(UiAction::Deck(action), window, cx);
                                        })
                                        .child(if is_saved { "★" } else { "☆" }),
                                )
                                .child(
                                    div()
                                        .px_1()
                                        .py(px(1.0))
                                        .rounded_sm()
                                        .hover(|s| s.bg(rgb(0x522b32)).text_color(rgb(0xfc8181)))
                                        .text_xs()
                                        .text_color(rgb(0x636370))
                                        .cursor_pointer()
                                        .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                            act_del(
                                                UiAction::Dict(DictAction::RemoveHistory(
                                                    w_del.clone(),
                                                )),
                                                window,
                                                cx,
                                            );
                                        })
                                        .child("🗑"),
                                ),
                        )
                })),
        )
        .child(
            div()
                .pt_2()
                .border_t_1()
                .border_color(rgb(0x28282e))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x636370))
                        .child("OPFS 圖譜庫"),
                )
                .child(
                    div()
                        .id("btn-reset-graph-db")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(rgb(0x2a181c))
                        .hover(|s| s.bg(rgb(0x522b32)).text_color(rgb(0xffffff)))
                        .border_1()
                        .border_color(rgb(0x5c2b35))
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xfc8181))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                            act_reset(UiAction::ResetGraphDb, window, cx);
                        })
                        .child("💥 重置 .graph"),
                ),
        )
}
