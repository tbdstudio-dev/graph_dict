mod graph_panel;
mod history_sidebar;
mod peek_card;
mod pills;
mod vocabulary;

use crate::models::{DictAction, PeekState, UiAction, VocabItem, WordCardData};
use crate::text_input::TextInput;
use gpui::{App, Entity, SharedString, Window, div, prelude::*, px, rgb};
use pills::filter_pill;
use std::collections::HashMap;
use std::rc::Rc;

#[allow(clippy::too_many_arguments)]
pub fn render(
    text_input: Entity<TextInput>,
    history: &[SharedString],
    card: Option<&WordCardData>,
    peek_state: Option<&PeekState>,
    status_msg: SharedString,
    vocab_book: &HashMap<String, VocabItem>,
    all_tags: &[String],
    tagging_word: Option<&str>,
    tag_input: Entity<TextInput>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let active_word = card.map(|c| c.word.as_str());

    let mut right_pane = div()
        .flex_1()
        .h_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(
            div()
                .h(px(52.0))
                .px_4()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .border_b_1()
                .border_color(rgb(0x28282e))
                .bg(rgb(0x16161a))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().w(px(260.0)).child(text_input))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_xs()
                                .child(filter_pill("▲ 上位", 0x382d1a, 0xf6ad55))
                                .child(filter_pill("≈ 同義", 0x1a3328, 0x68d391))
                                .child(filter_pill("≠ 反義", 0x3b2025, 0xfc8181))
                                .child(filter_pill("🧩 部分", 0x1c2e42, 0x63b3ed))
                                .child(filter_pill("🔗 相關", 0x2c223d, 0xb794f4)),
                        ),
                )
                .child(div().text_xs().text_color(rgb(0x9a9aa6)).child(status_msg)),
        );

    if let Some(card) = card {
        let s1 = on_action.clone();
        let h1 = on_action.clone();
        let s2 = on_action.clone();
        let h2 = on_action.clone();
        let vocab_item = vocab_book.get(&card.word);
        let is_tagging_this = tagging_word == Some(card.word.as_str());

        right_pane = right_pane
            .child(graph_panel::render_graph_panel(
                card,
                peek_state,
                Rc::new(move |w: &String, win: &mut Window, cx: &mut App| {
                    s1(UiAction::Dict(DictAction::SearchWord(w.clone())), win, cx);
                }),
                Rc::new(move |w: &Option<String>, win: &mut Window, cx: &mut App| {
                    h1(UiAction::Dict(DictAction::HoverWord(w.clone())), win, cx);
                }),
            ))
            .child(vocabulary::render_vocabulary(
                card,
                vocab_item,
                all_tags,
                is_tagging_this,
                tag_input,
                Rc::new(move |w: &String, win: &mut Window, cx: &mut App| {
                    s2(UiAction::Dict(DictAction::SearchWord(w.clone())), win, cx);
                }),
                Rc::new(move |w: &Option<String>, win: &mut Window, cx: &mut App| {
                    h2(UiAction::Dict(DictAction::HoverWord(w.clone())), win, cx);
                }),
                on_action.clone(),
            ));
    } else {
        right_pane = right_pane.child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_base()
                .text_color(rgb(0x9a9aa6))
                .child("在上方輸入英文單字並按 Enter，即可展開詞彙圖譜與完整解析"),
        );
    }

    div()
        .flex_1()
        .w_full()
        .flex()
        .flex_row()
        .overflow_hidden()
        .child(history_sidebar::render(history, active_word, on_action))
        .child(right_pane)
}
