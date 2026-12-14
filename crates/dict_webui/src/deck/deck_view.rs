use super::table_row::{render_table_header, render_table_row};
use crate::models::{DeckAction, DeckFilter, DeckSortColumn, DeckState, UiAction, VocabItem};
use crate::text_input::TextInput;
use gpui::{App, Entity, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

pub(super) fn render(
    vocab_book: &HashMap<String, VocabItem>,
    deck: &DeckState,
    today: u32,
    inline_input: Entity<TextInput>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let mut all_tags = BTreeSet::new();
    let mut due_count = 0usize;
    let mut untagged_count = 0usize;

    for item in vocab_book.values() {
        if item.next_review_day <= today {
            due_count += 1;
        }
        if item.tags.is_empty() {
            untagged_count += 1;
        }
        for t in &item.tags {
            all_tags.insert(t.clone());
        }
    }

    let mut filtered: Vec<&VocabItem> = vocab_book
        .values()
        .filter(|item| match &deck.filter {
            DeckFilter::DueToday => item.next_review_day <= today,
            DeckFilter::All => true,
            DeckFilter::Untagged => item.tags.is_empty(),
            DeckFilter::Tag(t) => item.tags.contains(t),
        })
        .collect();

    filtered.sort_by(|a, b| {
        let ord = match deck.sort_col {
            DeckSortColumn::NextReview => a
                .next_review_day
                .cmp(&b.next_review_day)
                .then_with(|| a.word.cmp(&b.word)),
            DeckSortColumn::Word => a.word.to_lowercase().cmp(&b.word.to_lowercase()),
            DeckSortColumn::Pos => {
                let pa = a.pos_senses.first().map(|(p, _)| p.as_str()).unwrap_or("~");
                let pb = b.pos_senses.first().map(|(p, _)| p.as_str()).unwrap_or("~");
                pa.cmp(pb).then_with(|| a.word.cmp(&b.word))
            }
            DeckSortColumn::AddedDay => a.added_day.cmp(&b.added_day),
        };
        if deck.sort_asc { ord } else { ord.reverse() }
    });

    div()
        .flex_1()
        .size_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(rgb(0x161618))
        .child(render_toolbar(
            vocab_book.len(),
            due_count,
            untagged_count,
            &all_tags,
            &deck.filter,
            on_action.clone(),
        ))
        .child(render_table_header(deck, on_action.clone()))
        .child(
            div()
                .flex_1()
                .w_full()
                .id("deck-table-scroll")
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .when(filtered.is_empty(), |el| {
                    el.child(render_empty_state(on_action.clone()))
                })
                .children(filtered.into_iter().enumerate().map(|(idx, item)| {
                    render_table_row(
                        idx,
                        item,
                        today,
                        deck.tagging_word.as_deref() == Some(item.word.as_str()),
                        deck.editing_field,
                        inline_input.clone(),
                        on_action.clone(),
                    )
                })),
        )
}

fn render_empty_state(on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>) -> impl IntoElement {
    div()
        .w_full()
        .py(px(48.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.0))
        .text_color(rgb(0x71717a))
        .child(div().text_size(px(14.0)).child("目前篩選條件下沒有單字"))
        .child(
            div()
                .id("empty-load-demo")
                .px(px(14.0))
                .py(px(6.0))
                .rounded(px(6.0))
                .bg(rgb(0x27272a))
                .border_1()
                .border_color(rgb(0x3f3f46))
                .text_size(px(12.0))
                .text_color(rgb(0xd4d4d8))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x3f3f46)))
                .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                    on_action(UiAction::Deck(DeckAction::LoadMockDemo), w, cx);
                })
                .child("🧪 載入 3 筆測試假資料（僅記憶體）"),
        )
}

fn render_toolbar(
    total_count: usize,
    due_count: usize,
    untagged_count: usize,
    all_tags: &BTreeSet<String>,
    active_filter: &DeckFilter,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    div()
        .w_full()
        .px(px(20.0))
        .py(px(12.0))
        .bg(rgb(0x1c1c1f))
        .border_b_1()
        .border_color(rgb(0x2e2e32))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .flex_wrap()
                .child(filter_chip(
                    format!("今日到期 ({})", due_count),
                    *active_filter == DeckFilter::DueToday,
                    DeckFilter::DueToday,
                    on_action.clone(),
                ))
                .child(filter_chip(
                    format!("全部單字 ({})", total_count),
                    *active_filter == DeckFilter::All,
                    DeckFilter::All,
                    on_action.clone(),
                ))
                .child(filter_chip(
                    format!("未分類 ({})", untagged_count),
                    *active_filter == DeckFilter::Untagged,
                    DeckFilter::Untagged,
                    on_action.clone(),
                ))
                .children(all_tags.iter().map(|tag| {
                    let target = DeckFilter::Tag(tag.clone());
                    filter_chip(
                        format!("#{}", tag),
                        *active_filter == target,
                        target,
                        on_action.clone(),
                    )
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .id("btn-load-demo")
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(rgb(0x27272a))
                        .border_1()
                        .border_color(rgb(0x3f3f46))
                        .text_size(px(12.0))
                        .text_color(rgb(0xa1a1aa))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x3f3f46)).text_color(rgb(0xf4f4f5)))
                        .on_mouse_down(MouseButton::Left, {
                            let on_act = on_action.clone();
                            move |_, w, cx| {
                                on_act(UiAction::Deck(DeckAction::LoadMockDemo), w, cx);
                            }
                        })
                        .child("🧪 載入假資料"),
                )
                .child(
                    div()
                        .id("btn-start-practice")
                        .px(px(14.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(rgb(0x2563eb))
                        .text_size(px(12.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgb(0xffffff))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x1d4ed8)))
                        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                            on_action(UiAction::Deck(DeckAction::StartPractice), w, cx);
                        })
                        .child(format!("▶ 開始記憶練習 ({})", due_count)),
                ),
        )
}

fn filter_chip(
    label: String,
    active: bool,
    filter: DeckFilter,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("filter-{}", label)))
        .px(px(10.0))
        .py(px(4.0))
        .rounded(px(999.0))
        .bg(if active { rgb(0x2563eb) } else { rgb(0x27272a) })
        .text_size(px(12.0))
        .text_color(if active { rgb(0xffffff) } else { rgb(0xd4d4d8) })
        .cursor_pointer()
        .hover(|s| s.bg(if active { rgb(0x1d4ed8) } else { rgb(0x3f3f46) }))
        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
            on_action(UiAction::Deck(DeckAction::SetFilter(filter.clone())), w, cx);
        })
        .child(label)
}
