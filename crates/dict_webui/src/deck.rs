mod actions;
pub mod deck_view;
pub mod practice_view;
mod snapshot;
mod table_row;

use crate::app::LexicalSearchView;
use crate::models::{DeckSubMode, UiAction};
use gpui::{App, Window, prelude::*};
use std::rc::Rc;

pub fn render(
    view: &LexicalSearchView,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    match view.deck.sub_mode {
        DeckSubMode::List => deck_view::render(
            &view.vocab_book,
            &view.deck,
            actions::current_day(),
            view.tag_input.clone(),
            on_action,
        )
        .into_any_element(),
        DeckSubMode::Practice => practice_view::render(on_action).into_any_element(),
    }
}
