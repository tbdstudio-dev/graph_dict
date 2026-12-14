use crate::models::{DeckAction, UiAction, VocabItem, VocabPopup};
use gpui::{App, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

pub fn render_vocab_popup(
    popup: &VocabPopup,
    item: Option<&VocabItem>,
    all_tags: &[String],
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let close_act = on_action.clone();
    div()
        .id("vocab-popup-backdrop")
        .absolute()
        .inset_0()
        .bg(gpui::rgba(0x000000aa))
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
            close_act(UiAction::Deck(DeckAction::ClosePopup), w, cx);
        })
        .child(match popup {
            VocabPopup::QuickTag(word) => render_quick_tag_card(word, item, all_tags, on_action),
            VocabPopup::ConfirmRemove(word) => render_confirm_remove_card(word, on_action),
            VocabPopup::SensePicker {
                word,
                pos,
                candidates,
                is_loading,
            } => render_sense_picker_card(word, pos, candidates, *is_loading, on_action),
        })
}

fn render_quick_tag_card(
    word: &str,
    item: Option<&VocabItem>,
    all_tags: &[String],
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> gpui::AnyElement {
    let w_str = word.to_string();
    let current_tags = item.map(|i| i.tags.clone()).unwrap_or_default();

    div()
        .w(px(360.0))
        .p(px(20.0))
        .rounded(px(10.0))
        .bg(rgb(0x1f1f23))
        .border_1()
        .border_color(rgb(0x3f3f46))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgb(0xf4f4f5))
                        .child(format!("✅ 已加入「{}」", w_str)),
                )
                .child(
                    div()
                        .id("close-quick-tag")
                        .px(px(6.0))
                        .text_size(px(13.0))
                        .text_color(rgb(0xa1a1aa))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, {
                            let on_act = on_action.clone();
                            move |_, w, cx| on_act(UiAction::Deck(DeckAction::ClosePopup), w, cx)
                        })
                        .child("✕"),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .children(all_tags.iter().map(|tag| {
                    let has_tag = current_tags.contains(tag);
                    let w_clone = w_str.clone();
                    let t_clone = tag.clone();
                    let on_act = on_action.clone();
                    div()
                        .id(SharedString::from(format!("popup-tag-{}", tag)))
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .bg(if has_tag {
                            rgb(0x2563eb)
                        } else {
                            rgb(0x27272a)
                        })
                        .text_size(px(12.0))
                        .text_color(rgb(0xf4f4f5))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                            let act = if has_tag {
                                DeckAction::RemoveTag {
                                    word: w_clone.clone(),
                                    tag: t_clone.clone(),
                                }
                            } else {
                                DeckAction::AddTag {
                                    word: w_clone.clone(),
                                    tag: t_clone.clone(),
                                }
                            };
                            on_act(UiAction::Deck(act), w, cx);
                        })
                        .child(format!("#{}", tag))
                }))
                .child(
                    div()
                        .id("popup-new-tag-btn")
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .bg(rgb(0x27272a))
                        .border_1()
                        .border_color(rgb(0x3f3f46))
                        .text_size(px(12.0))
                        .text_color(rgb(0x93c5fd))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                            on_action(
                                UiAction::Deck(DeckAction::StartTagging(w_str.clone())),
                                w,
                                cx,
                            );
                        })
                        .child("＋ 新增標籤"),
                ),
        )
        .into_any_element()
}

