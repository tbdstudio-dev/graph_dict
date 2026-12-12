use crate::models::{PeekState, WordCardData};
use crate::tts::{Accent, speak};
use gpui::{
    App, Bounds, FontWeight, MouseButton, PathBuilder, Pixels, SharedString, Window, canvas, div,
    point, prelude::*, px, rgb, rgba,
};
use std::collections::HashSet;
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

#[allow(clippy::too_many_arguments)]
fn rel_pill<H>(
    id: impl Into<gpui::ElementId>,
    display: String,
    target_word: String,
    bg_hex: u32,
    hover_hex: u32,
    border_hex: u32,
    text_hex: u32,
    on_hover: Rc<H>,
) -> impl IntoElement
where
    H: Fn(&Option<String>, &mut Window, &mut App) + 'static,
{
    div()
        .id(id)
        .px_2p5()
        .py(px(3.0))
        .rounded_full()
        .bg(rgb(bg_hex))
        .hover(move |s| s.bg(rgb(hover_hex)).border_color(rgb(text_hex)))
        .border_1()
        .border_color(rgb(border_hex))
        .text_xs()
        .text_color(rgb(text_hex))
        .on_hover(move |hovered, window, cx| {
            if *hovered {
                on_hover(&Some(target_word.clone()), window, cx);
            } else {
                on_hover(&None, window, cx);
            }
        })
        .child(display)
}

