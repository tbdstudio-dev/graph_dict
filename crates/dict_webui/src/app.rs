use crate::memory_db::{INIT_QUERY_ID, UserMemoryDb, WorkerCommand, WorkerResponse};
use crate::models::{
    ActiveSentenceGraph, AppTab, DeckState, DeckSubMode, GraphViewMode, PeekState, UiAction,
    VocabItem, VocabPopup,
};
use crate::text_input::{SubmitEvent, TextInput};
use crate::{deck, dict, header, ui};
use dict_server::WordCard;
use gpui::{App, Context, Entity, SharedString, Window, div, prelude::*, rgb};
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{MessageEvent, Worker};

pub struct LexicalSearchView {
    pub active_tab: AppTab,
    pub deck: DeckState,
    pub text_input: Entity<TextInput>,
    pub tag_input: Entity<TextInput>,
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
    pub storage_worker: Option<Worker>,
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
            this.submit_deck_inline_input(&event.0, input, cx);
        })
        .detach();

        let storage_worker = match Worker::new("./worker_boot.js") {
            Ok(worker) => {
                let weak_self = cx.entity().downgrade();
                let mut app_cx = cx.to_async();
                let worker_clone = worker.clone();

                let onmessage = Closure::<dyn FnMut(MessageEvent)>::new(move |ev: MessageEvent| {
                    let Some(raw_str) = ev.data().as_string() else {
                        return;
                    };
                    let Ok(resp) = serde_json::from_str::<WorkerResponse>(&raw_str) else {
                        return;
                    };
                    match resp {
                        WorkerResponse::Ready => {
                            web_sys::console::log_1(&format!("Worker response ready").into());
                            let init_cmd = WorkerCommand::Query {
                                request_id: INIT_QUERY_ID,
                                datalog: UserMemoryDb::build_init_query(),
                            };
                            if let Ok(json) = serde_json::to_string(&init_cmd) {
                                let _ = worker_clone.post_message(&JsValue::from_str(&json));
                            }
                        }
                        WorkerResponse::QueryResult { request_id, json }
                            if request_id == INIT_QUERY_ID =>
                        {
                            web_sys::console::log_1(
                                &format!("📥 主執行緒收到初始 JSON: {}", json).into(),
                            );
                            let _ = weak_self.update(&mut app_cx, |app, cx| {
                                if let Some(db) = &mut app.memory_db {
                                    let (vocab, hist) = db.restore_from_query_json(&json);
                                    web_sys::console::log_1(
                                        &format!(
                                            "✅ 還原完成：單字本 {} 筆，歷史 {} 筆",
                                            vocab.len(),
                                            hist.len()
                                        )
                                        .into(),
                                    );
                                    app.vocab_book = vocab;
                                    app.history = hist.into_iter().map(Into::into).collect();
                                    cx.notify();
                                }
                            });
                        }
                        WorkerResponse::OpenError { message } => {
                            web_sys::console::error_1(
                                &format!(
                                    "Minigraf OPFS 開啟失敗（可能已在其他分頁開啟）: {}",
                                    message
                                )
                                .into(),
                            );
                        }
                        WorkerResponse::ExecError { message } => {
                            web_sys::console::warn_1(
                                &format!("Minigraf 執行警告: {}", message).into(),
                            );
                        }
                        WorkerResponse::ResetDone => {
                            let _ = weak_self.update(&mut app_cx, |app, cx| {
                                app.memory_db = Some(UserMemoryDb::new());
                                app.vocab_book.clear();
                                app.history.clear();
                                app.deck.tagging_word = None;
                                app.deck.editing_field = None;
                                app.vocab_popup = None;
                                app.result_text = "🗑️ 本機記憶圖譜已重置".into();
                                cx.notify();
                            });
                        }
                        _ => {}
                    }
                });

                worker.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
                onmessage.forget();

                Some(worker)
            }
            Err(err) => {
                web_sys::console::error_1(&format!("建立 DedicatedWorker 失敗: {:?}", err).into());
                None
            }
        };

        Self {
            active_tab: AppTab::Dictionary,
            deck: DeckState::default(),
            text_input,
            tag_input,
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
            memory_db: Some(UserMemoryDb::new()),
            storage_worker,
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

    pub(crate) fn send_wal_event(&self, cmd: Option<WorkerCommand>) {
        let (Some(worker), Some(cmd)) = (&self.storage_worker, cmd) else {
            return;
        };
        if let Ok(json) = serde_json::to_string(&cmd) {
            let _ = worker.post_message(&JsValue::from_str(&json));
        }
    }

    pub fn handle_action(&mut self, action: UiAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            UiAction::SwitchTab(tab) => {
                self.active_tab = tab;
                self.deck.sub_mode = DeckSubMode::List;
                self.deck.tagging_word = None;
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
            UiAction::ResetGraphDb => {
                self.result_text = "⏳ 正在刪除本機 .graph 並重置...".into();
                self.send_wal_event(Some(WorkerCommand::Reset));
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
                    VocabPopup::QuickTag(w)
                    | VocabPopup::ConfirmRemove(w)
                    | VocabPopup::SensePicker { word: w, .. } => w,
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
