use gpui::{App, MouseButton, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

#[allow(clippy::too_many_arguments)]
pub(super) fn rel_pill<H>(
    id: impl Into<gpui::ElementId>,
    display: String,
    target_word: String,
    bg_hex: u32,
    hover_hex: u32,
    border_hex: u32,
    text_hex: u32,
    on_hover: Rc<H>,
) -> impl IntoElement
where
    H: Fn(&Option<String>, &mut Window, &mut App) + 'static,
{
    div()
        .id(id)
        .px_2p5()
        .py(px(3.0))
        .rounded_full()
        .bg(rgb(bg_hex))
        .hover(move |s| s.bg(rgb(hover_hex)).border_color(rgb(text_hex)))
        .border_1()
        .border_color(rgb(border_hex))
        .text_xs()
        .text_color(rgb(text_hex))
        .on_hover(move |hovered, window, cx| {
            if *hovered {
                on_hover(&Some(target_word.clone()), window, cx);
            } else {
                on_hover(&None, window, cx);
            }
        })
        .child(display)
}

pub(super) fn filter_pill(label: &'static str, bg_hex: u32, text_hex: u32) -> impl IntoElement {
    div()
        .px_2p5()
        .py(px(2.0))
        .rounded_full()
        .bg(rgb(bg_hex))
        .text_color(rgb(text_hex))
        .child(label)
}
