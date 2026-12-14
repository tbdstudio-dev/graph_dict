use crate::dict::HistorySidebar;
use crate::header::AppHeader;
use crate::local_db::{
    DbEvent, LocalDbClient, LocalGraphDb, WorkerCommand, await_deck_vocab_book, start_deck_queries,
};
use crate::models::{
    ActiveSentenceGraph, AppTab, DeckState, DeckSubMode, GraphViewMode, PeekState, UiAction,
    VocabItem, VocabPopup,
};
use crate::text_input::{SubmitEvent, TextInput};
use crate::{deck, dict, ui};
use dict_server::WordCard;
use gpui::{App, Context, Entity, SharedString, Window, div, prelude::*, rgb};
use std::collections::HashMap;
use std::rc::Rc;

pub struct LexicalSearchView {
    pub active_tab: AppTab,
    pub deck: DeckState,
    pub text_input: Entity<TextInput>,
    pub tag_input: Entity<TextInput>,
    pub vocab_popup: Option<VocabPopup>,
    pub result_text: SharedString,
    pub current_card: Option<WordCard>,
    pub peek_state: Option<PeekState>,
    pub hover_seq: usize,
    pub word_cache: HashMap<String, WordCard>,
    pub vocab_book: HashMap<String, VocabItem>,
    pub active_sentence: Option<ActiveSentenceGraph>,
    pub graph_mode: GraphViewMode,
    pub memory_db: Option<LocalGraphDb>,
    pub db_client: Entity<LocalDbClient>,
    pub header: Entity<AppHeader>,
    pub history_sidebar: Entity<HistorySidebar>,
    _subscriptions: Vec<gpui::Subscription>,
}

impl LexicalSearchView {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text_input = Self::create_input("輸入單字並按 Enter 搜尋...", cx);
        let tag_input = Self::create_input("輸入標籤按 Enter...", cx);

        let sub_text = cx.subscribe(&text_input, |this, _input, event: &SubmitEvent, cx| {
            this.trigger_search(event.0.clone(), cx);
        });

        let sub_tag = cx.subscribe(&tag_input, |this, input, event: &SubmitEvent, cx| {
            this.submit_deck_inline_input(&event.0, input, cx);
        });

        // 1. 建立非同步 LocalDbClient Entity
        let db_client = cx.new(|cx| LocalDbClient::new(cx));

        // 2. 建立共用 on_action 回呼供 Header / HistorySidebar 與各子視圖使用
        let weak_self = cx.entity().downgrade();
        let on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)> =
            Rc::new(move |action, window, app| {
                let _ = weak_self.update(app, |this, cx| {
                    this.handle_action(action, window, cx);
                });
            });

        // 3. 建立自驅動查詢的 AppHeader 與 HistorySidebar Entity
        let header = cx.new(|cx| AppHeader::new(db_client.clone(), on_action.clone(), cx));
        let history_sidebar =
            cx.new(|cx| HistorySidebar::new(db_client.clone(), on_action.clone(), cx));

        // 4. 訂閱 HistorySidebar 撈完歷史後的時間戳快照，同步給 LocalGraphDb
        let sub_hist = cx.subscribe(
            &history_sidebar,
            |this, _, ev: &crate::dict::history_sidebar::HistorySyncedEvent, _cx| {
                if let Some(db) = &mut this.memory_db {
                    db.sync_history_snapshots(&ev.0);
                }
            },
        );

        // 5. 監聽資料庫就緒或錯誤事件
        let sub_db = cx.subscribe(&db_client, |this, _, event, cx| match event {
            DbEvent::Ready => {
                this.memory_db = Some(LocalGraphDb::new());
                this.vocab_book.clear();
                this.deck.tagging_word = None;
                this.vocab_popup = None;
                if this.result_text.starts_with("⏳ 正在刪除") {
                    this.result_text = "🗑️ 本機記憶圖譜已重置".into();
                }
                if this.active_tab == AppTab::Decks {
                    this.load_deck_on_demand(cx);
                }
                cx.notify();
            }
            DbEvent::Error(msg) => {
                this.result_text = SharedString::from(format!("⚠️ 本機圖譜錯誤: {msg}"));
                cx.notify();
            }
        });

        Self {
            active_tab: AppTab::Dictionary,
            deck: DeckState::default(),
            text_input,
            tag_input,
            vocab_popup: None,
            result_text: "請輸入單字並按 Enter 查詢".into(),
            current_card: None,
            peek_state: None,
            hover_seq: 0,
            word_cache: HashMap::new(),
            vocab_book: HashMap::new(),
            active_sentence: None,
            graph_mode: GraphViewMode::WordGraph,
            memory_db: Some(LocalGraphDb::new()),
            db_client,
            header,
            history_sidebar,
            _subscriptions: vec![sub_text, sub_tag, sub_hist, sub_db],
        }
    }

    pub fn load_deck_on_demand(&mut self, cx: &mut Context<Self>) {
        let batch = start_deck_queries(self.db_client.read(cx));
        cx.spawn(async move |this, cx| {
            let vocab = await_deck_vocab_book(batch).await;
            let _ = this.update(cx, |app, cx| {
                if let Some(db) = &mut app.memory_db {
                    db.sync_vocab_snapshots(&vocab);
                }
                app.vocab_book = vocab;
                cx.notify();
            });
        })
        .detach();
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

    pub(crate) fn send_wal_event(&self, cmd: Option<WorkerCommand>, cx: &App) {
        if let Some(cmd) = cmd {
            self.db_client.read(cx).send(cmd);
        }
    }

    pub fn handle_action(&mut self, action: UiAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            UiAction::SwitchTab(tab) => {
                self.active_tab = tab;
                self.deck.sub_mode = DeckSubMode::List;
                self.deck.tagging_word = None;
                self.vocab_popup = None;
                self.header.update(cx, |h, cx| h.set_active_tab(tab, cx));
                if tab == AppTab::Decks {
                    self.load_deck_on_demand(cx);
                }
                cx.notify();
            }
            UiAction::InspectWordInDict(word) => {
                self.header
                    .update(cx, |h, cx| h.set_active_tab(AppTab::Dictionary, cx));
                self.trigger_search(word, cx);
            }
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
                self.send_wal_event(Some(WorkerCommand::Reset), cx);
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
            .child(self.header.clone())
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
