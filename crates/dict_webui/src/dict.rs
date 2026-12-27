pub(crate) mod actions;
mod graph_panel;
pub mod history_sidebar;
mod peek_card;
mod pills;
mod sentence_graph;
mod toolbar;
mod vocabulary;

use crate::local_db::{DbEvent, LocalDbClient, LocalGraphDb, WorkerCommand};
use crate::models::{
    ActiveSentenceGraph, DictAction, GraphViewMode, PeekState, UiAction, VocabItem,
};
use crate::text_input::{SubmitEvent, TextInput};
use dict_protocol::WordCard;
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, SharedString,
    Subscription, Window, div, prelude::*, px, rgb, rgba,
};
pub use history_sidebar::HistorySidebar;
use std::collections::HashMap;
use std::rc::Rc;

/// DictView 向父層 LexicalView 發出的單向通知
pub enum DictEvent {
    CardFetched(WordCard),
    TagSubmitted { word: String, tag: String },
    SearchStarted,
}

impl EventEmitter<DictEvent> for DictView {}

fn new_input(placeholder: &'static str, cx: &mut Context<DictView>) -> Entity<TextInput> {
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

const DRAWER_AT: f32 = 1000.0;
const NARROW_AT: f32 = 600.0;

pub struct DictView {
    drawer_open: bool,
    drawer_focus: FocusHandle,
    sidebar_hidden: bool,
    show_graph: bool,
    pub db_client: Entity<LocalDbClient>,
    pub history_sidebar: Entity<HistorySidebar>,
    pub text_input: Entity<TextInput>,
    pub tag_input: Entity<TextInput>,
    pub result_text: SharedString,
    pub current_card: Option<WordCard>,
    pub peek_state: Option<PeekState>,
    pub hover_seq: usize,
    pub word_cache: HashMap<String, WordCard>,
    pub active_sentence: Option<ActiveSentenceGraph>,
    pub graph_mode: GraphViewMode,
    pub memory_db: Option<LocalGraphDb>,
    pub all_tags: Vec<String>,
    pub vocab_snapshot: HashMap<String, VocabItem>,
    pub tagging_word: Option<String>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
    _subscriptions: Vec<Subscription>,
}
impl DictView {
    pub fn new(
        db_client: Entity<LocalDbClient>,
        history_sidebar: Entity<HistorySidebar>,
        on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
        cx: &mut Context<Self>,
    ) -> Self {
        let text_input = new_input("輸入單字並按 Enter 搜尋...", cx);
        let tag_input = new_input("輸入標籤按 Enter...", cx);

        let sub_search = cx.subscribe(&text_input, |this, _input, event: &SubmitEvent, cx| {
            this.trigger_search(event.0.clone(), cx);
        });

        let sub_tag = cx.subscribe(&tag_input, |this, input, event: &SubmitEvent, cx| {
            let tag = event.0.trim().trim_start_matches('#').to_string();
            if let Some(word) = this.tagging_word.clone()
                && !tag.is_empty()
            {
                cx.emit(DictEvent::TagSubmitted { word, tag });
            }
            input.update(cx, |ti, cx| {
                ti.content = "".into();
                ti.selected_range = 0..0;
                ti.selection_reversed = false;
                ti.marked_range = None;
                cx.notify();
            });
        });

        let sub_hist = cx.subscribe(
            &history_sidebar,
            |this, _, ev: &history_sidebar::HistorySyncedEvent, _cx| {
                if let Some(db) = &mut this.memory_db {
                    db.sync_history_snapshots(&ev.0);
                }
            },
        );

        let sub_db = cx.subscribe(&db_client, |this, _, event, cx| match event {
            DbEvent::ResetDone => {
                this.memory_db = Some(LocalGraphDb::new());
                if this.result_text.starts_with("⏳ 正在刪除") {
                    this.result_text = "🗑️ 本機記憶圖譜已重置".into();
                }
                cx.notify();
            }
            DbEvent::Ready | DbEvent::DataChanged => {}
            DbEvent::Error(msg) => {
                this.result_text = SharedString::from(format!("⚠️ 本機圖譜錯誤: {msg}"));
                cx.notify();
            }
        });

        let close = cx.subscribe(
            &history_sidebar,
            |this, _, _: &history_sidebar::CloseHistory, cx| {
                this.drawer_open = false;
                cx.notify();
            },
        );
        Self {
            drawer_focus: cx.focus_handle(),
            drawer_open: false,
            sidebar_hidden: false,
            show_graph: false,
            db_client,
            history_sidebar,
            text_input,
            tag_input,
            result_text: "請輸入單字並按 Enter 查詢".into(),
            current_card: None,
            peek_state: None,
            hover_seq: 0,
            word_cache: HashMap::new(),
            active_sentence: None,
            graph_mode: GraphViewMode::WordGraph,
            memory_db: Some(LocalGraphDb::new()),
            all_tags: Vec::new(),
            vocab_snapshot: HashMap::new(),
            tagging_word: None,
            on_action,
            _subscriptions: vec![close, sub_search, sub_tag, sub_hist, sub_db],
        }
    }

    fn on_search_word(&self) -> impl Fn(&String, &mut Window, &mut App) + 'static {
        let on_act = self.on_action.clone();
        move |w: &String, win: &mut Window, cx: &mut App| {
            on_act(UiAction::Dict(DictAction::SearchWord(w.clone())), win, cx);
        }
    }

    fn on_hover_word(&self) -> impl Fn(&Option<String>, &mut Window, &mut App) + 'static {
        let on_act = self.on_action.clone();
        move |w: &Option<String>, win: &mut Window, cx: &mut App| {
            on_act(UiAction::Dict(DictAction::HoverWord(w.clone())), win, cx);
        }
    }

    fn render_body(&self, narrow: bool) -> Vec<gpui::AnyElement> {
        let Some(card) = self.current_card.as_ref() else {
            return vec![
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_base()
                    .text_color(rgb(0x9a9aa6))
                    .px_4()
                    .child(if narrow {
                        "輸入英文單字並按 Enter 查詢"
                    } else {
                        "在上方輸入英文單字並按 Enter，即可展開詞彙圖譜與完整解析"
                    })
                    .into_any_element(),
            ];
        };

        let vocab_item = self.vocab_snapshot.get(&card.word);
        let is_tagging_this = self.tagging_word.as_deref() == Some(card.word.as_str());
        let is_sentence_mode =
            self.graph_mode == GraphViewMode::SentenceGraph && self.active_sentence.is_some();

        let mut panes = Vec::new();
        if !narrow || self.show_graph {
            let top_canvas = if let Some(sent_graph) = self.active_sentence.as_ref()
                && is_sentence_mode
            {
                sentence_graph::render_sentence_graph(
                    sent_graph,
                    self.peek_state.as_ref(),
                    Rc::new(self.on_search_word()),
                    self.on_action.clone(),
                )
                .into_any_element()
            } else {
                graph_panel::render_graph_panel(
                    card,
                    narrow,
                    self.peek_state.as_ref(),
                    Rc::new(self.on_search_word()),
                    Rc::new(self.on_hover_word()),
                )
                .into_any_element()
            };

            if narrow {
                return vec![
                    div()
                        .id("narrow-graph")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(top_canvas)
                        .into_any_element(),
                ];
            }
            panes.push(top_canvas);
        }
        let vocab_pane = vocabulary::render_vocabulary(
            card,
            narrow,
            vocab_item,
            &self.all_tags,
            is_tagging_this,
            self.tag_input.clone(),
            Rc::new(self.on_hover_word()),
            self.on_action.clone(),
        )
        .into_any_element();

        panes.push(vocab_pane);
        panes
    }

    pub(crate) fn send_db_cmd(&self, cmd: Option<WorkerCommand>, cx: &App) {
        if let Some(cmd) = cmd {
            self.db_client.read(cx).send(cmd);
        }
    }

    pub fn sync_vocab_snapshot(
        &mut self,
        all_tags: Vec<String>,
        vocab_snapshot: HashMap<String, VocabItem>,
        tagging_word: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.all_tags = all_tags;
        self.vocab_snapshot = vocab_snapshot;
        self.tagging_word = tagging_word;
        cx.notify();
    }
}

impl Render for DictView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = window.viewport_size().width;
        let drawer = width < px(DRAWER_AT);
        let narrow = width < px(NARROW_AT);
        if !drawer {
            self.drawer_open = false;
        }
        let pinned = !drawer && !self.sidebar_hidden;
        let available = if pinned { width - px(240.) } else { width };
        div()
            .relative()
            .min_h_0()
            .flex_1()
            .w_full()
            .flex()
            .flex_row()
            .overflow_hidden()
            .when(pinned, |d| d.child(self.history_sidebar.clone()))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .min_w_0()
                    .child(self.render_search_bar(drawer, narrow, available < px(1150.), cx))
                    .children(self.render_body(narrow)),
            )
            .when(self.drawer_open, |root| {
                root.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .occlude()
                        .track_focus(&self.drawer_focus)
                        .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                            if e.keystroke.key == "escape" {
                                this.drawer_open = false;
                                cx.stop_propagation();
                                cx.notify();
                            }
                        }))
                        .child(self.history_sidebar.clone())
                        .child(div().flex_1().h_full().bg(rgba(0x00000088)).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.drawer_open = false;
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )),
                )
            })
    }
}
