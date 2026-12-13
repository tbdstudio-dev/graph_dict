use super::pills::rel_pill;
use crate::models::{DeckAction, UiAction, VocabItem, WordCardData};
use crate::text_input::TextInput;
use crate::tts::Accent;
use crate::ui::speak_btn;
use gpui::{App, Entity, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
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

#[allow(clippy::too_many_arguments)]
pub(super) fn render_vocabulary(
    card: &WordCardData,
    vocab_item: Option<&VocabItem>,
    all_tags: &[String],
    is_tagging_this: bool,
    tag_input: Entity<TextInput>,
    _on_select_word: Rc<dyn Fn(&String, &mut Window, &mut App)>,
    on_hover_word: Rc<dyn Fn(&Option<String>, &mut Window, &mut App)>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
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

    let is_saved = vocab_item.is_some();
    let word_toggle = card.word.clone();
    let act_toggle = on_action.clone();

    let mut vocab_controls = div().flex().flex_wrap().items_center().gap_2().child(
        div()
            .px_3()
            .py(px(3.0))
            .rounded_md()
            .bg(if is_saved {
                rgb(0x5c481c)
            } else {
                rgb(0x28282e)
            })
            .hover(|s| {
                if is_saved {
                    s.bg(rgb(0x745a22))
                } else {
                    s.bg(rgb(0x3a3a44))
                }
            })
            .border_1()
            .border_color(if is_saved {
                rgb(0xf6e05e)
            } else {
                rgb(0x4a5568)
            })
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .text_color(if is_saved {
                rgb(0xf6e05e)
            } else {
                rgb(0xe2e2ec)
            })
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                act_toggle(
                    UiAction::Deck(DeckAction::ToggleWord(word_toggle.clone())),
                    win,
                    cx,
                );
            })
            .child(if is_saved {
                "★ 已在單字本"
            } else {
                "☆ 加入單字本"
            }),
    );

    if let Some(item) = vocab_item {
        for tag in &item.tags {
            let w = card.word.clone();
            let t = tag.clone();
            let act_rm = on_action.clone();
            vocab_controls = vocab_controls.child(
                div()
                    .px_2p5()
                    .py(px(2.0))
                    .rounded_full()
                    .bg(rgb(0x1c3329))
                    .hover(|s| s.bg(rgb(0x522b32)).border_color(rgb(0xfc8181)))
                    .border_1()
                    .border_color(rgb(0x2f6b50))
                    .text_xs()
                    .text_color(rgb(0x68d391))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                        act_rm(
                            UiAction::Deck(DeckAction::RemoveTag {
                                word: w.clone(),
                                tag: t.clone(),
                            }),
                            win,
                            cx,
                        );
                    })
                    .child(format!("#{} ✕", tag)),
            );
        }
        if is_tagging_this {
            let act_cancel = on_action.clone();
            vocab_controls = vocab_controls
                .child(div().w(px(150.0)).child(tag_input))
                .child(
                    div()
                        .px_2()
                        .py(px(3.0))
                        .rounded_sm()
                        .bg(rgb(0x28282e))
                        .hover(|s| s.bg(rgb(0x3a3a44)))
                        .text_xs()
                        .text_color(rgb(0xa0aec0))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                            act_cancel(UiAction::Deck(DeckAction::CancelTagging), win, cx);
                        })
                        .child("取消"),
                );
        } else {
            let w_tag = card.word.clone();
            let act_start_tag = on_action.clone();
            vocab_controls = vocab_controls.child(
                div()
                    .px_2()
                    .py(px(2.0))
                    .rounded_full()
                    .bg(rgb(0x22222a))
                    .hover(|s| s.bg(rgb(0x3182ce)).text_color(rgb(0xffffff)))
                    .border_1()
                    .border_color(rgb(0x3a3a48))
                    .text_xs()
                    .text_color(rgb(0x90cdf4))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                        act_start_tag(
                            UiAction::Deck(DeckAction::StartTagging(w_tag.clone())),
                            win,
                            cx,
                        );
                    })
                    .child("＋ 標籤"),
            );
        }
    }

    let mut header_block = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_wrap()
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
        )
        .child(vocab_controls);

    if is_tagging_this && let Some(item) = vocab_item {
        let suggestions: Vec<&String> =
            all_tags.iter().filter(|t| !item.tags.contains(t)).collect();

        if !suggestions.is_empty() {
            header_block = header_block.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .text_xs()
                    .child(div().text_color(rgb(0x9a9aa6)).child("快速套用現有標籤："))
                    .children(suggestions.into_iter().map(|tag| {
                        let w = card.word.clone();
                        let t = tag.clone();
                        let act_add = on_action.clone();
                        div()
                            .px_2()
                            .py(px(2.0))
                            .rounded_full()
                            .bg(rgb(0x1c2e42))
                            .hover(|s| s.bg(rgb(0x2b4c7e)).text_color(rgb(0xffffff)))
                            .border_1()
                            .border_color(rgb(0x3b638f))
                            .text_color(rgb(0x90cdf4))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                                act_add(
                                    UiAction::Deck(DeckAction::AddTag {
                                        word: w.clone(),
                                        tag: t.clone(),
                                    }),
                                    win,
                                    cx,
                                );
                            })
                            .child(format!("＋ #{}", tag))
                    })),
            );
        }
    }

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

            // 整句可點擊展開解析（滑鼠停留時，直接在游標旁邊浮出 Tooltip 小標籤）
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
                        // 👇 就是這幾行！會在滑鼠游標旁邊自動浮出懸浮標籤
                        .tooltip(|_window, cx| cx.new(|_| SentenceTooltipView).into())
                        .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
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
                        // 朗讀按鈕（攔截點擊冒泡，避免點喇叭時觸發整句展開）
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
        }))
}
