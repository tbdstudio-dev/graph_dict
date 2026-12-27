mod table;
mod toolbar;

use super::{DeckView, actions};
use crate::models::{DeckAction, DeckEditField, DeckFilter, DeckSortColumn, UiAction, VocabItem};
use crate::text_input::{SubmitEvent, TextInput};
use gpui::{App, Context, Entity, Subscription, Window, div, prelude::*, rgb};
use std::collections::BTreeSet;
use std::rc::Rc;

fn new_text_input(placeholder: &'static str, cx: &mut Context<DeckListView>) -> Entity<TextInput> {
    cx.new(|cx| TextInput {
        focus_handle: cx.focus_handle(),
        content: "".into(),
        placeholder: placeholder.into(),
        selected_range: 0..0,
        selection_reversed: false,
        marked_range: None,
        last_layout: None,
        last_bounds: None,
        is_selecting: false,
    })
}

pub struct DeckListView {
    pub(super) deck: Entity<DeckView>,
    pub(crate) sense_input: Entity<TextInput>,
    pub(crate) tag_input: Entity<TextInput>,
    pub(super) on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
    _subs: Vec<Subscription>,
}

impl DeckListView {
    pub fn new(
        deck: Entity<DeckView>,
        on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
        cx: &mut Context<Self>,
    ) -> Self {
        let sense_input = new_text_input("輸入釋義或筆記按 Enter...", cx);
        let tag_input = new_text_input("輸入標籤按 Enter...", cx);

        let sub_deck = cx.observe(&deck, |_, _, cx| cx.notify());

        let sub_sense = cx.subscribe(&sense_input, |this, input, event: &SubmitEvent, cx| {
            let text = event.0.clone();
            this.deck.update(cx, |deck, cx| {
                if matches!(
                    deck.state.editing_field,
                    Some(
                        DeckEditField::EditSense(_) | DeckEditField::NewSense | DeckEditField::Note
                    )
                ) {
                    deck.submit_inline_input(&text, input, cx);
                }
            });
        });

        let sub_tag = cx.subscribe(&tag_input, |this, input, event: &SubmitEvent, cx| {
            let text = event.0.clone();
            this.deck.update(cx, |deck, cx| {
                if matches!(deck.state.editing_field, Some(DeckEditField::Tag)) {
                    deck.submit_inline_input(&text, input, cx);
                }
            });
        });

        Self {
            deck,
            sense_input,
            tag_input,
            on_action,
            _subs: vec![sub_deck, sub_sense, sub_tag],
        }
    }
}

impl Render for DeckListView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let deck_ref = self.deck.read(cx);
        let vocab_book = &deck_ref.vocab_book;
        let state = &deck_ref.state;
        let today = actions::current_day();

        let mut all_tags = BTreeSet::new();
        let mut due_count = 0usize;
        let mut untagged_count = 0usize;

        for item in vocab_book.values() {
            if item.due_day() <= today {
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
            .filter(|item| match &state.filter {
                DeckFilter::DueToday => item.due_day() <= today,
                DeckFilter::Reviewed => item.review_count > 0,
                DeckFilter::All => true,
                DeckFilter::Untagged => item.tags.is_empty(),
                DeckFilter::Tag(t) => item.tags.contains(t),
            })
            .collect();

        filtered.sort_by(|a, b| {
            let ord = match state.sort_col {
                DeckSortColumn::NextReview => a
                    .due_day()
                    .cmp(&b.due_day())
                    .then_with(|| a.word.cmp(&b.word)),
                DeckSortColumn::Word => a.word.to_lowercase().cmp(&b.word.to_lowercase()),
                DeckSortColumn::Pos => {
                    let pa = a.senses.first().map(|s| s.pos.as_str()).unwrap_or("~");
                    let pb = b.senses.first().map(|s| s.pos.as_str()).unwrap_or("~");
                    pa.cmp(pb).then_with(|| a.word.cmp(&b.word))
                }
                DeckSortColumn::AddedDay => a.added_day.cmp(&b.added_day),
            };
            if state.sort_asc { ord } else { ord.reverse() }
        });

        let is_empty = filtered.is_empty();
        // Eight columns plus gaps and horizontal padding.
        let compact = window.viewport_size().width < gpui::px(1140.);

        div()
            .flex_1()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(rgb(0x161618))
            .child(self.render_toolbar(
                vocab_book.len(),
                due_count,
                vocab_book.values().filter(|i| i.review_count > 0).count(),
                untagged_count,
                &all_tags,
                &state.filter,
                compact,
            ))
            .when(!compact, |d| d.child(self.render_table_header(state)))
            .when(compact, |d| d.child(self.render_sort_bar(state)))
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .id("deck-table-scroll")
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .when(is_empty, |el| el.child(self.render_empty_state()))
                    .children(filtered.into_iter().enumerate().map(|(idx, item)| {
                        self.render_table_row(idx, item, today, deck_ref, compact)
                    })),
            )
    }
}
