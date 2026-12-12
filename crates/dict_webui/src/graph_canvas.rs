use crate::models::WordCardData;
use crate::tts::{Accent, speak};
use gpui::{App, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

fn speak_btn(label: &'static str, text: String, accent: Accent) -> impl IntoElement {
    div()
        .px_2()
        .py(px(2.0))
        .rounded_md()
        .bg(rgb(0x28282e))
        .hover(|s| s.bg(rgb(0x4a90e2)).text_color(rgb(0xffffff)))
        .border_1()
        .border_color(rgb(0x36363e))
        .text_xs()
        .text_color(rgb(0xd0d0dc))
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_event, _window, _cx| {
            speak(&text, accent);
        })
        .child(label)
}

pub fn render_graph_canvas<F>(
    card: Option<&WordCardData>,
    status_msg: SharedString,
    on_select_word: F,
) -> impl IntoElement
where
    F: Fn(&String, &mut Window, &mut App) + 'static,
{
    let on_select_word = Rc::new(on_select_word);

    let mut main_area = div().flex_1().h_full().flex().flex_col().overflow_hidden();

    // 頂部狀態與篩選列
    main_area = main_area.child(
        div()
            .h(px(48.0))
            .px_5()
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(rgb(0x28282e))
            .text_sm()
            .text_color(rgb(0x9a9aa6))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child("圖譜顯示：")
                    .child(filter_pill("● 同義/反義關聯", 0x23382e, 0x68d391))
                    .child(filter_pill("● 造句共現星系 (2-Hop)", 0x2e253d, 0xb794f4)),
            )
            .child(status_msg),
    );

    let Some(card) = card else {
        return main_area.child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_base()
                .text_color(rgb(0x9a9aa6))
                .child("在上方輸入英文單字並按 Enter，即可展開詞彙圖譜與完整解析"),
        );
    };

    // 右側上半部：可點擊的共現單字星系
    let graph_view = div()
        .h_2_5()
        .w_full()
        .relative()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_4()
        .border_b_1()
        .border_color(rgb(0x36363e))
        .child(
            div()
                .px_6()
                .py_3()
                .rounded_full()
                .bg(rgb(0x4a90e2))
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0xffffff))
                .shadow_lg()
                .child(card.word.clone()),
        )
        .child(
            div()
                .max_w(px(800.0))
                .flex()
                .flex_wrap()
                .justify_center()
                .gap_2()
                .children(card.co_occurring_words.iter().map(|(w, freq)| {
                    let word_click = w.clone();
                    let on_select = on_select_word.clone();
                    div()
                        .px_3()
                        .py_1()
                        .rounded_full()
                        .bg(rgb(0x28282e))
                        .hover(|s| s.bg(rgb(0x3b4252)).border_color(rgb(0x4a90e2)))
                        .border_1()
                        .border_color(rgb(0x4a5568))
                        .text_sm()
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_event, window, cx| {
                            on_select(&word_click, window, cx);
                        })
                        .child(format!("{} · {}", w, freq))
                })),
        );

    // 1. 提取所有中文釋義（lang_code 以 "zh" 開頭）組成頂部快速中文摘要
    let zh_summary: Vec<&str> = card
        .senses
        .iter()
        .filter(|s| s.lang_code.to_lowercase().starts_with("zh"))
        .map(|s| s.gloss.as_str())
        .collect();

    // 2. 將釋義排序：中文 ("zh") 優先排在最前面，其他語言緊接在後
    let mut sorted_senses: Vec<_> = card.senses.iter().collect();
    sorted_senses.sort_by_key(|s| !s.lang_code.to_lowercase().starts_with("zh"));

    let ipa_line = format!(
        "US: {}   |   KK: {}   |   UK: {}",
        card.ipa_us.as_deref().unwrap_or("-"),
        card.kk_us.as_deref().unwrap_or("-"),
        card.ipa_uk.as_deref().unwrap_or("-")
    );

    let mut header_block = div().flex().flex_col().gap_2().child(
        div()
            .flex()
            .items_center() // 改成 items_center 讓大標題、音標與按鈕水平對齊
            .gap_4()
            .child(
                div()
                    .text_size(px(30.0))
                    .font_weight(FontWeight::BOLD)
                    .child(card.word.clone()),
            )
            .child(
                div()
                    .text_size(px(16.0))
                    .text_color(rgb(0xb0b0be))
                    .child(ipa_line),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(speak_btn("🔊 US", card.word.clone(), Accent::Us))
                    .child(speak_btn("🔊 UK", card.word.clone(), Accent::Uk)),
            ),
    );

    // 如果有中文釋義，在標題正下方顯示醒目的中文總覽條
    if !zh_summary.is_empty() {
        header_block = header_block.child(
            div()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(rgb(0x2d2a1e))
                .border_1()
                .border_color(rgb(0x5c5028))
                .text_size(px(18.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0xf6e05e))
                .child(format!("🀄 {}", zh_summary.join(" ； "))),
        );
    }

    let detail_view = div()
        .id("right-detail-scroll")
        .flex_1()
        .w_full()
        .p_6()
        .flex()
        .flex_col()
        .gap_4()
        .bg(rgb(0x1b1b1f))
        .overflow_y_scroll()
        .child(header_block)
        .children(sorted_senses.into_iter().enumerate().map(|(i, sense)| {
            let is_zh = sense.lang_code.to_lowercase().starts_with("zh");

            // 中文釋義用暖金色徽章，英文用藍色徽章，一眼區分
            let (badge_bg, badge_text) = if is_zh {
                (rgb(0x5c481c), rgb(0xf6e05e))
            } else {
                (rgb(0x2b4c7e), rgb(0x90cdf4))
            };

            let mut card_box = div()
                .p_4()
                .rounded_lg()
                .bg(rgb(0x25252b))
                .border_1()
                .border_color(if is_zh { rgb(0x5c5028) } else { rgb(0x36363e) })
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap_3()
                        .child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded_sm()
                                .bg(badge_bg)
                                .text_size(px(14.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(badge_text)
                                .child(format!("{} | {}", sense.pos, sense.lang_code)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(18.0))
                                .line_height(px(26.0))
                                .text_color(if is_zh { rgb(0xfefcbf) } else { rgb(0xf2f2f5) })
                                .child(format!("{}. {}", i + 1, sense.gloss)),
                        ),
                );

            for ex in &sense.examples {
                let mut ex_row = div()
                    .pl_3()
                    .border_l_2()
                    .border_color(rgb(0x4a90e2))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(16.0))
                            .line_height(px(24.0))
                            .text_color(rgb(0xe2e2ec))
                            .child(format!("💬 \"{}\"", ex.text)),
                    );

                let notes: Vec<(String, String)> = ex
                    .word_glosses
                    .iter()
                    .filter_map(|(idx, w, glosses)| {
                        let first_g = glosses.first()?;
                        let extra = if glosses.len() > 1 {
                            format!(" (+{}義)", glosses.len() - 1)
                        } else {
                            String::new()
                        };
                        Some((w.clone(), format!("[{}] {} : {}{}", idx, w, first_g, extra)))
                    })
                    .collect();

                if !notes.is_empty() {
                    ex_row = ex_row.child(
                        div()
                            .pl_3()
                            .flex()
                            .flex_col() // 👈 改成垂直排列，讓 [0] [1] [2] 一行一個整齊往下排
                            .gap_1()
                            .text_size(px(15.0))
                            .line_height(px(22.0))
                            .text_color(rgb(0xa8a8b8))
                            .children(notes.into_iter().map(|(target_word, label)| {
                                let on_select = on_select_word.clone();
                                div()
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_sm()
                                    .hover(|s| s.bg(rgb(0x32323c)).text_color(rgb(0xffffff)))
                                    .cursor_pointer()
                                    .on_mouse_down(MouseButton::Left, move |_event, window, cx| {
                                        on_select(&target_word, window, cx);
                                    })
                                    .child(label)
                            })),
                    );
                }
                card_box = card_box.child(ex_row);
            }

            card_box
        }));

    main_area.child(graph_view).child(detail_view)
}

fn filter_pill(label: &'static str, bg_hex: u32, text_hex: u32) -> impl IntoElement {
    div()
        .px_3()
        .py_1()
        .rounded_full()
        .bg(rgb(bg_hex))
        .text_color(rgb(text_hex))
        .child(label)
}
