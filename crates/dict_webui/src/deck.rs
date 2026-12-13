pub(crate) mod actions;
pub mod deck_view;
mod practice_view;
use crate::LexicalSearchView;
use crate::models::{DeckSubMode, UiAction};
use gpui::{App, Window, prelude::*};
use std::rc::Rc;

#[allow(clippy::too_many_arguments)]
pub fn render(
    view: &LexicalSearchView,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let today = actions::current_day();
    match view.deck_sub_mode {
        DeckSubMode::List => deck_view::render(
            &view.vocab_book,
            &view.deck_filter,
            actions::current_day(),
            view.tagging_word.as_deref(),
            view.tag_input.clone(),
            &view.word_cache,
            on_action,
        )
        .into_any_element(),
        DeckSubMode::Practice => practice_view::render(on_action).into_any_element(),
    }
}
