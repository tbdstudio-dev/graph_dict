use crate::api;
use crate::app::LexicalSearchView;
use crate::models::{AppTab, DictAction, GraphViewMode, PeekState};
use gpui::{Context, Window};

impl LexicalSearchView {
    pub(crate) fn handle_dict_action(
        &mut self,
        action: DictAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            DictAction::SearchWord(word) => self.trigger_search(word, cx),
            DictAction::HoverWord(word) => self.trigger_hover_word(word, window, cx),
            DictAction::RemoveHistory(word) => {
                let ev = self
                    .memory_db
                    .as_mut()
                    .and_then(|db| db.record_history_remove(&word));
                self.send_wal_event(ev, cx);
                self.history_sidebar.update(cx, |sidebar, cx| {
                    sidebar.remove_word(&word, cx);
                });
                cx.notify();
            }
            DictAction::ClearHistory => {
                let ev = self
                    .memory_db
                    .as_mut()
                    .and_then(|db| db.record_history_clear());
                self.send_wal_event(ev, cx);
                self.history_sidebar.update(cx, |sidebar, cx| {
                    sidebar.clear_all(cx);
                });
                cx.notify();
            }
        }
    }

    pub(crate) fn expand_tokens(
        &mut self,
        id: i64,
        text: String,
        is_sense: bool,
        cx: &mut Context<Self>,
    ) {
        self.active_sentence = Some(crate::models::ActiveSentenceGraph {
            sent_id: id,
            text,
            tokens: Vec::new(),
            is_loading: true,
            is_sense,
        });
        self.graph_mode = crate::models::GraphViewMode::SentenceGraph;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = if is_sense {
                api::fetch_sense_tokens(id).await
            } else {
                api::fetch_sentence_tokens(id).await
            };
            let _ = this.update(cx, |app, cx| {
                if let Some(active) = &mut app.active_sentence
                    && active.sent_id == id
                    && active.is_sense == is_sense
                {
                    active.is_loading = false;
                    match res {
                        Ok(tokens) => {
                            let events: Vec<_> = if let Some(db) = &mut app.memory_db {
                                tokens
                                    .iter()
                                    .map(|tok| db.record_encounter(&tok.word, id, is_sense))
                                    .collect()
                            } else {
                                Vec::new()
                            };
                            active.tokens = tokens;
                            for ev in events {
                                app.send_wal_event(ev, cx);
                            }
                        }
                        Err(err) => app.result_text = format!("❌ {}", err).into(),
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_search(&mut self, query: String, cx: &mut Context<Self>) {
        self.active_sentence = None;
        self.graph_mode = GraphViewMode::WordGraph;
        let query = query.trim().to_string();
        if query.is_empty() {
            return;
        }

        self.active_tab = AppTab::Dictionary;
        self.peek_state = None;
        self.deck_view.update(cx, |d, _| {
            d.state.tagging_word = None;
            d.popup = None;
        });
        self.result_text = format!("⏳ 正在查詢 {} ...", query).into();
        cx.notify();

        let start_ms = js_sys::Date::now();

        cx.spawn(async move |this, cx| {
            let result = api::fetch_word(&query).await;
            let elapsed_ms = (js_sys::Date::now() - start_ms).round() as u64;

            this.update(cx, |this, cx| {
                match result {
                    Ok(card) => {
                        let ev = this
                            .memory_db
                            .as_mut()
                            .and_then(|db| db.record_lookup(&card.word));
                        this.send_wal_event(ev, cx);
                        this.history_sidebar.update(cx, |sidebar, cx| {
                            sidebar.push_lookup(&card.word, cx);
                        });
                        this.deck_view.update(cx, |d, _| {
                            d.cache_card(card.clone());
                        });
                        this.word_cache.insert(card.word.clone(), card.clone());
                        this.result_text = format!("⚡ {} · {} ms", card.word, elapsed_ms).into();
                        this.current_card = Some(card);
                    }
                    Err(err) => {
                        this.result_text = format!("❌ {} ({} ms)", err, elapsed_ms).into();
                        this.current_card = None;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn trigger_hover_word(
        &mut self,
        word: Option<String>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hover_seq = self.hover_seq.wrapping_add(1);
        let current_seq = self.hover_seq;

        let Some(target) = word else {
            return;
        };

        if let Some(cached) = self.word_cache.get(&target).cloned() {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(300))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if this.hover_seq == current_seq {
                        this.peek_state = Some(PeekState::Loaded(cached));
                        cx.notify();
                    }
                });
            })
            .detach();
            return;
        }

        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(300))
                .await;

            let should_fetch = this
                .update(cx, |this, cx| {
                    if this.hover_seq == current_seq {
                        this.peek_state = Some(PeekState::Loading(target.clone()));
                        cx.notify();
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);

            if !should_fetch {
                return;
            }

            match api::fetch_word(&target).await {
                Ok(fetched) => {
                    let _ = this.update(cx, |this, cx| {
                        this.word_cache.insert(target, fetched.clone());
                        this.deck_view.update(cx, |d, _| {
                            d.cache_card(fetched.clone());
                        });
                        if this.hover_seq == current_seq {
                            this.peek_state = Some(PeekState::Loaded(fetched));
                            cx.notify();
                        }
                    });
                }
                Err(_) => {
                    let _ = this.update(cx, |this, cx| {
                        if this.hover_seq == current_seq {
                            this.peek_state = Some(PeekState::NotFound(target));
                            cx.notify();
                        }
                    });
                }
            }
        })
        .detach();
    }
}
