use crate::models::{DeckAction, UiAction, VocabDeck};
use gpui::{App, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::collections::HashSet;
use std::rc::Rc;

pub(super) fn render(
    decks: &[VocabDeck],
    selected_deck_id: Option<&str>,
    is_creating_deck: bool,
    history: &[SharedString],
    selected_history: &HashSet<SharedString>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let content = if is_creating_deck {
        render_create_deck_mode(history, selected_history, on_action).into_any_element()
    } else {
        render_deck_list_mode(decks, selected_deck_id, on_action).into_any_element()
    };

    div()
        .w(px(240.0))
        .h_full()
        .bg(rgb(0x131317))
        .border_r_1()
        .border_color(rgb(0x28282e))
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(content)
}

fn render_deck_list_mode(
    decks: &[VocabDeck],
    selected_deck_id: Option<&str>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let act_create = on_action.clone();

    div()
        .flex_1()
        .p_3()
        .flex()
        .flex_col()
        .gap_2()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .px_1()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xf6e05e))
                        .child(format!("📚 全部單字本 ({})", decks.len())),
                )
                .child(
                    div()
                        .px_2()
                        .py(px(2.0))
                        .rounded_sm()
                        .bg(rgb(0x2b4c7e))
                        .hover(|s| s.bg(rgb(0x3182ce)))
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xffffff))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                            act_create(UiAction::Deck(DeckAction::StartCreate), win, cx);
                        })
                        .child("＋ 新增"),
                ),
        )
        .child(if decks.is_empty() {
            div()
                .px_2()
                .py_2()
                .text_xs()
                .text_color(rgb(0x636370))
                .child("尚未建立單字本，點擊右上角「＋ 新增」從歷史單字建立")
                .into_any_element()
        } else {
            div()
                .id("sidebar-decks-scroll")
                .flex_1()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1p5()
                .children(decks.iter().map(|deck| {
                    let is_active = selected_deck_id == Some(deck.id.as_str());
                    let deck_id = deck.id.clone();
                    let act_open = on_action.clone();

                    div()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(if is_active {
                            rgb(0x2b4c7e)
                        } else {
                            rgb(0x1c1c22)
                        })
                        .hover(|s| if is_active { s } else { s.bg(rgb(0x25252d)) })
                        .border_1()
                        .border_color(if is_active {
                            rgb(0x4a90e2)
                        } else {
                            rgb(0x28282e)
                        })
                        .flex()
                        .items_center()
                        .justify_between()
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                            act_open(
                                UiAction::Deck(DeckAction::SelectDeck(deck_id.clone())),
                                window,
                                cx,
                            );
                        })
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(if is_active {
                                    rgb(0xffffff)
                                } else {
                                    rgb(0xe2e2ec)
                                })
                                .child(format!("📘 {}", deck.name)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x90cdf4))
                                .child(format!("{}字", deck.words.len())),
                        )
                }))
                .into_any_element()
        })
}

fn render_create_deck_mode(
    history: &[SharedString],
    selected_history: &HashSet<SharedString>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let act_cancel = on_action.clone();
    let act_pack = on_action.clone();
    let selected_count = selected_history.len();

    div()
        .flex_1()
        .p_3()
        .flex()
        .flex_col()
        .gap_2()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0x68d391))
                        .child(format!("☑️ 勾選歷史單字 ({})", selected_count)),
                )
                .child(
                    div()
                        .px_1p5()
                        .py(px(2.0))
                        .rounded_sm()
                        .bg(rgb(0x28282e))
                        .hover(|s| s.bg(rgb(0x3a3a44)))
                        .text_xs()
                        .text_color(rgb(0xa0aec0))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                            act_cancel(UiAction::Deck(DeckAction::CancelCreate), win, cx);
                        })
                        .child("取消"),
                ),
        )
        .child(
            div()
                .id("sidebar-create-deck-scroll")
                .flex_1()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1()
                .children(history.iter().rev().map(|item| {
                    let is_checked = selected_history.contains(item);
                    let w_toggle = item.clone();
                    let act_toggle = on_action.clone();

                    div()
                        .px_3()
                        .py_1p5()
                        .rounded_md()
                        .bg(if is_checked {
                            rgb(0x1c3329)
                        } else {
                            rgb(0x18181d)
                        })
                        .border_1()
                        .border_color(if is_checked {
                            rgb(0x2f6b50)
                        } else {
                            rgb(0x28282e)
                        })
                        .hover(|s| s.bg(rgb(0x22222a)))
                        .text_sm()
                        .text_color(if is_checked {
                            rgb(0x68d391)
                        } else {
                            rgb(0xd0d0dc)
                        })
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                            act_toggle(
                                UiAction::Deck(DeckAction::ToggleHistory(w_toggle.clone())),
                                win,
                                cx,
                            );
                        })
                        .child(format!("{} {}", if is_checked { "☑️" } else { "⬜" }, item))
                })),
        )
        .child(
            div()
                .py_2()
                .rounded_md()
                .bg(if selected_count > 0 {
                    rgb(0x3182ce)
                } else {
                    rgb(0x28282e)
                })
                .hover(|s| {
                    if selected_count > 0 {
                        s.bg(rgb(0x4299e1))
                    } else {
                        s
                    }
                })
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(if selected_count > 0 {
                    rgb(0xffffff)
                } else {
                    rgb(0x636370)
                })
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                    if selected_count > 0 {
                        act_pack(UiAction::Deck(DeckAction::PackSelected), win, cx);
                    }
                })
                .child(format!("📦 建立單字本 ({} 字)", selected_count)),
        )
}
