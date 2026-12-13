mod graph_panel;
mod history_sidebar;
mod peek_card;
mod pills;
mod sentence_graph;
mod vocabulary;
use crate::models::{
    ActiveSentenceGraph, DictAction, GraphViewMode, PeekState, UiAction, VocabItem,
};
use crate::text_input::TextInput;
use dict_server::{ExampleDetail, SenseDetail, SentenceTokenNode, WordCard};
use gpui::{App, Entity, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use pills::filter_pill;
use std::collections::HashMap;
use std::rc::Rc;

#[allow(clippy::too_many_arguments)]
pub fn render(
    text_input: Entity<TextInput>,
    history: &[SharedString],
    card: Option<&WordCard>,
    peek_state: Option<&PeekState>,
    active_sentence: Option<&ActiveSentenceGraph>,
    graph_mode: GraphViewMode,
    status_msg: SharedString,
    vocab_book: &HashMap<String, VocabItem>,
    all_tags: &[String],
    tagging_word: Option<&str>,
    tag_input: Entity<TextInput>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let active_word = card.map(|c| c.word.as_str());
    let has_sentence = active_sentence.is_some();

    let act_word_tab = on_action.clone();
    let act_sent_tab = on_action.clone();

    // 頂部視圖模式切換器：[ 🌐 詞彙圖譜 ] [ 🧩 句子拆解 ]
    let mode_switcher = div()
        .p(px(2.0))
        .rounded_md()
        .bg(rgb(0x101014))
        .border_1()
        .border_color(rgb(0x2d2d36))
        .flex()
        .items_center()
        .gap_1()
        .child(
            div()
                .px_2p5()
                .py(px(3.0))
                .rounded_sm()
                .bg(if graph_mode == GraphViewMode::WordGraph {
                    rgb(0x2b4c7e)
                } else {
                    rgb(0x101014)
                })
                .hover(|s| {
                    if graph_mode == GraphViewMode::WordGraph {
                        s.bg(rgb(0x315994))
                    } else {
                        s.bg(rgb(0x22222a))
                    }
                })
                .text_xs()
                .font_weight(if graph_mode == GraphViewMode::WordGraph {
                    FontWeight::BOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if graph_mode == GraphViewMode::WordGraph {
                    rgb(0xffffff)
                } else {
                    rgb(0x9a9aa6)
                })
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                    act_word_tab(
                        UiAction::SetGraphViewMode(GraphViewMode::WordGraph),
                        win,
                        cx,
                    );
                })
                .child("🌐 詞彙圖譜"),
        )
        .child(
            div()
                .px_2p5()
                .py(px(3.0))
                .rounded_sm()
                .bg(
                    if graph_mode == GraphViewMode::SentenceGraph && has_sentence {
                        rgb(0x2b4c7e)
                    } else {
                        rgb(0x101014)
                    },
                )
                .hover(|s| {
                    if !has_sentence {
                        s
                    } else if graph_mode == GraphViewMode::SentenceGraph {
                        s.bg(rgb(0x315994))
                    } else {
                        s.bg(rgb(0x22222a))
                    }
                })
                .text_xs()
                .font_weight(
                    if graph_mode == GraphViewMode::SentenceGraph && has_sentence {
                        FontWeight::BOLD
                    } else {
                        FontWeight::NORMAL
                    },
                )
                .text_color(if !has_sentence {
                    rgb(0x4a4a55)
                } else if graph_mode == GraphViewMode::SentenceGraph {
                    rgb(0xffffff)
                } else {
                    rgb(0x9a9aa6)
                })
                .cursor(if has_sentence {
                    gpui::CursorStyle::PointingHand
                } else {
                    gpui::CursorStyle::Arrow
                })
                .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                    if has_sentence {
                        act_sent_tab(
                            UiAction::SetGraphViewMode(GraphViewMode::SentenceGraph),
                            win,
                            cx,
                        );
                    }
                })
                .child("🧩 句子拆解"),
        );

    let mut right_pane = div()
        .relative()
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
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().text_xs().text_color(rgb(0x9a9aa6)).child(status_msg))
                        .child(mode_switcher),
                ),
        );

    if let Some(card) = card {
        let s1 = on_action.clone();
        let h1 = on_action.clone();
        let s2 = on_action.clone();
        let h2 = on_action.clone();
        let s3 = on_action.clone();
        let vocab_item = vocab_book.get(&card.word);
        let is_tagging_this = tagging_word == Some(card.word.as_str());

        let is_sentence_mode =
            graph_mode == GraphViewMode::SentenceGraph && active_sentence.is_some();

        let top_canvas = if let Some(sent_graph) = active_sentence
            && is_sentence_mode
        {
            sentence_graph::render_sentence_graph(
                sent_graph,
                peek_state, // 👈 傳進去
                Rc::new(move |w: &String, win: &mut Window, cx: &mut App| {
                    s3(UiAction::Dict(DictAction::SearchWord(w.clone())), win, cx);
                }),
                on_action.clone(),
            )
            .into_any_element()
        } else {
            graph_panel::render_graph_panel(
                card,
                peek_state,
                Rc::new(move |w: &String, win: &mut Window, cx: &mut App| {
                    s1(UiAction::Dict(DictAction::SearchWord(w.clone())), win, cx);
                }),
                Rc::new(move |w: &Option<String>, win: &mut Window, cx: &mut App| {
                    h1(UiAction::Dict(DictAction::HoverWord(w.clone())), win, cx);
                }),
            )
            .into_any_element()
        };

        right_pane = right_pane
            .child(top_canvas)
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
        .child(history_sidebar::render(
            history,
            active_word,
            vocab_book,
            on_action,
        ))
        .child(right_pane)
}
