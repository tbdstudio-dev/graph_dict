use crate::models::{
    AppTab, DeckAction, DeckFilter, DeckSubMode, DictAction, PeekState, UiAction, VocabItem,
    VocabPopup,
};
use crate::text_input::{SubmitEvent, TextInput};
use crate::{api, deck, dict, header, ui};
use dict_server::{ExampleDetail, SenseDetail, SentenceTokenNode, WordCard};
use gpui::{App, Context, Entity, SharedString, Window, div, prelude::*, rgb};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

pub struct LexicalSearchView {
    pub active_tab: AppTab,
    pub deck_sub_mode: DeckSubMode,
    pub deck_filter: DeckFilter,
    pub text_input: Entity<TextInput>,
    pub tag_input: Entity<TextInput>,
    pub tagging_word: Option<String>,
    pub vocab_popup: Option<VocabPopup>,
    pub result_text: SharedString,
    pub current_card: Option<WordCard>,
    pub history: Vec<SharedString>,
    pub peek_state: Option<PeekState>,
    pub hover_seq: usize,
    pub word_cache: HashMap<String, WordCard>,
    pub vocab_book: HashMap<String, VocabItem>,
    pub active_sentence: Option<crate::models::ActiveSentenceGraph>,
    pub graph_mode: crate::models::GraphViewMode,
}

fn current_day() -> u32 {
    ((js_sys::Date::now() as u64) / 86_400_000) as u32
}

impl LexicalSearchView {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text_input = cx.new(|cx| TextInput {
            focus_handle: cx.focus_handle(),
            content: "".into(),
            placeholder: "輸入單字並按 Enter 搜尋...".into(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            is_selecting: false,
        });

        let tag_input = cx.new(|cx| TextInput {
            focus_handle: cx.focus_handle(),
            content: "".into(),
            placeholder: "輸入標籤按 Enter...".into(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            is_selecting: false,
        });

        cx.subscribe(&text_input, |this, _input, event: &SubmitEvent, cx| {
            this.trigger_search(event.0.clone(), cx);
        })
        .detach();

        cx.subscribe(&tag_input, |this, input, event: &SubmitEvent, cx| {
            let tag = event.0.trim().trim_start_matches('#').to_string();
            if let Some(word) = this.tagging_word.take()
                && !tag.is_empty()
            {
                this.add_tag_to_word(&word, tag);
            }
            input.update(cx, |ti, _| {
                ti.content = "".into();
                ti.selected_range = 0..0;
            });
            cx.notify();
        })
        .detach();

        Self {
            active_tab: AppTab::Dictionary,
            deck_sub_mode: DeckSubMode::List,
            deck_filter: DeckFilter::DueToday,
            text_input,
            tag_input,
            tagging_word: None,
            vocab_popup: None,
            result_text: "請輸入單字並按 Enter 查詢".into(),
            current_card: None,
            history: Vec::new(),
            peek_state: None,
            hover_seq: 0,
            word_cache: HashMap::new(),
            vocab_book: HashMap::new(),
            active_sentence: None,
            graph_mode: crate::models::GraphViewMode::WordGraph,
        }
    }

    fn insert_word_if_absent(&mut self, word: &str) {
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
        }
    }

    fn add_tag_to_word(&mut self, word: &str, tag: String) {
        if let Some(item) = self.vocab_book.get_mut(word)
            && !item.tags.contains(&tag)
        {
            item.tags.push(tag);
        }
    }

    fn all_tags(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for item in self.vocab_book.values() {
            for t in &item.tags {
                set.insert(t.clone());
            }
        }
        set.into_iter().collect()
    }

