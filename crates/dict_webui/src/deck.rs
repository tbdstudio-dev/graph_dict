mod deck_sidebar;
pub mod deck_view;
mod practice_view;

use crate::models::{AppTab, DeckAction, DeckSubMode, UiAction, VocabDeck, WordCardData};
use deck_view::DeckWordRow;
use gpui::{App, SharedString, Window, div, prelude::*, rgb};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[allow(clippy::too_many_arguments)]
pub fn render(
    sub_mode: DeckSubMode,
    decks: &[VocabDeck],
    selected_deck_id: Option<&str>,
    is_creating_deck: bool,
    history: &[SharedString],
    selected_history: &HashSet<SharedString>,
    deck_name: &str,
    deck_rows: &[DeckWordRow],
    word_cache: &HashMap<String, WordCardData>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let right_pane = match sub_mode {
        DeckSubMode::List => {
            if selected_deck_id.is_none() || deck_name.is_empty() {
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(0x1b1b1f))
                    .text_sm()
                    .text_color(rgb(0x9a9aa6))
                    .child("請從左側選擇一本單字本檢視內容，或點擊「＋ 新增」建立單字本")
                    .into_any_element()
            } else {
                let a_start = on_action.clone();
                let a_back = on_action.clone();
                let a_inspect = on_action.clone();
                let a_remove = on_action.clone();

                deck_view::render(
                    deck_name,
                    deck_rows,
                    word_cache,
                    move |win, cx| a_start(UiAction::Deck(DeckAction::StartPractice), win, cx),
                    move |win, cx| a_back(UiAction::SwitchTab(AppTab::Dictionary), win, cx),
                    move |w, win, cx| a_inspect(UiAction::InspectWordInDict(w.clone()), win, cx),
                    move |w, win, cx| {
                        a_remove(UiAction::Deck(DeckAction::RemoveWord(w.clone())), win, cx)
                    },
                )
                .into_any_element()
            }
        }
        DeckSubMode::Practice => practice_view::render(on_action.clone()).into_any_element(),
    };

    div()
        .flex_1()
        .w_full()
        .flex()
        .flex_row()
        .overflow_hidden()
        .child(deck_sidebar::render(
            decks,
            selected_deck_id,
            is_creating_deck,
            history,
            selected_history,
            on_action,
        ))
        .child(right_pane)
}
