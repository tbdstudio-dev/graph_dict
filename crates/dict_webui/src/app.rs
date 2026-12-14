use crate::memory_db::{MemoryEvent, UserMemoryDb};
use crate::models::{
    ActiveSentenceGraph, AppTab, DeckFilter, DeckSubMode, GraphViewMode, PeekState, UiAction,
    VocabItem, VocabPopup,
};
use crate::text_input::{SubmitEvent, TextInput};
use crate::{deck, dict, header, ui};
use dict_server::WordCard;
use gpui::{App, Context, Entity, SharedString, Window, div, prelude::*, rgb};
use js_sys::Uint8Array;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{ErrorEvent, MessageEvent, MessagePort, SharedWorker};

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
    pub storage_port: Option<MessagePort>,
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

        let storage_port = match SharedWorker::new("./worker_boot.js") {
            Ok(sw) => {
                let onerror = Closure::<dyn FnMut(ErrorEvent)>::new(move |err: ErrorEvent| {
                    web_sys::console::error_1(
                        &format!("SharedWorker 錯誤: {}", err.message()).into(),
                    );
                });
                sw.set_onerror(Some(onerror.as_ref().unchecked_ref()));
                onerror.forget();

                let port = sw.port();
                port.start();

                let weak_self = cx.entity().downgrade();
                let mut app_cx = cx.to_async();
                let mut initialized = false;

                let onmessage = Closure::<dyn FnMut(MessageEvent)>::new(move |ev: MessageEvent| {
                    if let Ok(arr) = ev.data().dyn_into::<Uint8Array>() {
                        let bytes = arr.to_vec();
                        if !initialized {
                            initialized = true;
                            if bytes.is_empty() {
                                return;
                            }
                            match UserMemoryDb::from_wal_bytes(&bytes) {
                                Ok((db, restored_vocab, restored_history)) => {
                                    let _ = weak_self.update(&mut app_cx, |app, cx| {
                                        app.memory_db = Some(db);
                                        app.vocab_book = restored_vocab;
                                        app.history =
                                            restored_history.into_iter().map(Into::into).collect();
                                        cx.notify();
                                    });
                                }
                                Err(err) => {
                                    web_sys::console::warn_1(
                                        &format!("還原 WAL 記憶庫失敗: {}", err).into(),
                                    );
                                }
                            }
                        } else if !bytes.is_empty() {
                            // 接收其他分頁廣播過來的單筆事件，實現多視窗即時狀態同步
                            let _ = weak_self.update(&mut app_cx, |app, cx| {
                                app.apply_remote_event_bytes(&bytes);
                                cx.notify();
                            });
                        }
                    }
                });

                port.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
                onmessage.forget();
                Some(port)
            }
            Err(err) => {
                web_sys::console::error_1(&format!("建立 SharedWorker 失敗: {:?}", err).into());
                None
            }
        };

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
            storage_port,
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

    /// 將單筆事件 Postcard 位元組傳送給 SharedWorker 做 O(1) 增量追加並廣播給其他分頁
    pub(crate) fn send_wal_event(&self, event_bytes: Option<Vec<u8>>) {
        let (Some(port), Some(bytes)) = (&self.storage_port, event_bytes) else {
            return;
        };
        let js_arr = Uint8Array::from(&bytes[..]);
        let _ = port.post_message(&js_arr);
    }

    /// 套用來自其他分頁的即時廣播事件
    fn apply_remote_event_bytes(&mut self, bytes: &[u8]) {
        let Ok(ev) = postcard::from_bytes::<MemoryEvent>(bytes) else {
            return;
        };
        match &ev {
            MemoryEvent::LookedUp { word, .. } => {
                let s: SharedString = word.clone().into();
                if !self.history.contains(&s) {
                    self.history.push(s);
                }
            }
            MemoryEvent::RemoveHistory { word, .. } => {
                self.history.retain(|h| !h.eq_ignore_ascii_case(word));
            }
            MemoryEvent::ClearHistory { .. } => {
                self.history.clear();
            }
            MemoryEvent::UpsertVocab { item, .. } => {
                self.vocab_book.insert(item.word.clone(), item.clone());
            }
            MemoryEvent::RemoveVocab { word, .. } => {
                self.vocab_book.remove(word);
            }
            _ => {}
        }
        if let Some(db) = &mut self.memory_db {
            db.apply_event(&ev);
        }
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
