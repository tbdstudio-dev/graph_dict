use super::DeckView;
use super::snapshot::{collect_pos_candidates, extract_card_snapshot_from};
use crate::api;
use crate::models::{DeckAction, DeckEditField, DeckFilter, DeckSubMode, VocabItem, VocabPopup};
use crate::text_input::TextInput;
use dict_server::WordCard;
use gpui::{App, Context, Entity, Window};

pub(crate) fn current_day() -> u32 {
    ((js_sys::Date::now() as u64) / 86_400_000) as u32
}

impl DeckView {
    fn sync_vocab_upsert(&mut self, word: &str, cx: &App) {
        if let Some(item) = self.vocab_book.get(word)
            && let Some(cmd) = self.graph_db.record_vocab_upsert(item)
        {
            self.db.read(cx).send(cmd);
        }
    }

    pub(super) fn submit_inline_input(
        &mut self,
        raw_val: &str,
        input: Entity<TextInput>,
        cx: &mut Context<Self>,
    ) {
        let trimmed = raw_val.trim();
        let field = self
            .state
            .editing_field
            .take()
            .unwrap_or(DeckEditField::Tag);

        if let Some(word) = self.state.tagging_word.take() {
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

    fn insert_word_if_absent(&mut self, word: &str, card_hint: Option<&WordCard>) -> bool {
        if self.vocab_book.contains_key(word) {
            return false;
        }
        let today = current_day();
        let (phonetic, pos_senses) = card_hint
            .or_else(|| self.word_cache.get(word))
            .map(extract_card_snapshot_from)
            .unwrap_or_default();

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

    pub fn handle_deck_action(
        &mut self,
        action: DeckAction,
        card_hint: Option<&WordCard>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            DeckAction::ToggleWord(word) => {
                if self.vocab_book.contains_key(&word) {
                    self.popup = Some(VocabPopup::ConfirmRemove(word));
                } else {
                    if self.insert_word_if_absent(&word, card_hint) {
                        self.sync_vocab_upsert(&word, cx);
                        self.header.update(cx, |h, cx| h.reload_count(cx));
                        self.sidebar
                            .update(cx, |s, cx| s.set_in_deck(&word, true, cx));
                    }
                    self.popup = Some(VocabPopup::QuickTag(word));
                }
            }
            DeckAction::QuickAddFromHistory(word) => {
                if self.insert_word_if_absent(&word, card_hint) {
                    self.sync_vocab_upsert(&word, cx);
                    self.header.update(cx, |h, cx| h.reload_count(cx));
                    self.sidebar
                        .update(cx, |s, cx| s.set_in_deck(&word, true, cx));
                }
                self.popup = Some(VocabPopup::QuickTag(word));
            }
            DeckAction::RequestRemoveWord(word) => {
                self.popup = Some(VocabPopup::ConfirmRemove(word));
            }
            DeckAction::ConfirmRemoveWord(word) => {
                if self.vocab_book.remove(&word).is_some() {
                    if let Some(cmd) = self.graph_db.record_vocab_remove(&word) {
                        self.db.read(cx).send(cmd);
                    }
                    self.header.update(cx, |h, cx| h.reload_count(cx));
                    self.sidebar
                        .update(cx, |s, cx| s.set_in_deck(&word, false, cx));
                }
                if self.state.tagging_word.as_deref() == Some(word.as_str()) {
                    self.state.tagging_word = None;
                    self.state.editing_field = None;
                }
                self.popup = None;
            }
            DeckAction::ClosePopup => self.popup = None,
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
                self.state.tagging_word = None;
                self.state.editing_field = None;
            }
            DeckAction::AddTag { word, tag } => {
                self.add_tag_to_word(&word, tag);
                self.sync_vocab_upsert(&word, cx);
                self.state.tagging_word = None;
                self.state.editing_field = None;
            }
            DeckAction::RemoveTag { word, tag } => {
                if let Some(item) = self.vocab_book.get_mut(&word) {
                    item.tags.retain(|t| t != &tag);
                }
                self.sync_vocab_upsert(&word, cx);
            }
            DeckAction::SetFilter(filter) => self.state.filter = filter,
            DeckAction::ToggleSort(col) => {
                if self.state.sort_col == col {
                    self.state.sort_asc = !self.state.sort_asc;
                } else {
                    self.state.sort_col = col;
                    self.state.sort_asc = true;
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
                self.popup = None;
            }
            DeckAction::LoadMockDemo => {
                self.load_mock_demo_items(current_day());
                self.state.filter = DeckFilter::All;
            }
            DeckAction::StartPractice => {
                self.state.sub_mode = DeckSubMode::Practice;
                self.popup = None;
            }
            DeckAction::BackToList => self.state.sub_mode = DeckSubMode::List,
        }
        cx.notify();
    }

    fn open_sense_picker(&mut self, word: String, pos: String, cx: &mut Context<Self>) {
        if let Some(card) = self.word_cache.get(&word) {
            let candidates = collect_pos_candidates(card, &pos);
            self.popup = Some(VocabPopup::SensePicker {
                word,
                pos,
                candidates,
                is_loading: false,
            });
            return;
        }
        self.popup = Some(VocabPopup::SensePicker {
            word: word.clone(),
            pos: pos.clone(),
            candidates: Vec::new(),
            is_loading: true,
        });
        cx.spawn(async move |this, cx| {
            let res = api::fetch_word(&word).await;
            let _ = this.update(cx, |deck, cx| {
                let candidates = if let Ok(card) = res {
                    let c = collect_pos_candidates(&card, &pos);
                    deck.word_cache.insert(word.clone(), card);
                    c
                } else {
                    Vec::new()
                };
                deck.popup = Some(VocabPopup::SensePicker {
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
        self.state.tagging_word = Some(word);
        self.state.editing_field = Some(field);
        self.popup = None;
        let owned = initial.to_string();
        self.tag_input.update(cx, |ti, cx| {
            ti.placeholder = placeholder.into();
            ti.set_text(owned, cx);
            ti.focus_handle.focus(window, cx);
        });
        cx.notify();
    }
}
