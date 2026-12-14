use crate::models::{DeckAction, DeckEditField, DeckSortColumn, DeckState, UiAction, VocabItem};
use crate::text_input::TextInput;
use crate::tts;
use gpui::{App, Entity, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

pub(super) fn render_table_header(
    deck: &DeckState,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    div()
        .w_full()
        .px(px(20.0))
        .py(px(8.0))
        .bg(rgb(0x202024))
        .border_b_1()
        .border_color(rgb(0x2e2e32))
        .flex()
        .items_center()
        .gap(px(10.0))
        .text_sm()
        .font_weight(gpui::FontWeight::BOLD)
        .text_color(rgb(0xa1a1aa))
        .child(sort_header(
            "單字",
            DeckSortColumn::Word,
            px(110.0),
            deck,
            on_action.clone(),
        ))
        .child(div().w(px(105.0)).child("音標（點擊發音）"))
        .child(sort_header(
            "詞性",
            DeckSortColumn::Pos,
            px(85.0),
            deck,
            on_action.clone(),
        ))
        .child(
            div()
                .flex_1()
                .min_w(px(180.0))
                .child("核心釋義（點擊切換 Sense）"),
        )
        .child(div().w(px(190.0)).child("自訂意義 / 助記筆記"))
        .child(div().w(px(140.0)).child("標籤"))
        .child(sort_header(
            "記憶狀態 / 下次複習",
            DeckSortColumn::NextReview,
            px(135.0),
            deck,
            on_action,
        ))
        .child(div().w(px(64.0)).flex().justify_end().child("操作"))
}

fn sort_header(
    title: &'static str,
    col: DeckSortColumn,
    width: gpui::Pixels,
    deck: &DeckState,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let active = deck.sort_col == col;
    let arrow = if active {
        if deck.sort_asc { " ↑" } else { " ↓" }
    } else {
        " ↕"
    };
    div()
        .id(SharedString::from(format!("sort-header-{:?}", col)))
        .w(width)
        .text_color(if active { rgb(0x60a5fa) } else { rgb(0xa1a1aa) })
        .cursor_pointer()
        .hover(|s| s.text_color(rgb(0xf4f4f5)))
        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
            on_action(UiAction::Deck(DeckAction::ToggleSort(col)), w, cx);
        })
        .child(format!("{}{}", title, arrow))
}

pub(super) fn render_table_row(
    idx: usize,
    item: &VocabItem,
    today: u32,
    is_editing: bool,
    edit_field: Option<DeckEditField>,
    input: Entity<TextInput>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let word = item.word.clone();
    let (status_text, status_color) = if item.next_review_day <= today {
        ("今天到期".to_string(), rgb(0xf87171))
    } else {
        let diff = item.next_review_day - today;
        if item.interval_days >= 21 {
            (format!("{} 天後（已掌握）", diff), rgb(0x4ade80))
        } else {
            (format!("{} 天後複習", diff), rgb(0x60a5fa))
        }
    };

    div()
        .w_full()
        .px(px(20.0))
        .py(px(10.0))
        .bg(if idx % 2 == 0 {
            rgb(0x161618)
        } else {
            rgb(0x1a1a1e)
        })
        .border_b_1()
        .border_color(rgb(0x27272a))
        .flex()
        .items_start()
        .gap(px(10.0))
        .hover(|s| s.bg(rgb(0x222227)))
        .child(
            div()
                .id(SharedString::from(format!("row-word-{}", word)))
                .w(px(110.0))
                .text_xl()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgb(0xf4f4f5))
                .cursor_pointer()
                .hover(|s| s.text_color(rgb(0x60a5fa)))
                .on_mouse_down(MouseButton::Left, {
                    let on_act = on_action.clone();
                    let w_str = word.clone();
                    move |_, w, cx| on_act(UiAction::InspectWordInDict(w_str.clone()), w, cx)
                })
                .child(word.clone()),
        )
        .child(
            div()
                .id(SharedString::from(format!("row-ipa-{}", word)))
                .w(px(105.0))
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .bg(rgb(0x252529))
                .text_base()
                .text_color(rgb(0xa1a1aa))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x323238)).text_color(rgb(0x93c5fd)))
                .on_mouse_down(MouseButton::Left, {
                    let w_str = word.clone();
                    move |_, _, _| tts::speak(&w_str, tts::Accent::Us)
                })
                .child(if item.phonetic.is_empty() {
                    "🔊 發音".into()
                } else {
                    format!("🔊 {}", item.phonetic)
                }),
        )
        .child(div().w(px(85.0)).flex().flex_wrap().gap(px(4.0)).children(
            item.pos_senses.iter().map(|(pos, _)| {
                div()
                    .px(px(5.0))
                    .py(px(1.0))
                    .rounded(px(4.0))
                    .bg(rgb(0x2e1065))
                    .text_sm()
                    .text_color(rgb(0xd8b4fe))
                    .child(pos.clone())
            }),
        ))
        .child(render_senses_cell(item, on_action.clone()))
        .child(render_custom_note_cell(
            item,
            is_editing,
            edit_field,
            input.clone(),
            on_action.clone(),
        ))
        .child(render_tags_cell(
            item,
            is_editing && edit_field == Some(DeckEditField::Tag),
            input,
            on_action.clone(),
        ))
        .child(
            div()
                .w(px(135.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_base()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(status_color)
                        .child(status_text),
                )
                .child(div().text_sm().text_color(rgb(0x71717a)).child(format!(
                    "複習 {} 次 · 間隔 {}d",
                    item.review_count, item.interval_days
                ))),
        )
        .child(
            div().w(px(64.0)).flex().justify_end().child(
                div()
                    .id(SharedString::from(format!("del-btn-{}", word)))
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(4.0))
                    .bg(rgb(0x27272a))
                    .text_sm()
                    .text_color(rgb(0xf87171))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x450a0a)))
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                        on_action(
                            UiAction::Deck(DeckAction::RequestRemoveWord(word.clone())),
                            w,
                            cx,
                        );
                    })
                    .child("🗑 刪除"),
            ),
        )
}
fn render_senses_cell(
    item: &VocabItem,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let word = item.word.clone();
    div()
        .flex_1()
        .min_w(px(180.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .when(item.pos_senses.is_empty(), |el| {
            el.child(
                div()
                    .text_base()
                    .text_color(rgb(0x71717a))
                    .child("（尚無離線釋義）"),
            )
        })
        .children(item.pos_senses.iter().map(|(pos, gloss)| {
            let w_str = word.clone();
            let p_str = pos.clone();
            let on_act = on_action.clone();
            div()
                .id(SharedString::from(format!(
                    "sense-cell-{}-{}",
                    w_str, p_str
                )))
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x2c2c32)))
                .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                    on_act(
                        UiAction::Deck(DeckAction::OpenSensePicker {
                            word: w_str.clone(),
                            pos: p_str.clone(),
                        }),
                        w,
                        cx,
                    );
                })
                .child(
                    div()
                        .text_base()
                        .text_color(rgb(0xe4e4e7))
                        .child(format!("{} {}", pos, gloss)),
                )
                .child(div().text_sm().text_color(rgb(0x71717a)).child("▾"))
        }))
}

