use super::components::{rel_pill, speak_btn};
use crate::models::{PeekState, WordCardData};
use crate::tts::Accent;
use gpui::{
    App, Bounds, FontWeight, MouseButton, PathBuilder, Pixels, SharedString, Window, canvas, div,
    point, prelude::*, px, rgb, rgba,
};
use std::collections::HashSet;
use std::rc::Rc;

pub(super) fn render_graph_panel<F, H>(
    card: &WordCardData,
    peek_state: Option<&PeekState>,
    on_select_word: Rc<F>,
    on_hover_word: Rc<H>,
) -> impl IntoElement
where
    F: Fn(&String, &mut Window, &mut App) + 'static,
    H: Fn(&Option<String>, &mut Window, &mut App) + 'static,
{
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

    graph_view
}
