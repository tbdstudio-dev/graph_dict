use crate::crossword::CrosswordView;
use crate::deck::DeckView;
use crate::dict::{DictEvent, DictView, HistorySidebar};
use crate::header::AppHeader;
use crate::local_db::{LocalDbClient, WorkerCommand};
use crate::models::{AppTab, GraphViewMode, UiAction, VocabPopup};
use crate::ui;
use gpui::{App, Context, Entity, Subscription, Window, div, prelude::*, rgb};
use std::rc::Rc;

pub struct LexicalView {
    pub active_tab: AppTab,
    pub db_client: Entity<LocalDbClient>,
    pub header: Entity<AppHeader>,
    pub dict_view: Entity<DictView>,
    crossword: Entity<CrosswordView>,
    pub deck_view: Entity<DeckView>,
    _subscriptions: Vec<Subscription>,
}

impl LexicalView {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let db_client = cx.new(|cx| LocalDbClient::new(cx));

        let weak_self = cx.entity().downgrade();
        let on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)> =
            Rc::new(move |action, window, app| {
                let _ = weak_self.update(app, |this, cx| {
                    this.handle_action(action, window, cx);
                });
            });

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
        let inspect = on_action.clone();
        let crossword = cx.new(|_| {
            CrosswordView::new(Rc::new(move |word, w, cx| {
                inspect(UiAction::InspectWordInDict(word), w, cx)
            }))
        });
        let dict_view =
            cx.new(|cx| DictView::new(db_client.clone(), history_sidebar, on_action, cx));

        let sub_dict = cx.subscribe(&dict_view, |this, _, ev: &DictEvent, cx| match ev {
            DictEvent::CardFetched(card) => {
                this.deck_view.update(cx, |d, _| d.cache_card(card.clone()));
            }
            DictEvent::TagSubmitted { word, tag } => {
                this.deck_view.update(cx, |d, cx| {
                    d.commit_tag(word, tag.clone(), cx);
                });
            }
            DictEvent::SearchStarted => {
                this.deck_view.update(cx, |d, _| {
                    d.state.tagging_word = None;
                    d.popup = None;
                });
            }
        });

        let sub_deck = cx.observe(&deck_view, |this, deck, cx| {
            let (tags, items, tagging) = {
                let d = deck.read(cx);
                (
                    d.all_tags(),
                    d.vocab_book.clone(),
                    d.state.tagging_word.clone(),
                )
            };
            this.dict_view.update(cx, |dict, cx| {
                dict.sync_vocab_snapshot(tags, items, tagging, cx);
            });
        });

        Self {
            active_tab: AppTab::Dictionary,
            db_client,
            header,
            dict_view,
            deck_view,
            crossword,
            _subscriptions: vec![sub_dict, sub_deck],
        }
    }

    pub(crate) fn send_db_cmd(&self, cmd: Option<WorkerCommand>, cx: &App) {
        if let Some(cmd) = cmd {
            self.db_client.read(cx).send(cmd);
        }
    }

    pub fn handle_action(&mut self, action: UiAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            UiAction::SwitchTab(tab) => {
                if tab == AppTab::Crossword {
                    self.crossword.update(cx, |game, cx| game.start(cx));
                }
                self.active_tab = tab;
                self.header.update(cx, |h, cx| h.set_active_tab(tab, cx));
                self.deck_view
                    .update(cx, |d, cx| d.set_active(tab == AppTab::Decks, cx));
                cx.notify();
            }
            UiAction::InspectWordInDict(word) => {
                self.active_tab = AppTab::Dictionary;
                self.header
                    .update(cx, |h, cx| h.set_active_tab(AppTab::Dictionary, cx));
                self.deck_view.update(cx, |d, cx| d.set_active(false, cx));
                self.dict_view
                    .update(cx, |dict, cx| dict.trigger_search(word, cx));
                cx.notify();
            }
            UiAction::Dict(dict_act) => {
                self.dict_view
                    .update(cx, |dict, cx| dict.handle_dict_action(dict_act, window, cx));
            }
            UiAction::Deck(deck_act) => {
                let card_hint = self.dict_view.read(cx).current_card.clone();
                self.deck_view.update(cx, |d, cx| {
                    d.handle_deck_action(deck_act, card_hint.as_ref(), window, cx);
                });
            }
            UiAction::ExpandSentence { sent_id, text } => {
                self.dict_view
                    .update(cx, |dict, cx| dict.expand_tokens(sent_id, text, false, cx));
            }
            UiAction::ExpandSense { sense_id, text } => {
                self.dict_view
                    .update(cx, |dict, cx| dict.expand_tokens(sense_id, text, true, cx));
            }
            UiAction::SetGraphViewMode(mode) => {
                self.dict_view.update(cx, |dict, cx| {
                    if mode == GraphViewMode::WordGraph || dict.active_sentence.is_some() {
                        dict.graph_mode = mode;
                        cx.notify();
                    }
                });
            }
            UiAction::CloseSentenceGraph => {
                self.dict_view.update(cx, |dict, cx| {
                    dict.active_sentence = None;
                    dict.graph_mode = GraphViewMode::WordGraph;
                    cx.notify();
                });
            }
            UiAction::ResetGraphDb => {
                self.dict_view.update(cx, |dict, cx| {
                    dict.result_text = "⏳ 正在刪除本機 .graph 並重置...".into();
                    cx.notify();
                });
                self.send_db_cmd(Some(WorkerCommand::Reset), cx);
            }
        }
    }
}

impl Render for LexicalView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak_self = cx.entity().downgrade();
        let on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)> =
            Rc::new(move |action, window, cx| {
                let _ = weak_self.update(cx, |this, cx| {
                    this.handle_action(action, window, cx);
                });
            });

        let (all_tags, popup_clone, toast_clone) = {
            let deck = self.deck_view.read(cx);
            (deck.all_tags(), deck.popup.clone(), deck.toast.clone())
        };

        let workspace_view = match self.active_tab {
            AppTab::Dictionary => self.dict_view.clone().into_any_element(),
            AppTab::Crossword => self.crossword.clone().into_any_element(),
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
                    | VocabPopup::Reviews(w)
                    | VocabPopup::ConfirmRemove(w)
                    | VocabPopup::SensePicker { word: w, .. }
                    | VocabPopup::SensePosPicker { word: w, .. } => w,
                };
                let target_item = self.deck_view.read(cx).get_item(target_word);
                d.child(ui::vocab_popup::render_vocab_popup(
                    popup,
                    target_item,
                    &all_tags,
                    on_action.clone(),
                ))
            })
            .when(popup_clone.is_none(), |d| {
                d.when_some(toast_clone.as_ref(), |d, toast| {
                    d.child(ui::vocab_popup::render_vocab_toast(
                        toast,
                        on_action.clone(),
                    ))
                })
            })
    }
}
