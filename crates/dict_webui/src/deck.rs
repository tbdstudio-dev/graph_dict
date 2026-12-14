mod actions;
pub mod deck_view;
pub mod practice_view;
mod snapshot;
mod table_row;

use crate::dict::HistorySidebar;
use crate::header::AppHeader;
use crate::local_db::{
    DbEvent, LocalDbClient, LocalGraphDb, await_deck_vocab_book, start_deck_queries,
};
use crate::models::{DeckState, DeckSubMode, UiAction, VocabItem, VocabPopup};
use crate::text_input::{SubmitEvent, TextInput};
use dict_server::WordCard;
use gpui::{App, Context, Entity, Subscription, Window, prelude::*};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

pub struct DeckView {
    db: Entity<LocalDbClient>,
    header: Entity<AppHeader>,
    sidebar: Entity<HistorySidebar>,
    graph_db: LocalGraphDb,
    pub vocab_book: HashMap<String, VocabItem>,
    pub state: DeckState,
    pub popup: Option<VocabPopup>,
    pub tag_input: Entity<TextInput>,
    pub word_cache: HashMap<String, WordCard>,
    has_loaded: bool,
    is_active_tab: bool,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
    _subscriptions: Vec<Subscription>,
}

impl DeckView {
    pub fn new(
        db: Entity<LocalDbClient>,
        header: Entity<AppHeader>,
        sidebar: Entity<HistorySidebar>,
        on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
        cx: &mut Context<Self>,
    ) -> Self {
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

        let sub_tag = cx.subscribe(&tag_input, |this, input, event: &SubmitEvent, cx| {
            this.submit_inline_input(&event.0, input, cx);
        });

        let sub_db = cx.subscribe(&db, |this, _, event, cx| {
            if matches!(event, DbEvent::Ready) {
                this.graph_db = LocalGraphDb::new();
                this.vocab_book.clear();
                this.state.tagging_word = None;
                this.popup = None;
                this.has_loaded = false;
                if this.is_active_tab {
                    this.reload_from_db(cx);
                }
                cx.notify();
            }
        });

        Self {
            db,
            header,
            sidebar,
            graph_db: LocalGraphDb::new(),
            vocab_book: HashMap::new(),
            state: DeckState::default(),
            popup: None,
            tag_input,
            word_cache: HashMap::new(),
            has_loaded: false,
            is_active_tab: false,
            on_action,
            _subscriptions: vec![sub_tag, sub_db],
        }
    }

    /// 切換分頁時呼叫：若尚未載入過單字本，立刻向 LocalDbClient 按需查詢（deck -> query -> load）
    pub fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        self.is_active_tab = active;
        if active {
            self.state.sub_mode = DeckSubMode::List;
            self.state.tagging_word = None;
            self.popup = None;
            if !self.has_loaded && self.db.read(cx).is_ready() {
                self.reload_from_db(cx);
            }
        }
        cx.notify();
    }

    pub fn reload_from_db(&mut self, cx: &mut Context<Self>) {
        let batch = start_deck_queries(self.db.read(cx));
        cx.spawn(async move |this, cx| {
            let vocab = await_deck_vocab_book(batch).await;
            let _ = this.update(cx, |deck, cx| {
                deck.graph_db.sync_vocab_snapshots(&vocab);
                deck.vocab_book = vocab;
                deck.has_loaded = true;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn cache_card(&mut self, card: WordCard) {
        self.word_cache.insert(card.word.clone(), card);
    }

    pub fn get_item(&self, word: &str) -> Option<&VocabItem> {
        self.vocab_book.get(word)
    }

    pub fn all_tags(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for item in self.vocab_book.values() {
            for t in &item.tags {
                set.insert(t.clone());
            }
        }
        set.into_iter().collect()
    }
}

impl Render for DeckView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        match self.state.sub_mode {
            DeckSubMode::List => deck_view::render(
                &self.vocab_book,
                &self.state,
                actions::current_day(),
                self.tag_input.clone(),
                self.on_action.clone(),
            )
            .into_any_element(),
            DeckSubMode::Practice => {
                practice_view::render(self.on_action.clone()).into_any_element()
            }
        }
    }
}
