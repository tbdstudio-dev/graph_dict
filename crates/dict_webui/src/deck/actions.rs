use super::snapshot::collect_pos_candidates;
use crate::api;
use crate::app::LexicalSearchView;
use crate::models::{DeckAction, DeckEditField, DeckFilter, DeckSubMode, VocabItem, VocabPopup};
use crate::text_input::TextInput;
use gpui::{App, Context, Entity, Window};
use std::collections::BTreeSet;

pub(crate) fn current_day() -> u32 {
    ((js_sys::Date::now() as u64) / 86_400_000) as u32
}

impl LexicalSearchView {
    fn sync_vocab_upsert(&mut self, word: &str, cx: &App) {
        let ev = if let (Some(db), Some(item)) = (&mut self.memory_db, self.vocab_book.get(word)) {
            db.record_vocab_upsert(item)
        } else {
            None
        };
        self.send_wal_event(ev, cx);
    }

    pub(crate) fn submit_deck_inline_input(
        &mut self,
        raw_val: &str,
        input: Entity<TextInput>,
        cx: &mut Context<Self>,
    ) {
        let trimmed = raw_val.trim();
        let field = self.deck.editing_field.take().unwrap_or(DeckEditField::Tag);

        if let Some(word) = self.deck.tagging_word.take() {
            match field {
                DeckEditField::Tag => {
                    let tag = trimmed.trim_start_matches('#').to_string();
                    if !tag.is_empty() {
                        self.add_tag_to_word(&word, tag);
                        self.sync_vocab_upsert(&word, cx);
                    }
                }
                DeckEditField::CustomMeaning => {
                    if let Some(item) = self.vocab_book.get_mut(&word) {
                        item.custom_meaning = (!trimmed.is_empty()).then(|| trimmed.to_string());
                    }
                    self.sync_vocab_upsert(&word, cx);
                }
                DeckEditField::Note => {
                    if let Some(item) = self.vocab_book.get_mut(&word) {
                        item.note = (!trimmed.is_empty()).then(|| trimmed.to_string());
                    }
                    self.sync_vocab_upsert(&word, cx);
                }
            }
        }

        input.update(cx, |ti, cx| {
            ti.set_text("", cx);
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
        if self.vocab_book.contains_key(word) {
            return false;
        }
        let today = current_day();
        let (phonetic, pos_senses) = self.extract_card_snapshot(word);
        self.vocab_book.insert(
            word.to_string(),
            VocabItem {
                word: word.to_string(),
                phonetic,
                pos_senses,
                custom_meaning: None,
                note: None,
                tags: Vec::new(),
                added_day: today,
                next_review_day: today,
                interval_days: 0,
                ease_percent: 250,
                review_count: 0,
                lapse_count: 0,
            },
        );
        true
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
                        self.sync_vocab_upsert(&word, cx);
                        self.history_sidebar.update(cx, |sidebar, cx| {
                            sidebar.set_in_deck(&word, true, cx);
                        });
                    }
                    self.vocab_popup = Some(VocabPopup::QuickTag(word));
                    self.header.update(cx, |h, cx| h.reload_count(cx));
                }
            }
            DeckAction::QuickAddFromHistory(word) => {
                if self.insert_word_if_absent(&word) {
                    self.sync_vocab_upsert(&word, cx);
                    self.history_sidebar.update(cx, |sidebar, cx| {
                        sidebar.set_in_deck(&word, true, cx);
                    });
                }
                self.vocab_popup = Some(VocabPopup::QuickTag(word));
                self.header.update(cx, |h, cx| h.reload_count(cx));
            }
            DeckAction::RequestRemoveWord(word) => {
                self.vocab_popup = Some(VocabPopup::ConfirmRemove(word));
            }
            DeckAction::ConfirmRemoveWord(word) => {
                if self.vocab_book.remove(&word).is_some() {
                    let ev = self
                        .memory_db
                        .as_mut()
                        .and_then(|db| db.record_vocab_remove(&word));
                    self.send_wal_event(ev, cx);
                    self.history_sidebar.update(cx, |sidebar, cx| {
                        sidebar.set_in_deck(&word, false, cx);
                    });
                }
                if self.deck.tagging_word.as_deref() == Some(word.as_str()) {
                    self.deck.tagging_word = None;
                    self.deck.editing_field = None;
                }
                self.vocab_popup = None;
                self.header.update(cx, |h, cx| h.reload_count(cx));
            }
            DeckAction::ClosePopup => self.vocab_popup = None,
            DeckAction::StartTagging(word) => {
                self.start_inline_edit(
                    word,
                    DeckEditField::Tag,
                    "",
                    "輸入標籤按 Enter...",
                    window,
                    cx,
                );
                return;
            }
            DeckAction::StartEditField { word, field } => {
                let (init, ph) = match field {
                    DeckEditField::Tag => (String::new(), "輸入標籤按 Enter..."),
                    DeckEditField::CustomMeaning => (
                        self.vocab_book
                            .get(&word)
                            .and_then(|v| v.custom_meaning.clone())
                            .unwrap_or_default(),
                        "輸入自訂解釋按 Enter（留空清除）...",
                    ),
                    DeckEditField::Note => (
                        self.vocab_book
                            .get(&word)
                            .and_then(|v| v.note.clone())
                            .unwrap_or_default(),
                        "輸入助記筆記按 Enter（留空清除）...",
                    ),
                };
                self.start_inline_edit(word, field, &init, ph, window, cx);
                return;
            }
            DeckAction::CancelTagging => {
                self.deck.tagging_word = None;
                self.deck.editing_field = None;
            }
            DeckAction::AddTag { word, tag } => {
                self.add_tag_to_word(&word, tag);
                self.sync_vocab_upsert(&word, cx);
                self.deck.tagging_word = None;
                self.deck.editing_field = None;
            }
            DeckAction::RemoveTag { word, tag } => {
                if let Some(item) = self.vocab_book.get_mut(&word) {
                    item.tags.retain(|t| t != &tag);
                }
                self.sync_vocab_upsert(&word, cx);
            }
            DeckAction::SetFilter(filter) => self.deck.filter = filter,
            DeckAction::ToggleSort(col) => {
                if self.deck.sort_col == col {
                    self.deck.sort_asc = !self.deck.sort_asc;
                } else {
                    self.deck.sort_col = col;
                    self.deck.sort_asc = true;
                }
            }
            DeckAction::OpenSensePicker { word, pos } => self.open_sense_picker(word, pos, cx),
            DeckAction::SelectPosSense { word, pos, gloss } => {
                if let Some(item) = self.vocab_book.get_mut(&word) {
                    if let Some(entry) = item.pos_senses.iter_mut().find(|(p, _)| p == &pos) {
                        entry.1 = gloss;
                    } else {
                        item.pos_senses.push((pos, gloss));
                    }
                }
                self.sync_vocab_upsert(&word, cx);
                self.vocab_popup = None;
            }
            DeckAction::LoadMockDemo => {
                self.load_mock_demo_items(current_day());
                self.deck.filter = DeckFilter::All;
            }
            DeckAction::StartPractice => {
                self.deck.sub_mode = DeckSubMode::Practice;
                self.vocab_popup = None;
            }
            DeckAction::BackToList => self.deck.sub_mode = DeckSubMode::List,
        }
        cx.notify();
    }

    fn open_sense_picker(&mut self, word: String, pos: String, cx: &mut Context<Self>) {
        if let Some(card) = self.word_cache.get(&word) {
            let candidates = collect_pos_candidates(card, &pos);
            self.vocab_popup = Some(VocabPopup::SensePicker {
                word,
                pos,
                candidates,
                is_loading: false,
            });
            return;
        }
        self.vocab_popup = Some(VocabPopup::SensePicker {
            word: word.clone(),
            pos: pos.clone(),
            candidates: Vec::new(),
            is_loading: true,
        });
        cx.spawn(async move |this, cx| {
            let res = api::fetch_word(&word).await;
            let _ = this.update(cx, |app, cx| {
                let candidates = if let Ok(card) = res {
                    let c = collect_pos_candidates(&card, &pos);
                    app.word_cache.insert(word.clone(), card);
                    c
                } else {
                    Vec::new()
                };
                app.vocab_popup = Some(VocabPopup::SensePicker {
                    word,
                    pos,
                    candidates,
                    is_loading: false,
                });
                cx.notify();
            });
        })
        .detach();
    }
    fn start_inline_edit(
        &mut self,
        word: String,
        field: DeckEditField,
        initial: &str,
        placeholder: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.deck.tagging_word = Some(word);
        self.deck.editing_field = Some(field);
        self.vocab_popup = None;
        let owned = initial.to_string();
        self.tag_input.update(cx, |ti, cx| {
            ti.placeholder = placeholder.into();
            ti.set_text(owned, cx);
            ti.focus_handle.focus(window, cx);
        });
        cx.notify();
    }
}
