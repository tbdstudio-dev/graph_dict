#![cfg_attr(target_family = "wasm", no_main)]

#[cfg(target_family = "wasm")]
extern crate gpui_web;

mod api;
mod app;
mod deck;
mod dict;
mod header;
mod memory_db;
mod models;
mod opfs;
mod text_input;
mod tts;
mod ui;

use app::LexicalSearchView;
use gpui::{App, Application, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};

#[cfg_attr(target_family = "wasm", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn main() {
    #[cfg(target_family = "wasm")]
    console_error_panic_hook::set_once();

    Application::with_platform(gpui_platform::current_platform(false)).run(|cx: &mut App| {
        let noto_bytes = include_bytes!("../assets/fonts/noto-sans-tc/NotoSans-Regular.ttf");
        let noto_tc_bytes = include_bytes!("../assets/fonts/noto-sans-tc/NotoSansTC-Regular.ttf");

        cx.text_system()
            .add_fonts(vec![
                std::borrow::Cow::Borrowed(noto_bytes),
                std::borrow::Cow::Borrowed(noto_tc_bytes),
            ])
            .unwrap();

        text_input::bind_keys(cx);

        let bounds = Bounds::centered(None, size(px(800.0), px(600.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| LexicalSearchView::new(window, cx)),
        )
        .unwrap();
    });
}
