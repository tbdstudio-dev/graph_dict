use crate::models::WordCardData;
use crate::tts::Accent;
use crate::ui::speak_btn;
use gpui::{App, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::collections::HashMap;
use std::rc::Rc;

pub struct DeckWordRow {
    pub word: String,
    pub stage_label: SharedString,
    pub is_due: bool,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render<P, B, J, R>(
    deck_name: &str,
    rows: &[DeckWordRow],
    word_cache: &HashMap<String, WordCardData>,
    on_start_practice: P,
    on_back_explore: B,
    on_inspect_word: J,
    on_remove_word: R,
) -> impl IntoElement
where
    P: Fn(&mut Window, &mut App) + 'static,
    B: Fn(&mut Window, &mut App) + 'static,
    J: Fn(&String, &mut Window, &mut App) + 'static,
    R: Fn(&String, &mut Window, &mut App) + 'static,
{
    let on_inspect = Rc::new(on_inspect_word);
    let on_remove = Rc::new(on_remove_word);
    let due_count = rows.iter().filter(|r| r.is_due).count();

    let header = div()
        .p_6()
        .border_b_1()
        .border_color(rgb(0x28282e))
        .bg(rgb(0x16161a))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .text_2xl()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xffffff))
                                .child(format!("📘 {}", deck_name)),
                        )
                        .child(
                            div()
                                .px_2p5()
                                .py(px(2.0))
                                .rounded_full()
                                .bg(rgb(0x2d2a1e))
                                .text_xs()
                                .text_color(rgb(0xf6e05e))
                                .child(format!("共 {} 字 · 今日待練 {} 字", rows.len(), due_count)),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x9a9aa6))
                        .cursor_pointer()
                        .hover(|s| s.text_color(rgb(0xffffff)))
                        .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                            on_back_explore(window, cx);
                        })
                        .child("← 返回查詞與語意星系圖"),
                ),
        )
        .child(
            div()
                .px_5()
                .py_2p5()
                .rounded_lg()
                .bg(rgb(0x3182ce))
                .hover(|s| s.bg(rgb(0x4299e1)))
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0xffffff))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                    on_start_practice(window, cx);
                })
                .child("⌨️ 開始拼寫練習"),
        );

    let list = div()
        .id("deck-word-list-scroll")
        .flex_1()
        .w_full()
        .p_6()
        .flex()
        .flex_col()
        .gap_2p5()
        .bg(rgb(0x1b1b1f))
        .overflow_y_scroll()
        .children(rows.iter().map(|row| {
            let zh_text = word_cache
                .get(&row.word)
                .map(|card| {
                    let list: Vec<&str> = card
                        .senses
                        .iter()
                        .filter(|s| s.lang_code.to_lowercase().starts_with("zh"))
                        .map(|s| s.gloss.as_str())
                        .take(3)
                        .collect();
                    if list.is_empty() {
                        "（暫無中文釋義）".to_string()
                    } else {
                        list.join(" ； ")
                    }
                })
                .unwrap_or_else(|| "點擊 🔍 載入完整釋義".to_string());

            let inspect_w = row.word.clone();
            let remove_w = row.word.clone();
            let on_inspect = on_inspect.clone();
            let on_remove = on_remove.clone();

            div()
                .px_4()
                .py_3()
                .rounded_lg()
                .bg(rgb(0x25252b))
                .hover(|s| s.bg(rgb(0x2c2c34)))
                .border_1()
                .border_color(rgb(0x36363e))
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w(px(140.0))
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xffffff))
                                .child(row.word.clone()),
                        )
                        .child(speak_btn("🔊", row.word.clone(), Accent::Us))
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .text_color(rgb(0xd0d0dc))
                                .child(zh_text),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .px_2p5()
                                .py(px(2.0))
                                .rounded_full()
                                .bg(if row.is_due {
                                    rgb(0x3d321c)
                                } else {
                                    rgb(0x1c3329)
                                })
                                .text_xs()
                                .text_color(if row.is_due {
                                    rgb(0xf6e05e)
                                } else {
                                    rgb(0x68d391)
                                })
                                .child(row.stage_label.clone()),
                        )
                        .child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded_sm()
                                .bg(rgb(0x28282e))
                                .hover(|s| s.bg(rgb(0x4a90e2)).text_color(rgb(0xffffff)))
                                .text_xs()
                                .cursor_pointer()
                                .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                    on_inspect(&inspect_w, window, cx);
                                })
                                .child("🔍 圖譜"),
                        )
                        .child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded_sm()
                                .hover(|s| s.bg(rgb(0x522b32)).text_color(rgb(0xfc8181)))
                                .text_xs()
                                .text_color(rgb(0x718096))
                                .cursor_pointer()
                                .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                    on_remove(&remove_w, window, cx);
                                })
                                .child("✕"),
                        ),
                )
        }));

    div()
        .flex_1()
        .h_full()
        .flex()
        .flex_col()
        .child(header)
        .child(list)
}
