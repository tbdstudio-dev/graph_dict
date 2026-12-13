pub mod deck_view;
mod practice_view;

use crate::models::{DeckFilter, DeckSubMode, UiAction, VocabItem};
use crate::text_input::TextInput;
use dict_server::{ExampleDetail, SenseDetail, SentenceTokenNode, WordCard};
use gpui::{App, Entity, Window, prelude::*};
use std::collections::HashMap;
use std::rc::Rc;

#[allow(clippy::too_many_arguments)]
pub fn render(
    sub_mode: DeckSubMode,
    vocab_book: &HashMap<String, VocabItem>,
    current_filter: &DeckFilter,
    today_day: u32,
    tagging_word: Option<&str>,
    tag_input: Entity<TextInput>,
    word_cache: &HashMap<String, WordCard>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    match sub_mode {
        DeckSubMode::List => deck_view::render(
            vocab_book,
            current_filter,
            today_day,
            tagging_word,
            tag_input,
            word_cache,
            on_action,
        )
        .into_any_element(),
        DeckSubMode::Practice => practice_view::render(on_action).into_any_element(),
    }
}
