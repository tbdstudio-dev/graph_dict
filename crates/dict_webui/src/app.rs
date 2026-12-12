use crate::deck::deck_view::DeckWordRow;
use crate::models::{
    AppTab, DeckAction, DeckSubMode, DictAction, PeekState, UiAction, VocabDeck, VocabProgress,
    WordCardData,
};
use crate::text_input::{SubmitEvent, TextInput};
use crate::{api, deck, dict, header};
use gpui::{App, Context, Entity, SharedString, Window, div, prelude::*, rgb};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub struct LexicalSearchView {
    pub active_tab: AppTab,
    pub deck_sub_mode: DeckSubMode,
    pub selected_deck_id: Option<String>,
    pub text_input: Entity<TextInput>,
    pub result_text: SharedString,
    pub current_card: Option<WordCardData>,
    pub history: Vec<SharedString>,
    pub selected_history: HashSet<SharedString>,
    pub peek_state: Option<PeekState>,
    pub hover_seq: usize,
    pub word_cache: HashMap<String, WordCardData>,
    pub decks: Vec<VocabDeck>,
    pub progress: HashMap<String, VocabProgress>,
    pub is_creating_deck: bool,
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

        cx.subscribe(&text_input, |this, _input, event: &SubmitEvent, cx| {
            this.trigger_search(event.0.clone(), cx);
        })
        .detach();

        Self {
            active_tab: AppTab::Dictionary,
            deck_sub_mode: DeckSubMode::List,
            selected_deck_id: None,
            text_input,
            result_text: "請輸入單字並按 Enter 查詢".into(),
            current_card: None,
            history: Vec::new(),
            selected_history: HashSet::new(),
            peek_state: None,
            hover_seq: 0,
            word_cache: HashMap::new(),
            decks: Vec::new(),
            progress: HashMap::new(),
            is_creating_deck: false,
        }
    }

    /// 統一事件路由：依領域分派給對應處理器
    pub fn handle_action(&mut self, action: UiAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            UiAction::SwitchTab(tab) => {
                self.active_tab = tab;
                self.deck_sub_mode = DeckSubMode::List;
                if tab == AppTab::Decks && self.selected_deck_id.is_none() {
                    self.selected_deck_id = self.decks.first().map(|d| d.id.clone());
                }
                cx.notify();
            }
            UiAction::InspectWordInDict(word) => {
                self.trigger_search(word, cx);
            }
            UiAction::Dict(dict_act) => self.handle_dict_action(dict_act, window, cx),
            UiAction::Deck(deck_act) => self.handle_deck_action(deck_act, cx),
        }
    }

    fn handle_dict_action(
        &mut self,
        action: DictAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            DictAction::SearchWord(word) => self.trigger_search(word, cx),
            DictAction::HoverWord(word) => self.trigger_hover_word(word, window, cx),
        }
    }

    fn handle_deck_action(&mut self, action: DeckAction, cx: &mut Context<Self>) {
        match action {
            DeckAction::SelectDeck(deck_id) => {
                self.active_tab = AppTab::Decks;
                self.deck_sub_mode = DeckSubMode::List;
                self.selected_deck_id = Some(deck_id);
                cx.notify();
            }
            DeckAction::StartCreate => {
                self.active_tab = AppTab::Decks;
                self.is_creating_deck = true;
                self.selected_history.clear();
                cx.notify();
            }
            DeckAction::CancelCreate => {
                self.is_creating_deck = false;
                self.selected_history.clear();
                cx.notify();
            }
            DeckAction::ToggleHistory(word) => {
                if !self.selected_history.remove(&word) {
                    self.selected_history.insert(word);
                }
                cx.notify();
            }
            DeckAction::PackSelected => {
                self.trigger_pack_selected_into_deck(cx);
                self.is_creating_deck = false;
            }
            DeckAction::StartPractice => {
                self.deck_sub_mode = DeckSubMode::Practice;
                cx.notify();
            }
            DeckAction::BackToList => {
                self.deck_sub_mode = DeckSubMode::List;
                cx.notify();
            }
            DeckAction::RemoveWord(target_word) => {
                if let Some(deck_id) = &self.selected_deck_id
                    && let Some(deck) = self.decks.iter_mut().find(|d| &d.id == deck_id)
                {
                    deck.words.retain(|w| w != &target_word);
                    cx.notify();
                }
            }
        }
    }

    pub fn trigger_search(&mut self, query: String, cx: &mut Context<Self>) {
        let query = query.trim().to_string();
        if query.is_empty() {
            return;
        }

        self.active_tab = AppTab::Dictionary;
        self.peek_state = None;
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
                            this.history.push(word_shared.clone());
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

    pub fn trigger_pack_selected_into_deck(&mut self, cx: &mut Context<Self>) {
        if self.selected_history.is_empty() {
            return;
        }
        let words: Vec<String> = self
            .history
            .iter()
            .filter(|w| self.selected_history.contains(*w))
            .map(|w| w.to_string())
            .collect();

        let deck_num = self.decks.len() + 1;
        let deck_id = format!("deck-{}", js_sys::Date::now() as u64);
        let deck_name = format!("生字本 #{}", deck_num);

        self.decks.push(VocabDeck {
            id: deck_id.clone(),
            name: deck_name,
            words,
        });

        self.selected_history.clear();
        self.selected_deck_id = Some(deck_id);
        self.active_tab = AppTab::Decks;
        self.deck_sub_mode = DeckSubMode::List;
        cx.notify();
    }

    fn current_deck_view_data(&self) -> (String, Vec<DeckWordRow>) {
        let Some(deck_id) = &self.selected_deck_id else {
            return (String::new(), Vec::new());
        };
        let Some(deck) = self.decks.iter().find(|d| &d.id == deck_id) else {
            return (String::new(), Vec::new());
        };
        let now_ts = (js_sys::Date::now() as u64) / 1000;
        let rows = deck
            .words
            .iter()
            .map(|w| {
                if let Some(prog) = self.progress.get(w) {
                    let is_due = prog.next_review_ts <= now_ts;
                    let stage_label = if prog.interval_days == 0 {
                        "新字 · 今日到期".into()
                    } else if is_due {
                        format!("間隔 {}天 · 今日到期", prog.interval_days).into()
                    } else {
                        let remain_days = ((prog.next_review_ts - now_ts) / 86_400).max(1);
                        format!("間隔 {}天 · {}天後複習", prog.interval_days, remain_days).into()
                    };
                    DeckWordRow {
                        word: w.clone(),
                        stage_label,
                        is_due,
                    }
                } else {
                    DeckWordRow {
                        word: w.clone(),
                        stage_label: "新字 · 今日到期".into(),
                        is_due: true,
                    }
                }
            })
            .collect();
        (deck.name.clone(), rows)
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
        let workspace_view = match self.active_tab {
            AppTab::Dictionary => dict::render(
                self.text_input.clone(),
                &self.history,
                self.current_card.as_ref(),
                self.peek_state.as_ref(),
                self.result_text.clone(),
                on_action.clone(),
            )
            .into_any_element(),
            AppTab::Decks => {
                let (deck_name, deck_rows) = self.current_deck_view_data();
                deck::render(
                    self.deck_sub_mode,
                    &self.decks,
                    self.selected_deck_id.as_deref(),
                    self.is_creating_deck,
                    &self.history,
                    &self.selected_history,
                    &deck_name,
                    &deck_rows,
                    &self.word_cache,
                    on_action.clone(),
                )
                .into_any_element()
            }
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x161618))
            .text_color(rgb(0xf2f2f5))
            .font_family("Noto Sans")
            .child(header::render_header(
                self.active_tab,
                self.decks.len(),
                on_action,
            ))
            .child(workspace_view)
    }
}
