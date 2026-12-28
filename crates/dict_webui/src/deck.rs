mod actions;
pub mod deck_view;
pub mod practice_view;
mod snapshot;

use crate::dict::HistorySidebar;
use crate::header::AppHeader;
use crate::local_db::{
    DbEvent, LocalDbClient, LocalGraphDb, await_deck_vocab_book, start_deck_queries,
};
use crate::models::{DeckState, DeckSubMode, UiAction, VocabItem, VocabPopup, VocabToast};
pub use deck_view::DeckListView;
use dict_protocol::WordCard;
use gpui::{App, Context, Entity, Subscription, Window, prelude::*};
pub use practice_view::PracticeView;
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
    pub toast: Option<VocabToast>,
    next_toast_id: u64,
    pub word_cache: HashMap<String, WordCard>,
    has_loaded: bool,
    is_active_tab: bool,
    pub(crate) list_view: Entity<DeckListView>,
    practice_view: Entity<PracticeView>,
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
        let sub_db = cx.subscribe(&db, |this, _, event, cx| match event {
            DbEvent::Ready => {
                if !this.has_loaded {
                    this.reload_from_db(cx);
                }
            }
            DbEvent::DataChanged => {
                this.reload_from_db(cx);
            }
            DbEvent::ResetDone => {
                this.graph_db = LocalGraphDb::new();
                this.vocab_book.clear();
                this.state.tagging_word = None;
                this.state.editing_field = None;
                this.popup = None;
                this.toast = None;
                this.has_loaded = false;
                this.reload_from_db(cx);
                cx.notify();
            }
            DbEvent::Error(_) => {}
        });

        let deck_entity = cx.entity();
        let list_view = cx.new(|cx| DeckListView::new(deck_entity.clone(), on_action.clone(), cx));
        let practice_view = cx.new(|cx| PracticeView::new(deck_entity, on_action, cx));

        Self {
            db,
            header,
            sidebar,
            graph_db: LocalGraphDb::new(),
            vocab_book: HashMap::new(),
            state: DeckState::default(),
            popup: None,
            toast: None,
            next_toast_id: 0,
            word_cache: HashMap::new(),
            has_loaded: false,
            is_active_tab: false,
            list_view,
            practice_view,
            _subscriptions: vec![sub_db],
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

    pub(crate) fn show_added_toast(&mut self, word: String, cx: &mut Context<Self>) {
        self.next_toast_id = self.next_toast_id.wrapping_add(1);
        let id = self.next_toast_id;
        self.toast = Some(VocabToast { id, word });
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(4))
                .await;
            let _ = this.update(cx, |deck, cx| {
                if deck.toast.as_ref().is_some_and(|t| t.id == id) {
                    deck.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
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
            DeckSubMode::List => self.list_view.clone().into_any_element(),
            DeckSubMode::Practice => self.practice_view.clone().into_any_element(),
        }
    }
}
