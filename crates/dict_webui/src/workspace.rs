mod components;
mod graph_panel;
mod sidebar;
mod vocabulary;

use crate::models::{PeekState, WordCardData};
use components::filter_pill;
use gpui::{App, SharedString, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

pub fn render_workspace<F, H, S>(
    history: &[SharedString],
    card: Option<&WordCardData>,
    peek_state: Option<&PeekState>,
    status_msg: SharedString,
    on_select_history: S,
    on_select_word: F,
    on_hover_word: H,
) -> impl IntoElement
where
    S: Fn(&SharedString, &mut Window, &mut App) + 'static,
    F: Fn(&String, &mut Window, &mut App) + 'static,
    H: Fn(&Option<String>, &mut Window, &mut App) + 'static,
{
    let on_select_word = Rc::new(on_select_word);
    let on_hover_word = Rc::new(on_hover_word);
    let active_word = card.map(|c| c.word.as_str());

    let mut right_pane = div().flex_1().h_full().flex().flex_col().overflow_hidden();

    right_pane = right_pane.child(
        div()
            .h(px(44.0))
            .px_5()
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(rgb(0x28282e))
            .text_xs()
            .text_color(rgb(0x9a9aa6))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child("語意星系：")
                    .child(filter_pill("▲ 上位", 0x382d1a, 0xf6ad55))
                    .child(filter_pill("≈ 同義", 0x1a3328, 0x68d391))
                    .child(filter_pill("≠ 反義", 0x3b2025, 0xfc8181))
                    .child(filter_pill("🧩 部分", 0x1c2e42, 0x63b3ed))
                    .child(filter_pill("🔗 相關", 0x2c223d, 0xb794f4)),
            )
            .child(status_msg),
    );

    right_pane = if let Some(card) = card {
        right_pane
            .child(graph_panel::render_graph_panel(
                card,
                peek_state,
                on_select_word.clone(),
                on_hover_word.clone(),
            ))
            .child(vocabulary::render_vocabulary(
                card,
                on_select_word,
                on_hover_word,
            ))
    } else {
        right_pane.child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_base()
                .text_color(rgb(0x9a9aa6))
                .child("在上方輸入英文單字並按 Enter，即可展開詞彙圖譜與完整解析"),
        )
    };

    // 左側 Sidebar + 右側主面板 統一由 workspace 組裝輸出
    div()
        .flex_1()
        .w_full()
        .flex()
        .flex_row()
        .overflow_hidden()
        .child(sidebar::render_sidebar(
            history,
            active_word,
            on_select_history,
        ))
        .child(right_pane)
}
