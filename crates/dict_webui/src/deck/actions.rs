use crate::app::LexicalSearchView;
use crate::models::{DeckAction, DeckSubMode, VocabItem, VocabPopup};
use crate::text_input::TextInput;
use gpui::{Context, Entity, Window};
use std::collections::BTreeSet;

pub(crate) fn current_day() -> u32 {
    ((js_sys::Date::now() as u64) / 86_400_000) as u32
}

impl LexicalSearchView {
    fn sync_vocab_upsert(&mut self, word: &str) {
        let ev = if let (Some(db), Some(item)) = (&mut self.memory_db, self.vocab_book.get(word)) {
            db.record_vocab_upsert(item)
        } else {
            None
        };
        self.send_wal_event(ev);
    }

    pub(crate) fn submit_tag_input(
        &mut self,
        raw_tag: &str,
        input: Entity<TextInput>,
        cx: &mut Context<Self>,
    ) {
        let tag = raw_tag.trim().trim_start_matches('#').to_string();
        if let Some(word) = self.tagging_word.take()
            && !tag.is_empty()
        {
            self.add_tag_to_word(&word, tag);
            self.sync_vocab_upsert(&word);
        }
        input.update(cx, |ti, _| {
            ti.content = "".into();
            ti.selected_range = 0..0;
        });
        cx.notify();
    }

    pub(crate) fn all_tags(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for item in self.vocab_book.values() {
            for t in &item.tags {
                set.insert(t.clone());
            }
        }
        set.into_iter().collect()
    }

    fn insert_word_if_absent(&mut self, word: &str) -> bool {
        if !self.vocab_book.contains_key(word) {
            let today = current_day();
            self.vocab_book.insert(
                word.to_string(),
                VocabItem {
                    word: word.to_string(),
                    tags: Vec::new(),
                    added_day: today,
                    next_review_day: today,
                    interval_days: 0,
                    ease_percent: 250,
                    review_count: 0,
                },
            );
            true
        } else {
            false
        }
    }

    pub(crate) fn add_tag_to_word(&mut self, word: &str, tag: String) {
        if let Some(item) = self.vocab_book.get_mut(word)
            && !item.tags.contains(&tag)
        {
            item.tags.push(tag);
        }
    }

    pub(crate) fn handle_deck_action(
        &mut self,
        action: DeckAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            DeckAction::ToggleWord(word) => {
                if self.vocab_book.contains_key(&word) {
                    self.vocab_popup = Some(VocabPopup::ConfirmRemove(word));
                } else {
                    if self.insert_word_if_absent(&word) {
                        self.sync_vocab_upsert(&word);
                    }
                    self.vocab_popup = Some(VocabPopup::QuickTag(word));
                }
                cx.notify();
            }
            DeckAction::QuickAddFromHistory(word) => {
                if self.insert_word_if_absent(&word) {
                    self.sync_vocab_upsert(&word);
                }
                self.vocab_popup = Some(VocabPopup::QuickTag(word));
                cx.notify();
            }
            DeckAction::RequestRemoveWord(word) => {
                self.vocab_popup = Some(VocabPopup::ConfirmRemove(word));
                cx.notify();
            }
            DeckAction::ConfirmRemoveWord(word) => {
                if self.vocab_book.remove(&word).is_some() {
                    let ev = self
                        .memory_db
                        .as_mut()
                        .and_then(|db| db.record_vocab_remove(&word));
                    self.send_wal_event(ev);
                }
                if self.tagging_word.as_deref() == Some(word.as_str()) {
                    self.tagging_word = None;
                }
                self.vocab_popup = None;
                cx.notify();
            }
            DeckAction::ClosePopup => {
                self.vocab_popup = None;
                cx.notify();
            }
            DeckAction::StartTagging(word) => {
                self.tagging_word = Some(word);
                self.vocab_popup = None;
                self.tag_input.update(cx, |ti, cx| {
                    ti.content = "".into();
                    ti.selected_range = 0..0;
                    ti.focus_handle.focus(window, cx);
                });
                cx.notify();
            }
            DeckAction::CancelTagging => {
                self.tagging_word = None;
                cx.notify();
            }
            DeckAction::AddTag { word, tag } => {
                self.add_tag_to_word(&word, tag);
                self.sync_vocab_upsert(&word);
                self.tagging_word = None;
                cx.notify();
            }
            DeckAction::RemoveTag { word, tag } => {
                if let Some(item) = self.vocab_book.get_mut(&word) {
                    item.tags.retain(|t| t != &tag);
                }
                self.sync_vocab_upsert(&word);
                cx.notify();
            }
            DeckAction::SetFilter(filter) => {
                self.deck_filter = filter;
                cx.notify();
            }
            DeckAction::StartPractice => {
                self.deck_sub_mode = DeckSubMode::Practice;
                self.vocab_popup = None;
                cx.notify();
            }
            DeckAction::BackToList => {
                self.deck_sub_mode = DeckSubMode::List;
                cx.notify();
            }
        }
    }
}
