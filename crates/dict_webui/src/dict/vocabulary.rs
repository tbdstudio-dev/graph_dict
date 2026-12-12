use super::pills::rel_pill;
use crate::models::WordCardData;
use crate::tts::Accent;
use crate::ui::speak_btn;
use gpui::{App, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

pub(super) fn render_vocabulary<F, H>(
    card: &WordCardData,
    on_select_word: Rc<F>,
    on_hover_word: Rc<H>,
) -> impl IntoElement
where
    F: Fn(&String, &mut Window, &mut App) + 'static,
    H: Fn(&Option<String>, &mut Window, &mut App) + 'static,
{
    let zh_summary: Vec<&str> = card
        .senses
        .iter()
        .filter(|s| s.lang_code.to_lowercase().starts_with("zh"))
        .map(|s| s.gloss.as_str())
        .collect();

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
            .items_center()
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

    div()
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

            if !sense.relations.is_empty() {
                card_box = card_box.child(
                    div().pl_2().flex().flex_wrap().gap_1p5().children(
                        sense
                            .relations
                            .iter()
                            .enumerate()
                            .map(|(rel_idx, (rel, target))| {
                                let (prefix, bg, hv, bd, fg) = match rel.as_str() {
                                    "synonym" => ("≈", 0x1c3329, 0x27493a, 0x2f6b50, 0x68d391),
                                    "antonym" => ("≠", 0x362024, 0x522b32, 0x743640, 0xfc8181),
                                    "hypernym" => ("▲", 0x382d1a, 0x544224, 0x8c6d36, 0xfbd38d),
                                    "meronym" => ("🧩", 0x1c2e42, 0x284361, 0x3b638f, 0x90cdf4),
                                    _ => ("🔗", 0x2c223d, 0x413259, 0x624b87, 0xd6bcfa),
                                };
                                rel_pill(
                                    SharedString::from(format!(
                                        "sense-{}-{}-{}",
                                        i, rel_idx, target
                                    )),
                                    format!("{} {}", prefix, target),
                                    target.clone(),
                                    bg,
                                    hv,
                                    bd,
                                    fg,
                                    on_hover_word.clone(),
                                )
                            }),
                    ),
                );
            }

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
                            .flex_col()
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
        }))
}
