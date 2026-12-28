use crate::models::{DeckAction, DeckEditField, UiAction, VocabItem, VocabPopup, VocabToast};
use gpui::{App, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

pub fn render_vocab_toast(
    toast: &VocabToast,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let w_tag = toast.word.clone();
    let w_undo = toast.word.clone();
    let act_tag = on_action.clone();
    let act_undo = on_action.clone();
    let act_close = on_action;

    div()
        .id("vocab-added-toast")
        .absolute()
        .bottom(px(20.0))
        .right(px(20.0))
        .px(px(14.0))
        .py(px(10.0))
        .rounded(px(10.0))
        .bg(rgb(0x1f1f23))
        .border_1()
        .border_color(rgb(0x3f3f46))
        .shadow_lg()
        .flex()
        .items_center()
        .gap(px(10.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgb(0xf4f4f5))
                .child(format!("✅ 已加入「{}」", toast.word)),
        )
        .child(
            div()
                .id("toast-quick-tag")
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(6.0))
                .bg(rgb(0x1e3a5f))
                .hover(|s| s.bg(rgb(0x2563eb)).text_color(rgb(0xffffff)))
                .border_1()
                .border_color(rgb(0x3b82f6))
                .text_size(px(12.0))
                .text_color(rgb(0x93c5fd))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                    act_tag(UiAction::Deck(DeckAction::OpenQuickTag(w_tag.clone())), w, cx);
                })
                .child("＋ 標籤"),
        )
        .child(
            div()
                .id("toast-undo-add")
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(6.0))
                .bg(rgb(0x27272a))
                .hover(|s| s.bg(rgb(0x3f3f46)).text_color(rgb(0xffffff)))
                .text_size(px(12.0))
                .text_color(rgb(0xd4d4d8))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                    act_undo(
                        UiAction::Deck(DeckAction::ConfirmRemoveWord(w_undo.clone())),
                        w,
                        cx,
                    );
                })
                .child("復原"),
        )
        .child(
            div()
                .id("toast-dismiss")
                .px(px(4.0))
                .text_size(px(12.0))
                .text_color(rgb(0x71717a))
                .hover(|s| s.text_color(rgb(0xe4e4e7)))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                    act_close(UiAction::Deck(DeckAction::DismissToast), w, cx);
                })
                .child("✕"),
        )
}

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
        .p_3()
        .bg(gpui::rgba(0x000000aa))
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
            close_act(UiAction::Deck(DeckAction::ClosePopup), w, cx);
        })
        .child(match popup {
            VocabPopup::QuickTag(word) => render_quick_tag_card(word, item, all_tags, on_action),
            VocabPopup::ConfirmRemove(word) => render_confirm_card(word, None, on_action),
            VocabPopup::Reviews(word) => match item {
                Some(item) => render_confirm_card(word, Some(item), on_action),
                None => div().child("此單字已移除").into_any_element(),
            },
            VocabPopup::SensePicker {
                word,
                candidates,
                is_loading,
            } => render_sense_picker_card(word, candidates, *is_loading, on_action),
            VocabPopup::SensePosPicker {
                word,
                sense_id,
                dict_pos,
                is_loading,
            } => render_sense_pos_picker_card(word, sense_id, dict_pos, *is_loading, on_action),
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
        .max_w_full()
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
                        .child("X"),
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

fn render_confirm_card(
    word: &str,
    reviews: Option<&VocabItem>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> gpui::AnyElement {
    let w_str = word.to_string();
    let resetting = reviews.is_some();
    div()
        .w(px(340.0))
        .max_w_full()
        .p(px(20.0))
        .rounded(px(10.0))
        .bg(rgb(0x1f1f23))
        .border_1()
        .border_color(rgb(0x3f3f46))
        .flex()
        .flex_col()
        .gap(px(16.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().text_size(px(14.0)).text_color(rgb(0xf4f4f5)).child(
            if let Some(item) = reviews {
                use crate::models::review_date;
                let mut days = item.review_days.clone();
                if let Some(day) = item.last_review_day() {
                    days.insert(day);
                }
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(format!("{} · 累計複習 {} 次", word, item.review_count))
                    .child(format!(
                        "下次 {} · 費氏第 {} 階",
                        review_date(item.due_day()),
                        item.stage()
                    ))
                    .child(
                        div()
                            .text_color(rgb(0x93c5fd))
                            .child("複習日期（UTC，由新到舊）"),
                    )
                    .child(
                        div()
                            .id("review-days")
                            .max_h(px(180.0))
                            .overflow_y_scroll()
                            .when(days.is_empty(), |el| el.child("尚無複習日期"))
                            .children(days.iter().rev().map(|day| div().child(review_date(*day)))),
                    )
                    .when(days.len() < item.review_count as usize, |el| {
                        el.child("同日只列一次，舊紀錄可能缺少日期。")
                    })
                    .child(format!("準時期限（含當日）：{}", review_date(item.grace_until())))
                    .child(format!("費氏間隔為 {} 天。寬限天數為下一階間隔的三分之一，無條件捨去。期限內答對正常升階，超過期限只退一階，最低第一階。", crate::models::FIB_DAYS
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join("、")))
                    .child("重設後今天即可重新練習，間隔從 1 天開始。保留累計次數、紀錄與筆記。")
            } else {
                div().child(format!("確定要將「{}」從單字本移除嗎？", w_str))
            },
        ))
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
                                UiAction::Deck(if resetting {
                                    DeckAction::ResetSchedule(w_str.clone())
                                } else {
                                    DeckAction::ConfirmRemoveWord(w_str.clone())
                                }),
                                w,
                                cx,
                            );
                        })
                        .child(if resetting {
                            "確認重設排程"
                        } else {
                            "確認移除"
                        }),
                ),
        )
        .into_any_element()
}
fn render_sense_picker_card(
    word: &str,
    candidates: &[(String, String, String)],
    is_loading: bool,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> gpui::AnyElement {
    let w_str = word.to_string();
    let w_custom = w_str.clone();
    let act_custom = on_action.clone();

    div()
        .w(px(460.0))
        .max_w_full()
        .max_h(px(420.0))
        .p(px(18.0))
        .rounded(px(10.0))
        .bg(rgb(0x1f1f23))
        .border_1()
        .border_color(rgb(0x3f3f46))
        .flex()
        .flex_col()
        .gap(px(12.0))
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
                        .child(format!("新增「{}」的核心解釋", w_str)),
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
        .child(
            div()
                .id("btn-custom-sense-input")
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(6.0))
                .bg(rgb(0x1e293b))
                .border_1()
                .border_color(rgb(0x3b82f6))
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x273549)))
                .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                    act_custom(
                        UiAction::Deck(DeckAction::StartEditField {
                            word: w_custom.clone(),
                            field: DeckEditField::NewSense,
                        }),
                        w,
                        cx,
                    );
                })
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgb(0x93c5fd))
                        .child("✍️ 手打自訂解釋"),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(rgb(0x60a5fa))
                        .child("輸入 →"),
                ),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(rgb(0x71717a))
                .child("或從字典釋義中挑選加入："),
        )
        .when(is_loading, |el| {
            el.child(
                div()
                    .py(px(20.0))
                    .text_size(px(13.0))
                    .text_color(rgb(0xa1a1aa))
                    .child("⏳ 正在向伺服器讀取字典釋義..."),
            )
        })
        .when(!is_loading && candidates.is_empty(), |el| {
            el.child(
                div()
                    .py(px(12.0))
                    .text_size(px(12.0))
                    .text_color(rgb(0x71717a))
                    .child("字典無更多釋義，請直接點擊上方按鈕手打輸入"),
            )
        })
        .when(!is_loading && !candidates.is_empty(), |el| {
            el.child(
                div()
                    .id("sense-candidates-scroll")
                    .max_h(px(240.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .children(
                        candidates
                            .iter()
                            .enumerate()
                            .map(|(i, (pos, lang, gloss))| {
                                let w_clone = w_str.clone();
                                let p_clone = pos.clone();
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
                                            UiAction::Deck(DeckAction::AddSense {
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
                                            .bg(rgb(0x2e1065))
                                            .text_size(px(10.0))
                                            .text_color(rgb(0xd8b4fe))
                                            .child(pos.clone()),
                                    )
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
                            }),
                    ),
            )
        })
        .into_any_element()
}

fn render_sense_pos_picker_card(
    word: &str,
    sense_id: &str,
    dict_pos: &[String],
    is_loading: bool,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> gpui::AnyElement {
    let w_str = word.to_string();
    let sid_str = sense_id.to_string();

    div()
        .w(px(320.0))
        .max_w_full()
        .p(px(18.0))
        .rounded(px(10.0))
        .bg(rgb(0x1f1f23))
        .border_1()
        .border_color(rgb(0x3f3f46))
        .flex()
        .flex_col()
        .gap(px(12.0))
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
                        .child(format!("選擇「{}」的詞性", w_str)),
                )
                .child(
                    div()
                        .id("close-pos-picker")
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
                    .py(px(12.0))
                    .text_size(px(12.0))
                    .text_color(rgb(0xa1a1aa))
                    .child("⏳ 正在讀取字典詞性..."),
            )
        })
        .when(!is_loading, |el| {
            el.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .children(dict_pos.iter().map(|pos| {
                        let w_c = w_str.clone();
                        let sid_c = sid_str.clone();
                        let p_c = pos.clone();
                        let act = on_action.clone();

                        div()
                            .id(SharedString::from(format!("pick-pos-{}", pos)))
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(rgb(0x2e1065))
                            .border_1()
                            .border_color(rgb(0x6d28d9))
                            .text_size(px(13.0))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(0xe9d5ff))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x4c1d95)).text_color(rgb(0xffffff)))
                            .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                                act(
                                    UiAction::Deck(DeckAction::SetSensePos {
                                        word: w_c.clone(),
                                        sense_id: sid_c.clone(),
                                        pos: p_c.clone(),
                                    }),
                                    w,
                                    cx,
                                );
                            })
                            .child(pos.clone())
                    })),
            )
        })
        .into_any_element()
}
