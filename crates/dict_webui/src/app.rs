use crate::memory_db::UserMemoryDb;
use crate::models::{
    ActiveSentenceGraph, AppTab, DeckFilter, DeckSubMode, GraphViewMode, PeekState, UiAction,
    VocabItem, VocabPopup,
};
use crate::opfs;
use crate::text_input::{SubmitEvent, TextInput};
use crate::{deck, dict, header, ui};
use dict_server::WordCard;
use gpui::{App, Context, Entity, SharedString, Window, div, prelude::*, rgb};
use std::collections::HashMap;
use std::rc::Rc;

const MEMORY_FILE: &str = "lexical_memory.postcard";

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
    pub active_sentence: Option<ActiveSentenceGraph>,
    pub graph_mode: GraphViewMode,
    pub memory_db: Option<UserMemoryDb>,
}

impl LexicalSearchView {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text_input = Self::create_input("輸入單字並按 Enter 搜尋...", cx);
        let tag_input = Self::create_input("輸入標籤按 Enter...", cx);

        cx.subscribe(&text_input, |this, _input, event: &SubmitEvent, cx| {
            this.trigger_search(event.0.clone(), cx);
        })
        .detach();

        cx.subscribe(&tag_input, |this, input, event: &SubmitEvent, cx| {
            this.submit_tag_input(&event.0, input, cx);
        })
        .detach();

        // 啟動時從瀏覽器 OPFS 非同步還原使用者記憶庫、單字本與歷史紀錄
        cx.spawn(async move |this, cx| {
            if let Ok(Some(bytes)) = opfs::load_bytes(MEMORY_FILE).await {
                match UserMemoryDb::from_opfs_bytes(&bytes) {
                    Ok((db, restored_vocab, restored_history)) => {
                        let _ = this.update(cx, |app, cx| {
                            app.memory_db = Some(db);
                            app.vocab_book = restored_vocab;
                            app.history = restored_history.into_iter().map(Into::into).collect();
                            cx.notify();
                        });
                    }
                    Err(err) => {
                        web_sys::console::warn_1(&format!("還原記憶庫失敗: {}", err).into());
                    }
                }
            }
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
            graph_mode: GraphViewMode::WordGraph,
            memory_db: UserMemoryDb::new().ok(),
        }
    }

    fn create_input(placeholder: &'static str, cx: &mut Context<Self>) -> Entity<TextInput> {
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

    /// 序列化目前記憶庫並背景非同步寫入 OPFS
    pub(crate) fn persist_memory(&self, cx: &mut Context<Self>) {
        let Some(db) = &self.memory_db else {
            return;
        };
        let Ok(bytes) = db.to_opfs_bytes() else {
            return;
        };
        cx.spawn(async move |_this, _cx| {
            if let Err(err) = opfs::save_bytes(MEMORY_FILE, &bytes).await {
                web_sys::console::error_1(&format!("OPFS 存檔失敗: {}", err).into());
            }
        })
        .detach();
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
            UiAction::InspectWordInDict(word) => self.trigger_search(word, cx),
            UiAction::Dict(dict_act) => self.handle_dict_action(dict_act, window, cx),
            UiAction::Deck(deck_act) => self.handle_deck_action(deck_act, window, cx),
            UiAction::ExpandSentence { sent_id, text } => {
                self.expand_tokens(sent_id, text, false, cx);
            }
            UiAction::ExpandSense { sense_id, text } => {
                self.expand_tokens(sense_id, text, true, cx);
            }
            UiAction::SetGraphViewMode(mode) => {
                if mode == GraphViewMode::WordGraph || self.active_sentence.is_some() {
                    self.graph_mode = mode;
                    cx.notify();
                }
            }
            UiAction::CloseSentenceGraph => {
                self.active_sentence = None;
                self.graph_mode = GraphViewMode::WordGraph;
                cx.notify();
            }
        }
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
            AppTab::Dictionary => {
                dict::render(self, &all_tags, on_action.clone()).into_any_element()
            }
            AppTab::Decks => deck::render(self, on_action.clone()).into_any_element(),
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
                    on_action,
                ))
            })
    }
}
