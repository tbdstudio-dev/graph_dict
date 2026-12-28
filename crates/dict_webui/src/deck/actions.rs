use super::DeckView;
use super::snapshot::{collect_all_sense_candidates, extract_default_snapshot, extract_dict_pos};
use crate::api;
use crate::models::{
    DeckAction, DeckEditField, DeckFilter, DeckSubMode, SavedSense, VocabItem, VocabPopup,
};
use crate::text_input::TextInput;
use dict_protocol::WordCard;
use gpui::{App, Context, Entity, Window};

pub(crate) fn current_day() -> u32 {
    ((js_sys::Date::now() as u64) / 86_400_000) as u32
}

impl DeckView {
    fn next_sense_timestamp(&self, item: Option<&VocabItem>) -> u64 {
        let now = js_sys::Date::now() as u64;
        let max_existing = item
            .and_then(|i| i.senses.iter().map(|s| s.added_at).max())
            .unwrap_or(0);
        now.max(max_existing + 1)
    }

    pub(super) fn sync_vocab_upsert(&mut self, word: &str, cx: &App) {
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
                        self.commit_tag(&word, tag, cx);
                        self.sync_vocab_upsert(&word, cx);
                    }
                }
                DeckEditField::Note => {
                    if let Some(item) = self.vocab_book.get_mut(&word) {
                        item.note = (!trimmed.is_empty()).then(|| trimmed.to_string());
                    }
                    self.sync_vocab_upsert(&word, cx);
                }
                DeckEditField::EditSense(sense_id) => {
                    if !trimmed.is_empty()
                        && let Some(item) = self.vocab_book.get_mut(&word)
                        && let Some(target) = item.senses.iter_mut().find(|s| s.id == sense_id)
                    {
                        target.gloss = trimmed.to_string();
                    }
                    self.sync_vocab_upsert(&word, cx);
                }
                DeckEditField::NewSense => {
                    if !trimmed.is_empty() {
                        let ts = self.next_sense_timestamp(self.vocab_book.get(&word));
                        let clean_word = word.trim();
                        if let Some(item) = self.vocab_book.get_mut(&word) {
                            let default_pos = item
                                .senses
                                .first()
                                .map(|s| s.pos.clone())
                                .unwrap_or_else(|| "-".to_string());
                            item.senses.push(SavedSense {
                                id: format!("{clean_word}-{ts}"),
                                pos: default_pos,
                                gloss: trimmed.to_string(),
                                added_at: ts,
                            });
                        }
                        self.sync_vocab_upsert(&word, cx);
                    }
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
        let now_ms = js_sys::Date::now() as u64;
        let card = card_hint.or_else(|| self.word_cache.get(word));
        let dict_pos = card.map(extract_dict_pos).unwrap_or_default();
        let (phonetic, senses) = card
            .map(|c| extract_default_snapshot(c, now_ms))
            .unwrap_or_default();

        self.vocab_book.insert(
            word.to_string(),
            VocabItem {
                word: word.to_string(),
                phonetic,
                dict_pos,
                senses,
                note: None,
                tags: Vec::new(),
                added_day: today,
                next_review_day: today,
                interval_days: 0,
                fib_stage: Some(0),
                ease_percent: 250,
                review_count: 0,
                review_days: Default::default(),
                lapse_count: 0,
            },
        );
        true
    }

    pub(crate) fn commit_tag(&mut self, word: &str, tag: String, cx: &mut Context<Self>) {
        if let Some(item) = self.vocab_book.get_mut(word)
            && !item.tags.contains(&tag)
        {
            item.tags.push(tag);
        }
        self.sync_vocab_upsert(word, cx);
        self.state.tagging_word = None;
        self.state.editing_field = None;
        cx.notify();
    }

    pub fn handle_deck_action(
        &mut self,
        action: DeckAction,
        card_hint: Option<&WordCard>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_loaded && self.db.read(cx).is_ready() {
            self.reload_from_db(cx);
        }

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
                    self.show_added_toast(word, cx);
                }
            }
            DeckAction::QuickAddFromHistory(word) => {
                if self.insert_word_if_absent(&word, card_hint) {
                    self.sync_vocab_upsert(&word, cx);
                    self.header.update(cx, |h, cx| h.reload_count(cx));
                    self.sidebar
                        .update(cx, |s, cx| s.set_in_deck(&word, true, cx));
                }
                self.show_added_toast(word, cx);
            }
            DeckAction::OpenQuickTag(word) => {
                self.toast = None;
                self.popup = Some(VocabPopup::QuickTag(word));
            }
            DeckAction::DismissToast => {
                self.toast = None;
            }
            DeckAction::ShowReviews(word) => self.popup = Some(VocabPopup::Reviews(word)),
            DeckAction::ResetSchedule(word) => {
                if let Some(item) = self.vocab_book.get_mut(&word) {
                    item.reset_schedule(current_day());
                    self.sync_vocab_upsert(&word, cx);
                }
                self.popup = None;
            }
            DeckAction::RequestRemoveWord(word) => {
                self.popup = Some(VocabPopup::ConfirmRemove(word));
            }
            DeckAction::ConfirmRemoveWord(word) => {
                if self.toast.as_ref().is_some_and(|t| t.word == word) {
                    self.toast = None;
                }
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
                let (init, ph) = match &field {
                    DeckEditField::Tag => (String::new(), "輸入標籤按 Enter..."),
                    DeckEditField::Note => (
                        self.vocab_book
                            .get(&word)
                            .and_then(|v| v.note.clone())
                            .unwrap_or_default(),
                        "輸入助記筆記按 Enter（留空清除）...",
                    ),
                    DeckEditField::EditSense(sid) => {
                        let text = self
                            .vocab_book
                            .get(&word)
                            .and_then(|v| v.senses.iter().find(|s| &s.id == sid))
                            .map(|s| s.gloss.clone())
                            .unwrap_or_default();
                        (text, "輸入釋義文字按 Enter...")
                    }
                    DeckEditField::NewSense => (String::new(), "輸入自訂釋義按 Enter..."),
                };
                self.start_inline_edit(word, field, &init, ph, window, cx);
                return;
            }
            DeckAction::CancelTagging => {
                self.state.tagging_word = None;
                self.state.editing_field = None;
            }
            DeckAction::AddTag { word, tag } => {
                self.commit_tag(&word, tag, cx);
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
            DeckAction::OpenAddSensePicker { word } => self.open_add_sense_picker(word, cx),
            DeckAction::AddSense { word, pos, gloss } => {
                let ts = self.next_sense_timestamp(self.vocab_book.get(&word));
                let clean_word = word.trim();
                if let Some(item) = self.vocab_book.get_mut(&word) {
                    item.senses.push(SavedSense {
                        id: format!("{clean_word}-{ts}"),
                        pos,
                        gloss,
                        added_at: ts,
                    });
                }
                self.sync_vocab_upsert(&word, cx);
                self.popup = None;
            }
            DeckAction::RemoveSense { word, sense_id } => {
                if let Some(item) = self.vocab_book.get_mut(&word) {
                    item.senses.retain(|s| s.id != sense_id);
                }
                self.sync_vocab_upsert(&word, cx);
            }
            DeckAction::OpenSensePosPicker { word, sense_id } => {
                self.open_sense_pos_picker(word, sense_id, cx);
            }
            DeckAction::SetSensePos {
                word,
                sense_id,
                pos,
            } => {
                if let Some(item) = self.vocab_book.get_mut(&word)
                    && let Some(target) = item.senses.iter_mut().find(|s| s.id == sense_id)
                {
                    target.pos = pos;
                }
                self.sync_vocab_upsert(&word, cx);
                self.popup = None;
            }
            DeckAction::StartPractice => {
                self.state.sub_mode = DeckSubMode::Practice;
                self.popup = None;
            }
            DeckAction::BackToList => self.state.sub_mode = DeckSubMode::List,
        }
        cx.notify();
    }
    fn open_add_sense_picker(&mut self, word: String, cx: &mut Context<Self>) {
        if let Some(card) = self.word_cache.get(&word) {
            let candidates = collect_all_sense_candidates(card);
            self.popup = Some(VocabPopup::SensePicker {
                word,
                candidates,
                is_loading: false,
            });
            return;
        }
        self.popup = Some(VocabPopup::SensePicker {
            word: word.clone(),
            candidates: Vec::new(),
            is_loading: true,
        });
        cx.spawn(async move |this, cx| {
            let res = api::fetch_word(&word).await;
            let _ = this.update(cx, |deck, cx| {
                let candidates = if let Ok(card) = res {
                    let c = collect_all_sense_candidates(&card);
                    deck.word_cache.insert(word.clone(), card);
                    c
                } else {
                    Vec::new()
                };
                deck.popup = Some(VocabPopup::SensePicker {
                    word,
                    candidates,
                    is_loading: false,
                });
                cx.notify();
            });
        })
        .detach();
    }
    fn open_sense_pos_picker(&mut self, word: String, sense_id: String, cx: &mut Context<Self>) {
        let extract_pos = |card: &WordCard| -> Vec<String> {
            let mut list = Vec::new();
            for s in &card.senses {
                let p = s.pos.trim();
                if !p.is_empty()
                    && p != "-"
                    && !list.iter().any(|x: &String| x.eq_ignore_ascii_case(p))
                {
                    list.push(p.to_string());
                }
            }
            list
        };
        if let Some(card) = self.word_cache.get(&word) {
            let dict_pos = extract_pos(card);
            if !dict_pos.is_empty() {
                self.popup = Some(VocabPopup::SensePosPicker {
                    word,
                    sense_id,
                    dict_pos,
                    is_loading: false,
                });
            }
            return;
        }
        self.popup = Some(VocabPopup::SensePosPicker {
            word: word.clone(),
            sense_id: sense_id.clone(),
            dict_pos: Vec::new(),
            is_loading: true,
        });
        cx.spawn(async move |this, cx| {
            let res = api::fetch_word(&word).await;
            let _ = this.update(cx, |deck, cx| {
                let dict_pos = if let Ok(card) = res {
                    let p = extract_pos(&card);
                    deck.word_cache.insert(word.clone(), card);
                    p
                } else {
                    Vec::new()
                };
                if dict_pos.is_empty() {
                    deck.popup = None;
                } else {
                    deck.popup = Some(VocabPopup::SensePosPicker {
                        word,
                        sense_id,
                        dict_pos,
                        is_loading: false,
                    });
                }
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
        let is_tag = matches!(self.state.editing_field, Some(DeckEditField::Tag));
        let target_input = {
            let list = self.list_view.read(cx);
            if is_tag {
                list.tag_input.clone()
            } else {
                list.sense_input.clone()
            }
        };
        target_input.update(cx, |ti, cx| {
            ti.placeholder = placeholder.into();
            ti.set_text(owned, cx);
            ti.focus_handle.focus(window, cx);
        });

        cx.notify();
    }
    pub(super) fn on_pos_selected(&mut self, picked_pos: &str, cx: &mut Context<Self>) {
        if let Some(word) = &self.state.tagging_word.clone()
            && let Some(DeckEditField::EditSense(sid)) = &self.state.editing_field.clone()
        {
            if let Some(item) = self.vocab_book.get_mut(word)
                && let Some(target) = item.senses.iter_mut().find(|s| &s.id == sid)
            {
                target.pos = picked_pos.to_string();
            }
            self.sync_vocab_upsert(word, cx);
            cx.notify();
        }
    }
}
