mod header;
mod sense_card;

use crate::models::{UiAction, VocabItem};
use crate::text_input::TextInput;
use dict_protocol::WordCard;
use gpui::{App, Entity, Window, div, prelude::*, rgb};
use std::rc::Rc;

pub(super) fn render_vocabulary(
    card: &WordCard,
    narrow: bool,
    vocab_item: Option<&VocabItem>,
    all_tags: &[String],
    is_tagging_this: bool,
    tag_input: Entity<TextInput>,
    on_hover_word: Rc<dyn Fn(&Option<String>, &mut Window, &mut App)>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let mut sorted_senses: Vec<_> = card.senses.iter().collect();
    sorted_senses.sort_by_key(|s| !s.lang_code.to_lowercase().starts_with("zh"));

    div()
        .id("right-detail-scroll")
        .flex_1()
        .w_full()
        .when(narrow, |d| d.p_3())
        .when(!narrow, |d| d.p_6())
        .flex()
        .flex_col()
        .gap_4()
        .bg(rgb(0x1b1b1f))
        .overflow_y_scroll()
        .child(header::render_header(
            card,
            vocab_item,
            all_tags,
            is_tagging_this,
            tag_input,
            on_action.clone(),
        ))
        .children(sorted_senses.into_iter().enumerate().map(|(i, sense)| {
            sense_card::render_sense_card(
                i,
                sense,
                narrow,
                on_hover_word.clone(),
                on_action.clone(),
            )
        }))
}
