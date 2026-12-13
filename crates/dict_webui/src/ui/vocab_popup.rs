use crate::models::{DeckAction, UiAction, VocabItem, VocabPopup};
use gpui::{App, FontWeight, MouseButton, Window, div, prelude::*, px, rgb, rgba};
use std::rc::Rc;

pub fn render_vocab_popup(
    popup: &VocabPopup,
    vocab_item: Option<&VocabItem>,
    all_tags: &[String],
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    match popup {
        // 1. 加入成功後的快速貼標籤浮動氣泡（左下角靠近歷史欄，不遮擋主畫面）
        VocabPopup::QuickTag(word) => {
            let current_tags = vocab_item.map(|v| v.tags.as_slice()).unwrap_or(&[]);
            let act_close = on_action.clone();

            div()
                .w(px(300.0))
                .p_4()
                .rounded_xl()
                .bg(rgba(0x1e1e26fa))
                .border_1()
                .border_color(rgb(0xf6e05e))
                .shadow_2xl()
                .absolute()
                .bottom_4()
                .left(px(256.0))
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xf6e05e))
                                .child(format!("★ 已將「{}」加入單字本", word)),
                        )
                        .child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded_sm()
                                .bg(rgb(0x28282e))
                                .hover(|s| s.bg(rgb(0x3a3a44)))
                                .text_xs()
                                .text_color(rgb(0xd0d0dc))
                                .cursor_pointer()
                                .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                                    act_close(UiAction::Deck(DeckAction::ClosePopup), win, cx);
                                })
                                .child("完成"),
                        ),
                )
                .child(if all_tags.is_empty() {
                    div()
                        .text_xs()
                        .text_color(rgb(0x9a9aa6))
                        .child("提示：可到「單字本」或單字標題旁為它新增標籤")
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0xa0aec0))
                                .child("順手選擇標籤群組（可多選）："),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1p5()
                                .children(all_tags.iter().map(|tag| {
                                    let is_selected = current_tags.contains(tag);
                                    let w = word.clone();
                                    let t = tag.clone();
                                    let act_toggle_tag = on_action.clone();

                                    div()
                                        .px_2p5()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(if is_selected {
                                            rgb(0x1c3329)
                                        } else {
                                            rgb(0x252530)
                                        })
                                        .border_1()
                                        .border_color(if is_selected {
                                            rgb(0x68d391)
                                        } else {
                                            rgb(0x3a3a48)
                                        })
                                        .text_xs()
                                        .text_color(if is_selected {
                                            rgb(0x68d391)
                                        } else {
                                            rgb(0xd0d0dc)
                                        })
                                        .cursor_pointer()
                                        .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                                            let act = if is_selected {
                                                DeckAction::RemoveTag {
                                                    word: w.clone(),
                                                    tag: t.clone(),
                                                }
                                            } else {
                                                DeckAction::AddTag {
                                                    word: w.clone(),
                                                    tag: t.clone(),
                                                }
                                            };
                                            act_toggle_tag(UiAction::Deck(act), win, cx);
                                        })
                                        .child(format!(
                                            "{} #{}",
                                            if is_selected { "✓" } else { "＋" },
                                            tag
                                        ))
                                })),
                        )
                        .into_any_element()
                })
                .into_any_element()
        }

        // 2. 取消收藏時的確認對話框（全螢幕半透明遮罩 + 中央確認視窗）
        VocabPopup::ConfirmRemove(word) => {
            let act_cancel = on_action.clone();
            let act_confirm = on_action.clone();
            let w_confirm = word.clone();

            div()
                .size_full()
                .absolute()
                .top_0()
                .left_0()
                .bg(rgba(0x00000099))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(360.0))
                        .p_5()
                        .rounded_xl()
                        .bg(rgb(0x1e1e26))
                        .border_1()
                        .border_color(rgb(0xfc8181))
                        .shadow_2xl()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xffffff))
                                .child(format!("確定要將「{}」移出單字本？", word)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0xa0aec0))
                                .child("移出後，這個單字的標籤與記憶複習進度將會一併清除。"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_2()
                                .child(
                                    div()
                                        .px_3()
                                        .py_1p5()
                                        .rounded_md()
                                        .bg(rgb(0x28282e))
                                        .hover(|s| s.bg(rgb(0x3a3a44)))
                                        .text_xs()
                                        .text_color(rgb(0xd0d0dc))
                                        .cursor_pointer()
                                        .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                                            act_cancel(
                                                UiAction::Deck(DeckAction::ClosePopup),
                                                win,
                                                cx,
                                            );
                                        })
                                        .child("保留單字"),
                                )
                                .child(
                                    div()
                                        .px_3()
                                        .py_1p5()
                                        .rounded_md()
                                        .bg(rgb(0xc53030))
                                        .hover(|s| s.bg(rgb(0xe53e3e)))
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xffffff))
                                        .cursor_pointer()
                                        .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                                            act_confirm(
                                                UiAction::Deck(DeckAction::ConfirmRemoveWord(
                                                    w_confirm.clone(),
                                                )),
                                                win,
                                                cx,
                                            );
                                        })
                                        .child("確定移出"),
                                ),
                        ),
                )
                .into_any_element()
        }
    }
}
