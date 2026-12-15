mod select;
pub mod vocab_popup;

use crate::tts::{Accent, speak};
use gpui::{MouseButton, div, prelude::*, px, rgb};
pub use select::{Select, SelectEvent};

pub fn speak_btn(label: &'static str, text: String, accent: Accent) -> impl IntoElement {
    div()
        .px_2()
        .py(px(2.0))
        .rounded_md()
        .bg(rgb(0x28282e))
        .hover(|s| s.bg(rgb(0x4a90e2)).text_color(rgb(0xffffff)))
        .border_1()
        .border_color(rgb(0x36363e))
        .text_xs()
        .text_color(rgb(0xd0d0dc))
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_event, _window, _cx| {
            speak(&text, accent);
        })
        .child(label)
}
