#![cfg_attr(target_family = "wasm", no_main)]

#[cfg(target_family = "wasm")]
extern crate gpui_web;

mod api;
mod graph_canvas;
mod header;
mod models;
mod sidebar;
mod text_input;
mod tts;

use gpui::{
    App, Application, Bounds, Context, Entity, SharedString, Window, WindowBounds, WindowOptions,
    div, prelude::*, px, rgb, size,
};
use text_input::{SubmitEvent, TextInput};

struct LexicalSearchView {
    text_input: Entity<TextInput>,
    result_text: SharedString,
    current_card: Option<models::WordCardData>,
    history: Vec<SharedString>,
}

impl LexicalSearchView {
    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text_input = cx.new(|cx| TextInput {
            focus_handle: cx.focus_handle(),
            content: "".into(),
            placeholder: "輸入單字並按 Enter 搜尋...".into(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            is_selecting: false,
        });

        cx.subscribe(&text_input, |this, _input, event: &SubmitEvent, cx| {
            this.search_word(event.0.clone(), cx);
        })
        .detach();

        Self {
            text_input,
            result_text: "請輸入單字並按 Enter 查詢".into(),
            current_card: None,
            history: Vec::new(),
        }
    }

    pub fn search_word(&mut self, query: String, cx: &mut Context<Self>) {
        let query = query.trim().to_string();
        if query.is_empty() {
            return;
        }

        self.result_text = format!("正在查詢 {} ...", query).into();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = api::fetch_word(&query).await;

            this.update(cx, |this, cx| {
                match result {
                    Ok(card) => {
                        let word_shared: SharedString = card.word.clone().into();
                        if !this.history.contains(&word_shared) {
                            this.history.push(word_shared.clone());
                        }
                        this.result_text = word_shared;
                        this.current_card = Some(card);
                    }
                    Err(err) => {
                        this.result_text = err.into();
                        this.current_card = None;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for LexicalSearchView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x161618))
            .text_color(rgb(0xf2f2f5))
            .font_family("Noto Sans") // 或 "Inter" / "Charis SIL"
            .child(header::render_header(
                self.text_input.clone(),
                &self.history,
            ))
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .flex_row()
                    .overflow_hidden()
                    .child(sidebar::render_sidebar(
                        &self.history,
                        self.current_card.as_ref().map(|c| c.word.as_str()),
                        cx.listener(
                            |this: &mut LexicalSearchView, word: &SharedString, _window, cx| {
                                this.search_word(word.to_string(), cx);
                            },
                        ),
                    ))
                    .child(graph_canvas::render_graph_canvas(
                        self.current_card.as_ref(),
                        self.result_text.clone(),
                        cx.listener(|this: &mut LexicalSearchView, word: &String, _window, cx| {
                            this.search_word(word.clone(), cx);
                        }),
                    )),
            )
    }
}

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