pub fn render_graph_canvas<F, H>(
    card: Option<&WordCardData>,
    peek_state: Option<&PeekState>,
    status_msg: SharedString,
    on_select_word: F,
    on_hover_word: H,
) -> impl IntoElement
where
    F: Fn(&String, &mut Window, &mut App) + 'static,
    H: Fn(&Option<String>, &mut Window, &mut App) + 'static,
{
    let on_select_word = Rc::new(on_select_word);
    let on_hover_word = Rc::new(on_hover_word);
    let mut main_area = div().flex_1().h_full().flex().flex_col().overflow_hidden();

    main_area = main_area.child(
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

    let mut synonyms = Vec::new();
    let mut antonyms = Vec::new();
    let mut hypernyms = Vec::new();
    let mut meronyms = Vec::new();
    let mut related = Vec::new();
    let mut seen = HashSet::new();

    for sense in &card.senses {
        for (rel, target) in &sense.relations {
            if !seen.insert((rel.clone(), target.clone())) {
                continue;
            }
            match rel.as_str() {
                "synonym" => synonyms.push(target.clone()),
                "antonym" => antonyms.push(target.clone()),
                "hypernym" => hypernyms.push(target.clone()),
                "meronym" => meronyms.push(target.clone()),
                "related" => related.push(target.clone()),
                _ => {}
            }
        }
    }

    let orbit_bg = canvas(
        |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, _, window, _cx| {
            let cx_pt = point(
                bounds.origin.x + bounds.size.width * 0.5,
                bounds.origin.y + bounds.size.height * 0.5,
            );
            let rx_outer = bounds.size.width * 0.36;
            let ry_outer = bounds.size.height * 0.40;
            let rx_inner = bounds.size.width * 0.18;
            let ry_inner = bounds.size.height * 0.22;

            let mut axes = PathBuilder::stroke(px(1.5));
            axes.move_to(point(cx_pt.x - rx_outer, cx_pt.y));
            axes.line_to(point(cx_pt.x + rx_outer, cx_pt.y));
            axes.move_to(point(cx_pt.x, cx_pt.y - ry_outer));
            axes.line_to(point(cx_pt.x, cx_pt.y + ry_outer));
            if let Ok(path) = axes.build() {
                window.paint_path(path, rgba(0x4a90e228));
            }

            for (rx, ry, color) in [
                (rx_inner, ry_inner, rgba(0x63b3ed22)),
                (rx_outer, ry_outer, rgba(0xb794f418)),
            ] {
                let mut ring = PathBuilder::stroke(px(1.0));
                let steps = 64;
                for i in 0..=steps {
                    let theta = (i as f32 / steps as f32) * std::f32::consts::TAU;
                    let pt = point(cx_pt.x + rx * theta.cos(), cx_pt.y + ry * theta.sin());
                    if i == 0 {
                        ring.move_to(pt);
                    } else {
                        ring.line_to(pt);
                    }
                }
                if let Ok(path) = ring.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .size_full()
    .absolute()
    .top_0()
    .left_0();
    let top_orbit = div()
        .flex()
        .items_center()
        .justify_center()
        .flex_wrap()
        .gap_1p5()
        .when(!hypernyms.is_empty(), |d| {
            d.child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xf6ad55))
                    .mr_1()
                    .child("▲ 上位"),
            )
            .children(hypernyms.into_iter().take(8).map(|w| {
                rel_pill(
                    SharedString::from(format!("hyp-{}", w)),
                    w.clone(),
                    w,
                    0x382d1a,
                    0x544224,
                    0x8c6d36,
                    0xfbd38d,
                    on_hover_word.clone(),
                )
            }))
        });

    let bottom_orbit = div()
        .flex()
        .items_center()
        .justify_center()
        .flex_wrap()
        .gap_1p5()
        .when(!meronyms.is_empty(), |d| {
            d.child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0x63b3ed))
                    .mr_1()
                    .child("🧩 部分"),
            )
            .children(meronyms.into_iter().take(6).map(|w| {
                rel_pill(
                    SharedString::from(format!("mer-{}", w)),
                    w.clone(),
                    w,
                    0x1c2e42,
                    0x284361,
                    0x3b638f,
                    0x90cdf4,
                    on_hover_word.clone(),
                )
            }))
        })
        .when(!related.is_empty(), |d| {
            d.child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xb794f4))
                    .ml_2()
                    .mr_1()
                    .child("🔗 相關"),
            )
            .children(related.into_iter().take(8).map(|w| {
                rel_pill(
                    SharedString::from(format!("rel-{}", w)),
                    w.clone(),
                    w,
                    0x2c223d,
                    0x413259,
                    0x624b87,
                    0xd6bcfa,
                    on_hover_word.clone(),
                )
            }))
        });

    let left_wing = div()
        .flex_1()
        .flex()
        .flex_col()
        .items_end()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0xfc8181))
                .child(format!("≠ 反義 ({})", antonyms.len())),
        )
        .child(div().flex().flex_wrap().justify_end().gap_1p5().children(
            antonyms.into_iter().take(10).map(|w| {
                rel_pill(
                    SharedString::from(format!("ant-{}", w)),
                    w.clone(),
                    w,
                    0x362024,
                    0x522b32,
                    0x743640,
                    0xfed7d7,
                    on_hover_word.clone(),
                )
            }),
        ));

    let right_wing = div()
        .flex_1()
        .flex()
        .flex_col()
        .items_start()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0x68d391))
                .child(format!("≈ 同義 ({})", synonyms.len())),
        )
        .child(div().flex().flex_wrap().justify_start().gap_1p5().children(
            synonyms.into_iter().take(10).map(|w| {
                rel_pill(
                    SharedString::from(format!("syn-{}", w)),
                    w.clone(),
                    w,
                    0x1c3329,
                    0x27493a,
                    0x2f6b50,
                    0xc6f6d5,
                    on_hover_word.clone(),
                )
            }),
        ));

    let center_hub = div()
        .p_1p5()
        .rounded_full()
        .bg(rgba(0x4a90e225))
        .border_1()
        .border_color(rgba(0x90cdf455))
        .child(
            div()
                .px_6()
                .py_2p5()
                .rounded_full()
                .bg(rgb(0x3182ce))
                .border_2()
                .border_color(rgb(0xbee3f8))
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0xffffff))
                .shadow_lg()
                .child(card.word.clone()),
        );

    let mut graph_view = div()
        .h(px(280.0))
        .w_full()
        .px_6()
        .py_3()
        .relative()
        .flex()
        .flex_col()
        .items_center()
        .justify_between()
        .bg(rgb(0x131318))
        .border_b_1()
        .border_color(rgb(0x36363e))
        .child(orbit_bg)
        .child(top_orbit)
        .child(
            div()
                .w_full()
                .max_w(px(1100.0))
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .child(left_wing)
                .child(center_hub)
                .child(right_wing),
        )
        .child(bottom_orbit);

    if let Some(state) = peek_state {
        let (word_title, ipa_text, body_text, body_color, can_dive) = match state {
            PeekState::Loading(w) => (
                w.clone(),
                "正在查詢詞庫...".to_string(),
                "⏳ 載入中...".to_string(),
                rgb(0x90cdf4),
                false,
            ),
            PeekState::NotFound(w) => (
                w.clone(),
                "US: -".to_string(),
                "⚠️ 本地詞庫尚未收錄此單字".to_string(),
                rgb(0xfc8181),
                false,
            ),
            PeekState::Loaded(peek) => {
                let zh_list: Vec<&str> = peek
                    .senses
                    .iter()
                    .filter(|s| s.lang_code.to_lowercase().starts_with("zh"))
                    .map(|s| s.gloss.as_str())
                    .take(3)
                    .collect();

                let preview = if !zh_list.is_empty() {
                    zh_list.join(" ； ")
                } else {
                    peek.senses
                        .first()
                        .map(|s| s.gloss.clone())
                        .unwrap_or_else(|| "無釋義資料".into())
                };

                (
                    peek.word.clone(),
                    format!("US: {}", peek.ipa_us.as_deref().unwrap_or("-")),
                    preview,
                    rgb(0xf6e05e),
                    true,
                )
            }
        };

        let jump_word = word_title.clone();
        let on_select = on_select_word.clone();

        graph_view = graph_view.child(
            div()
                .w(px(320.0))
                .p_3()
                .rounded_lg()
                .bg(rgba(0x1e1e26f2))
                .border_1()
                .border_color(if can_dive {
                    rgb(0x4a90e2)
                } else {
                    rgb(0x4a5568)
                })
                .shadow_xl()
                .absolute()
                .bottom_3()
                .right_4()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xffffff))
                                        .child(word_title.clone()),
                                )
                                .child(speak_btn("🔊", word_title, Accent::Us)),
                        )
                        .when(can_dive, |d| {
                            d.child(
                                div()
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_sm()
                                    .bg(rgb(0x2b4c7e))
                                    .hover(|s| s.bg(rgb(0x3182ce)))
                                    .text_xs()
                                    .text_color(rgb(0xffffff))
                                    .cursor_pointer()
                                    .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                        on_select(&jump_word, window, cx);
                                    })
                                    .child("深入探索 ➡"),
                            )
                        }),
                )
                .child(div().text_xs().text_color(rgb(0xa0aec0)).child(ipa_text))
                .child(div().text_sm().text_color(body_color).child(body_text)),
        );
    }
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
        }));

    main_area.child(graph_view).child(detail_view)
}

fn filter_pill(label: &'static str, bg_hex: u32, text_hex: u32) -> impl IntoElement {
    div()
        .px_2p5()
        .py(px(2.0))
        .rounded_full()
        .bg(rgb(bg_hex))
        .text_color(rgb(text_hex))
        .child(label)
}
