use crate::dict::pills::rel_pill;
use crate::models::UiAction;
use crate::tts::Accent;
use crate::ui::speak_btn;
use dict_protocol::SenseDetail;
use gpui::{App, Context, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

struct SentenceTooltipView;

impl Render for SentenceTooltipView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2p5()
            .py_1()
            .rounded_md()
            .bg(rgb(0x161b26))
            .border_1()
            .border_color(rgb(0x4a90e2))
            .shadow_md()
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(0x90cdf4))
            .child("🧩 點擊展開句子圖譜")
    }
}

struct SenseTooltipView;

impl Render for SenseTooltipView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2p5()
            .py_1()
            .rounded_md()
            .bg(rgb(0x161b26))
            .border_1()
            .border_color(rgb(0x4a90e2))
            .shadow_md()
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(0x90cdf4))
            .child("📖 點擊拆解詞義單字")
    }
}

pub(super) fn render_sense_card(
    i: usize,
    sense: &SenseDetail,
    narrow: bool,
    on_hover_word: Rc<dyn Fn(&Option<String>, &mut Window, &mut App)>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let is_zh = sense.lang_code.to_lowercase().starts_with("zh");

    let (badge_bg, badge_text) = if is_zh {
        (rgb(0x5c481c), rgb(0xf6e05e))
    } else {
        (rgb(0x2b4c7e), rgb(0x90cdf4))
    };

    let mut card_box = div()
        .flex_shrink_0()
        .when(narrow, |d| d.p_3())
        .when(!narrow, |d| d.p_4())
        .rounded_lg()
        .bg(rgb(0x25252b))
        .border_1()
        .border_color(if is_zh { rgb(0x5c5028) } else { rgb(0x36363e) })
        .flex()
        .flex_col()
        .gap_3()
        .child({
            let gloss_text_el = div()
                .id(SharedString::from(format!("sense-gloss-{}", i)))
                .min_w_0()
                .when(!narrow, |d| d.flex_1().truncate().px_2())
                .when(narrow, |d| d.w_full())
                .py_1()
                .rounded_md()
                .text_size(px(18.0))
                .line_height(px(26.0))
                .text_color(if is_zh { rgb(0xfefcbf) } else { rgb(0xf2f2f5) })
                .child(format!("{}. {}", i + 1, sense.gloss));

            let interactive_gloss = if !is_zh {
                let sid = sense.sense_id;
                let g_text = sense.gloss.clone();
                let act_sense = on_action.clone();

                gloss_text_el
                    .hover(|s| s.bg(rgb(0x2c2f3a)))
                    .cursor_pointer()
                    .tooltip(|_window, cx| cx.new(|_| SenseTooltipView).into())
                    .on_click(move |_e, win, cx| {
                        act_sense(
                            UiAction::ExpandSense {
                                sense_id: sid,
                                text: g_text.clone(),
                            },
                            win,
                            cx,
                        );
                    })
                    .into_any_element()
            } else {
                gloss_text_el.into_any_element()
            };

            let mut gloss = Some(interactive_gloss);
            let row = div()
                .w_full()
                .pr_2()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex_shrink_0()
                        .px_2()
                        .py(px(2.0))
                        .rounded_sm()
                        .bg(badge_bg)
                        .text_size(px(14.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(badge_text)
                        .child(format!("{} | {}", sense.pos, sense.lang_code)),
                )
                .when(!narrow, |d| d.children(gloss.take()))
                .child(
                    div()
                        .flex_shrink_0()
                        .on_mouse_down(MouseButton::Left, |_e, _win, cx| {
                            cx.stop_propagation();
                        })
                        .child(speak_btn("🔊", sense.gloss.clone(), Accent::Us)),
                );
            div().flex().flex_col().gap_1().child(row).children(gloss)
        });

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
                            SharedString::from(format!("sense-{}-{}-{}", i, rel_idx, target)),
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

    for (ex_idx, ex) in sense.examples.iter().enumerate() {
        let s_id = ex.sent_id;
        let s_text = ex.text.clone();
        let act_expand = on_action.clone();

        card_box = card_box.child(
            div()
                .id(SharedString::from(format!("ex-click-{}-{}", i, ex_idx)))
                .pl_3()
                .pr_2()
                .py_1p5()
                .rounded_r_md()
                .border_l_2()
                .border_color(rgb(0x4a90e2))
                .hover(|s| s.bg(rgb(0x2c2f3a)).border_color(rgb(0x63b3ed)))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .tooltip(|_window, cx| cx.new(|_| SentenceTooltipView).into())
                .on_click(move |_e, win, cx| {
                    act_expand(
                        UiAction::ExpandSentence {
                            sent_id: s_id,
                            text: s_text.clone(),
                        },
                        win,
                        cx,
                    );
                })
                .child(
                    div()
                        .flex_1()
                        .text_size(px(16.0))
                        .line_height(px(24.0))
                        .text_color(rgb(0xe2e2ec))
                        .child(format!("💬 \"{}\"", ex.text)),
                )
                .child(
                    div()
                        .on_mouse_down(MouseButton::Left, |_e, _win, cx| {
                            cx.stop_propagation();
                        })
                        .child(speak_btn("🔊", ex.text.clone(), Accent::Us)),
                ),
        );
    }

    card_box
}
