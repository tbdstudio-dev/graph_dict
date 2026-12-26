use crate::models::{DeckAction, UiAction, VocabItem};
use crate::text_input::TextInput;
use crate::tts::Accent;
use crate::ui::speak_btn;
use dict_protocol::WordCard;
use gpui::{App, Entity, FontWeight, MouseButton, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

pub(super) fn render_header(
    card: &WordCard,
    vocab_item: Option<&VocabItem>,
    all_tags: &[String],
    is_tagging_this: bool,
    tag_input: Entity<TextInput>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let zh_summary: Vec<&str> = card
        .senses
        .iter()
        .filter(|s| s.lang_code.to_lowercase().starts_with("zh"))
        .map(|s| s.gloss.as_str())
        .collect();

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
                    .child(format!("#{} 🆇", tag)),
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
        .flex_shrink_0()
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
                        .max_w_full()
                        .min_w_0()
                        .text_size(px(16.0))
                        .line_height(px(23.))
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

    header_block
}