    pub fn handle_action(&mut self, action: UiAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            UiAction::SwitchTab(tab) => {
                self.active_tab = tab;
                self.deck_sub_mode = DeckSubMode::List;
                self.tagging_word = None;
                self.vocab_popup = None;
                cx.notify();
            }
            UiAction::InspectWordInDict(word) => {
                self.trigger_search(word, cx);
            }
            UiAction::Dict(dict_act) => match dict_act {
                DictAction::SearchWord(word) => self.trigger_search(word, cx),
                DictAction::HoverWord(word) => self.trigger_hover_word(word, window, cx),
                DictAction::RemoveHistory(word) => {
                    self.history.retain(|h| h.as_ref() != word);
                    cx.notify();
                }
                DictAction::ClearHistory => {
                    self.history.clear();
                    cx.notify();
                }
            },
            UiAction::Deck(deck_act) => self.handle_deck_action(deck_act, window, cx),
            UiAction::ExpandSentence { sent_id, text } => {
                self.active_sentence = Some(crate::models::ActiveSentenceGraph {
                    sent_id,
                    text,
                    tokens: Vec::new(),
                    is_loading: true,
                    is_sense: false,
                });
                self.graph_mode = crate::models::GraphViewMode::SentenceGraph;
                cx.notify();

                cx.spawn(async move |this, cx| {
                    let res = crate::api::fetch_sentence_tokens(sent_id).await;
                    let _ = this.update(cx, |app, cx| {
                        if let Some(active) = &mut app.active_sentence
                            && active.sent_id == sent_id
                        {
                            active.is_loading = false;
                            match res {
                                Ok(tokens) => {
                                    active.tokens = tokens;
                                }
                                Err(err) => {
                                    app.result_text = format!("❌ {}", err).into();
                                }
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            UiAction::ExpandSense { sense_id, text } => {
                self.active_sentence = Some(crate::models::ActiveSentenceGraph {
                    sent_id: sense_id,
                    text,
                    tokens: Vec::new(),
                    is_loading: true,
                    is_sense: true, // 👈 標記這是詞義解釋展開
                });
                self.graph_mode = crate::models::GraphViewMode::SentenceGraph;
                cx.notify();

                cx.spawn(async move |this, cx| {
                    let res = crate::api::fetch_sense_tokens(sense_id).await;
                    let _ = this.update(cx, |app, cx| {
                        if let Some(active) = &mut app.active_sentence
                            && active.sent_id == sense_id
                            && active.is_sense
                        {
                            active.is_loading = false;
                            match res {
                                Ok(tokens) => active.tokens = tokens,
                                Err(err) => app.result_text = format!("❌ {}", err).into(),
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            UiAction::SetGraphViewMode(mode) => {
                // 切換分頁模式（若切到句子模式但目前沒有句子，則維持原狀）
                if mode == crate::models::GraphViewMode::WordGraph || self.active_sentence.is_some()
                {
                    self.graph_mode = mode;
                    cx.notify();
                }
            }
            UiAction::CloseSentenceGraph => {
                self.active_sentence = None;
                self.graph_mode = crate::models::GraphViewMode::WordGraph;
                cx.notify();
            }
        }
    }

    fn handle_deck_action(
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
                    self.insert_word_if_absent(&word);
                    self.vocab_popup = Some(VocabPopup::QuickTag(word));
                }
                cx.notify();
            }
            DeckAction::QuickAddFromHistory(word) => {
                self.insert_word_if_absent(&word);
                self.vocab_popup = Some(VocabPopup::QuickTag(word));
                cx.notify();
            }
            DeckAction::RequestRemoveWord(word) => {
                self.vocab_popup = Some(VocabPopup::ConfirmRemove(word));
                cx.notify();
            }
            DeckAction::ConfirmRemoveWord(word) => {
                self.vocab_book.remove(&word);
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
                self.tagging_word = None;
                cx.notify();
            }
            DeckAction::RemoveTag { word, tag } => {
                if let Some(item) = self.vocab_book.get_mut(&word) {
                    item.tags.retain(|t| t != &tag);
                }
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
    pub fn trigger_search(&mut self, query: String, cx: &mut Context<Self>) {
        self.active_sentence = None;
        self.graph_mode = crate::models::GraphViewMode::WordGraph;
        let query = query.trim().to_string();
        if query.is_empty() {
            return;
        }

        self.active_tab = AppTab::Dictionary;
        self.peek_state = None;
        self.tagging_word = None;
        self.vocab_popup = None;
        self.result_text = format!("⏳ 正在查詢 {} ...", query).into();
        cx.notify();

        let start_ms = js_sys::Date::now();

        cx.spawn(async move |this, cx| {
            let result = api::fetch_word(&query).await;
            let elapsed_ms = (js_sys::Date::now() - start_ms).round() as u64;

            this.update(cx, |this, cx| {
                match result {
                    Ok(card) => {
                        let word_shared: SharedString = card.word.clone().into();
                        if !this.history.contains(&word_shared) {
                            this.history.push(word_shared);
                        }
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

impl Render for LexicalSearchView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak_self = cx.entity().downgrade();
        let on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)> =
            Rc::new(move |action, window, cx| {
                let _ = weak_self.update(cx, |this, cx| {
                    this.handle_action(action, window, cx);
                });
            });

        let all_tags = self.all_tags();
        let workspace_view = match self.active_tab {
            AppTab::Dictionary => dict::render(
                self.text_input.clone(),
                &self.history,
                self.current_card.as_ref(),
                self.peek_state.as_ref(),
                self.active_sentence.as_ref(),
                self.graph_mode,
                self.result_text.clone(),
                &self.vocab_book,
                &all_tags,
                self.tagging_word.as_deref(),
                self.tag_input.clone(),
                on_action.clone(),
            )
            .into_any_element(),

            AppTab::Decks => deck::render(
                self.deck_sub_mode,
                &self.vocab_book,
                &self.deck_filter,
                current_day(),
                self.tagging_word.as_deref(),
                self.tag_input.clone(),
                &self.word_cache,
                on_action.clone(),
            )
            .into_any_element(),
        };

        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(0x161618))
            .text_color(rgb(0xf2f2f5))
            .font_family("Noto Sans")
            .child(header::render_header(
                self.active_tab,
                self.vocab_book.len(),
                on_action.clone(),
            ))
            .child(workspace_view)
            .when_some(self.vocab_popup.as_ref(), |d, popup| {
                let target_word = match popup {
                    VocabPopup::QuickTag(w) | VocabPopup::ConfirmRemove(w) => w,
                };
                d.child(ui::vocab_popup::render_vocab_popup(
                    popup,
                    self.vocab_book.get(target_word),
                    &all_tags,
                    on_action.clone(),
                ))
            })
    }
}
