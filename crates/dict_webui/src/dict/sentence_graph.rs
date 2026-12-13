use crate::models::{ActiveSentenceGraph, UiAction};
use gpui::{App, FontWeight, MouseButton, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

pub(super) fn render_sentence_graph(
    sent_graph: &ActiveSentenceGraph,
    on_select_word: Rc<dyn Fn(&String, &mut Window, &mut App)>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let act_close = on_action.clone();

    div()
        .w_full()
        .h(px(240.0))
        .p_4()
        .rounded_lg()
        .bg(rgb(0x16161a))
        .border_1()
        .border_color(rgb(0x3182ce))
        .flex()
        .flex_col()
        .gap_3()
        // 頂部：正在解析的句子原文 + 返回按鈕
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0x90cdf4))
                        .child(format!("🧩 句子解析：\"{}\"", sent_graph.text)),
                )
                .child(
                    div()
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .bg(rgb(0x28282e))
                        .hover(|s| s.bg(rgb(0x3a3a44)))
                        .border_1()
                        .border_color(rgb(0x4a5568))
                        .text_xs()
                        .text_color(rgb(0xe2e2ec))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                            act_close(UiAction::CloseSentenceGraph, win, cx);
                        })
                        .child("← 返回詞彙圖譜"),
                ),
        )
        // 中央軌道區：按句子順序排列單字節點膠囊（點擊可跳轉查詢該單字）
        .child(if sent_graph.is_loading {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(rgb(0x9a9aa6))
                .child("⏳ 正在展開星狀單字節點...")
                .into_any_element()
        } else {
            div()
                .id("sentence-tokens-scroll") // 👈 加上 id 就能呼叫 overflow_y_scroll()
                .flex_1()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_center()
                .gap_2p5()
                .overflow_y_scroll()
                .children(sent_graph.tokens.iter().map(|tok| {
                    let w_click = tok.word.clone();
                    let select_cb = on_select_word.clone();
                    let first_gloss = tok.glosses.first().map(|s| s.as_str()).unwrap_or("-");

                    div()
                        .px_3()
                        .py_1p5()
                        .rounded_lg()
                        .bg(rgb(0x22252e))
                        .hover(|s| s.bg(rgb(0x2b4c7e)).border_color(rgb(0x63b3ed)))
                        .border_1()
                        .border_color(rgb(0x3b638f))
                        .flex()
                        .flex_col()
                        .items_center()
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                            select_cb(&w_click, win, cx);
                        })
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xffffff))
                                .child(format!("[{}] {}", tok.index, tok.word)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x90cdf4))
                                .max_w(px(140.0))
                                .truncate()
                                .child(first_gloss.to_string()),
                        )
                }))
                .into_any_element()
        })
}