fn render_confirm_remove_card(
    word: &str,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> gpui::AnyElement {
    let w_str = word.to_string();
    div()
        .w(px(340.0))
        .p(px(20.0))
        .rounded(px(10.0))
        .bg(rgb(0x1f1f23))
        .border_1()
        .border_color(rgb(0x3f3f46))
        .flex()
        .flex_col()
        .gap(px(16.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .text_size(px(14.0))
                .text_color(rgb(0xf4f4f5))
                .child(format!("確定要將「{}」從單字本移除嗎？", w_str)),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.0))
                .child(
                    div()
                        .id("cancel-rm-vocab")
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(rgb(0x27272a))
                        .text_size(px(12.0))
                        .text_color(rgb(0xd4d4d8))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, {
                            let on_act = on_action.clone();
                            move |_, w, cx| on_act(UiAction::Deck(DeckAction::ClosePopup), w, cx)
                        })
                        .child("取消"),
                )
                .child(
                    div()
                        .id("confirm-rm-vocab")
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(rgb(0xdc2626))
                        .text_size(px(12.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgb(0xffffff))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                            on_action(
                                UiAction::Deck(DeckAction::ConfirmRemoveWord(w_str.clone())),
                                w,
                                cx,
                            );
                        })
                        .child("確認移除"),
                ),
        )
        .into_any_element()
}

fn render_sense_picker_card(
    word: &str,
    pos: &str,
    candidates: &[(String, String)],
    is_loading: bool,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> gpui::AnyElement {
    let w_str = word.to_string();
    let p_str = pos.to_string();
    div()
        .w(px(420.0))
        .max_h(px(360.0))
        .p(px(18.0))
        .rounded(px(10.0))
        .bg(rgb(0x1f1f23))
        .border_1()
        .border_color(rgb(0x3f3f46))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgb(0xf4f4f5))
                        .child(format!("選擇「{}」({}) 的核心釋義", w_str, p_str)),
                )
                .child(
                    div()
                        .id("close-sense-picker")
                        .px(px(6.0))
                        .text_size(px(12.0))
                        .text_color(rgb(0xa1a1aa))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, {
                            let on_act = on_action.clone();
                            move |_, w, cx| on_act(UiAction::Deck(DeckAction::ClosePopup), w, cx)
                        })
                        .child("✕"),
                ),
        )
        .when(is_loading, |el| {
            el.child(
                div()
                    .py(px(20.0))
                    .text_size(px(13.0))
                    .text_color(rgb(0xa1a1aa))
                    .child("⏳ 正在向伺服器讀取候選釋義..."),
            )
        })
        .when(!is_loading && candidates.is_empty(), |el| {
            el.child(
                div()
                    .py(px(16.0))
                    .text_size(px(13.0))
                    .text_color(rgb(0x71717a))
                    .child("找不到此詞性的其他釋義（請確認網路連線）"),
            )
        })
        .when(!is_loading && !candidates.is_empty(), |el| {
            el.child(
                div()
                    .id("sense-candidates-scroll")
                    .max_h(px(260.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .children(candidates.iter().enumerate().map(|(i, (lang, gloss))| {
                        let w_clone = w_str.clone();
                        let p_clone = p_str.clone();
                        let g_clone = gloss.clone();
                        let on_act = on_action.clone();
                        let is_zh = lang.to_lowercase().starts_with("zh");

                        div()
                            .id(SharedString::from(format!("pick-sense-{}", i)))
                            .p(px(8.0))
                            .rounded(px(6.0))
                            .bg(rgb(0x27272a))
                            .flex()
                            .items_start()
                            .gap(px(8.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x3f3f46)))
                            .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                                on_act(
                                    UiAction::Deck(DeckAction::SelectPosSense {
                                        word: w_clone.clone(),
                                        pos: p_clone.clone(),
                                        gloss: g_clone.clone(),
                                    }),
                                    w,
                                    cx,
                                );
                            })
                            .child(
                                div()
                                    .px(px(5.0))
                                    .py(px(1.0))
                                    .rounded(px(4.0))
                                    .bg(if is_zh { rgb(0x1e3a8a) } else { rgb(0x3f3f46) })
                                    .text_size(px(10.0))
                                    .text_color(rgb(0xe4e4e7))
                                    .child(lang.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(12.0))
                                    .text_color(rgb(0xf4f4f5))
                                    .child(gloss.clone()),
                            )
                    })),
            )
        })
        .into_any_element()
}
