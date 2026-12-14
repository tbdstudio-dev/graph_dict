use crate::deck::DeckView;
use crate::dict::HistorySidebar;
use crate::header::AppHeader;
use crate::local_db::{DbEvent, LocalDbClient, LocalGraphDb, WorkerCommand};
use crate::models::{ActiveSentenceGraph, AppTab, GraphViewMode, PeekState, UiAction, VocabPopup};
use crate::text_input::{SubmitEvent, TextInput};
use crate::{dict, ui};
use dict_server::WordCard;
use gpui::{App, Context, Entity, SharedString, Window, div, prelude::*, rgb};
use std::collections::HashMap;
use std::rc::Rc;

pub struct LexicalSearchView {
    pub active_tab: AppTab,
    pub text_input: Entity<TextInput>,
    pub result_text: SharedString,
    pub current_card: Option<WordCard>,
    pub peek_state: Option<PeekState>,
    pub hover_seq: usize,
    pub word_cache: HashMap<String, WordCard>,
    pub active_sentence: Option<ActiveSentenceGraph>,
    pub graph_mode: GraphViewMode,
    pub memory_db: Option<LocalGraphDb>,
    pub db_client: Entity<LocalDbClient>,
    pub header: Entity<AppHeader>,
    pub history_sidebar: Entity<HistorySidebar>,
    pub deck_view: Entity<DeckView>,
    _subscriptions: Vec<gpui::Subscription>,
}

impl LexicalSearchView {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text_input = Self::create_input("輸入單字並按 Enter 搜尋...", cx);

        let sub_text = cx.subscribe(&text_input, |this, _input, event: &SubmitEvent, cx| {
            this.trigger_search(event.0.clone(), cx);
        });

        // 1. 建立非同步 LocalDbClient Entity
        let db_client = cx.new(|cx| LocalDbClient::new(cx));

        // 2. 建立共用 on_action 回呼供各自治視圖使用
        let weak_self = cx.entity().downgrade();
        let on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)> =
            Rc::new(move |action, window, app| {
                let _ = weak_self.update(app, |this, cx| {
                    this.handle_action(action, window, cx);
                });
            });

        // 3. 建立三個完全自治的視圖 Entity：AppHeader、HistorySidebar、DeckView
        let header = cx.new(|cx| AppHeader::new(db_client.clone(), on_action.clone(), cx));
        let history_sidebar =
            cx.new(|cx| HistorySidebar::new(db_client.clone(), on_action.clone(), cx));
        let deck_view = cx.new(|cx| {
            DeckView::new(
                db_client.clone(),
                header.clone(),
                history_sidebar.clone(),
                on_action.clone(),
                cx,
            )
        });

        // 4. 訂閱 HistorySidebar 撈完歷史後的時間戳快照，同步給 LocalGraphDb
        let sub_hist = cx.subscribe(
            &history_sidebar,
            |this, _, ev: &crate::dict::history_sidebar::HistorySyncedEvent, _cx| {
                if let Some(db) = &mut this.memory_db {
                    db.sync_history_snapshots(&ev.0);
                }
            },
        );

        // 5. 監聽資料庫就緒或錯誤事件（DeckView / HistorySidebar / Header 各自會同步重載）
        let sub_db = cx.subscribe(&db_client, |this, _, event, cx| match event {
            DbEvent::Ready => {
                this.memory_db = Some(LocalGraphDb::new());
                if this.result_text.starts_with("⏳ 正在刪除") {
                    this.result_text = "🗑️ 本機記憶圖譜已重置".into();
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
            text_input,
            result_text: "請輸入單字並按 Enter 查詢".into(),
            current_card: None,
            peek_state: None,
            hover_seq: 0,
            word_cache: HashMap::new(),
            active_sentence: None,
            graph_mode: GraphViewMode::WordGraph,
            memory_db: Some(LocalGraphDb::new()),
            db_client,
            header,
            history_sidebar,
            deck_view,
            _subscriptions: vec![sub_text, sub_hist, sub_db],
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

    pub(crate) fn send_wal_event(&self, cmd: Option<WorkerCommand>, cx: &App) {
        if let Some(cmd) = cmd {
            self.db_client.read(cx).send(cmd);
        }
    }

    pub fn handle_action(&mut self, action: UiAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            UiAction::SwitchTab(tab) => {
                self.active_tab = tab;
                self.header.update(cx, |h, cx| h.set_active_tab(tab, cx));
                self.deck_view
                    .update(cx, |d, cx| d.set_active(tab == AppTab::Decks, cx));
                cx.notify();
            }
            UiAction::InspectWordInDict(word) => {
                self.header
                    .update(cx, |h, cx| h.set_active_tab(AppTab::Dictionary, cx));
                self.deck_view.update(cx, |d, cx| d.set_active(false, cx));
                self.trigger_search(word, cx);
            }
            UiAction::Dict(dict_act) => self.handle_dict_action(dict_act, window, cx),
            UiAction::Deck(deck_act) => {
                let card_hint = self.current_card.clone();
                self.deck_view.update(cx, |d, cx| {
                    d.handle_deck_action(deck_act, card_hint.as_ref(), window, cx);
                });
            }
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

        let (all_tags, popup_clone) = {
            let deck = self.deck_view.read(cx);
            (deck.all_tags(), deck.popup.clone())
        };

        let workspace_view = match self.active_tab {
            AppTab::Dictionary => {
                dict::render(self, &all_tags, on_action.clone(), cx).into_any_element()
            }
            AppTab::Decks => self.deck_view.clone().into_any_element(),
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
            .when_some(popup_clone.as_ref(), |d, popup| {
                let target_word = match popup {
                    VocabPopup::QuickTag(w)
                    | VocabPopup::ConfirmRemove(w)
                    | VocabPopup::SensePicker { word: w, .. } => w,
                };
                let target_item = self.deck_view.read(cx).get_item(target_word);
                d.child(ui::vocab_popup::render_vocab_popup(
                    popup,
                    target_item,
                    &all_tags,
                    on_action,
                ))
            })
    }
}