fn render_custom_note_cell(
    item: &VocabItem,
    is_editing: bool,
    edit_field: Option<DeckEditField>,
    input: Entity<TextInput>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let word = item.word.clone();
    div()
        .w(px(190.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            if is_editing && edit_field == Some(DeckEditField::CustomMeaning) {
                div()
                    .w_full()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(rgb(0x27272a))
                    .border_1()
                    .border_color(rgb(0x3b82f6))
                    .child(input.clone())
                    .into_any_element()
            } else {
                let w_str = word.clone();
                let on_act = on_action.clone();
                div()
                    .id(SharedString::from(format!("edit-custom-{}", w_str)))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x27272a)))
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                        on_act(
                            UiAction::Deck(DeckAction::StartEditField {
                                word: w_str.clone(),
                                field: DeckEditField::CustomMeaning,
                            }),
                            w,
                            cx,
                        );
                    })
                    .child(match &item.custom_meaning {
                        Some(cm) => div()
                            .text_base()
                            .text_color(rgb(0xfbbf24))
                            .child(format!("★ {}", cm)),
                        None => div()
                            .text_sm()
                            .text_color(rgb(0x52525b))
                            .child("＋ 點擊自訂意義"),
                    })
                    .into_any_element()
            },
        )
        .child(if is_editing && edit_field == Some(DeckEditField::Note) {
            div()
                .w_full()
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .bg(rgb(0x27272a))
                .border_1()
                .border_color(rgb(0x10b981))
                .child(input)
                .into_any_element()
        } else {
            div()
                .id(SharedString::from(format!("edit-note-{}", word)))
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x27272a)))
                .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                    on_action(
                        UiAction::Deck(DeckAction::StartEditField {
                            word: word.clone(),
                            field: DeckEditField::Note,
                        }),
                        w,
                        cx,
                    );
                })
                .child(match &item.note {
                    Some(n) => div()
                        .text_sm()
                        .text_color(rgb(0x34d399))
                        .child(format!("📝 {}", n)),
                    None => div()
                        .text_sm()
                        .text_color(rgb(0x52525b))
                        .child("📝 新增筆記"),
                })
                .into_any_element()
        })
}

fn render_tags_cell(
    item: &VocabItem,
    is_editing_tag: bool,
    input: Entity<TextInput>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let word = item.word.clone();
    div()
        .w(px(140.0))
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(4.0))
        .children(item.tags.iter().map(|tag| {
            let w_str = word.clone();
            let t_str = tag.clone();
            let on_act = on_action.clone();
            div()
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .bg(rgb(0x1e3a5f))
                .flex()
                .items_center()
                .gap(px(4.0))
                .text_sm()
                .text_color(rgb(0x93c5fd))
                .child(format!("#{}", tag))
                .child(
                    div()
                        .id(SharedString::from(format!("rm-tag-{}-{}", w_str, t_str)))
                        .cursor_pointer()
                        .hover(|s| s.text_color(rgb(0xf87171)))
                        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                            on_act(
                                UiAction::Deck(DeckAction::RemoveTag {
                                    word: w_str.clone(),
                                    tag: t_str.clone(),
                                }),
                                w,
                                cx,
                            );
                        })
                        .child("✕"),
                )
        }))
        .child(if is_editing_tag {
            div()
                .w(px(110.0))
                .px(px(4.0))
                .py(px(1.0))
                .rounded(px(4.0))
                .bg(rgb(0x27272a))
                .border_1()
                .border_color(rgb(0x3b82f6))
                .child(input)
                .into_any_element()
        } else {
            div()
                .id(SharedString::from(format!("add-tag-btn-{}", word)))
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .bg(rgb(0x27272a))
                .text_sm()
                .text_color(rgb(0xa1a1aa))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x3f3f46)).text_color(rgb(0xffffff)))
                .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                    on_action(
                        UiAction::Deck(DeckAction::StartTagging(word.clone())),
                        w,
                        cx,
                    );
                })
                .child("＋")
                .into_any_element()
        })
}
