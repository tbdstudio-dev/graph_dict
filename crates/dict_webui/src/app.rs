use crate::models::{PeekState, WordCardData};
use crate::text_input::{SubmitEvent, TextInput};
use crate::{api, header, workspace};
use gpui::{Context, Entity, SharedString, Window, div, prelude::*, rgb};
use std::collections::{HashMap, HashSet};

pub struct LexicalSearchView {
    pub text_input: Entity<TextInput>,
    pub result_text: SharedString,
    pub current_card: Option<WordCardData>,
    pub history: Vec<SharedString>,
    /// 預留：勾選歷史紀錄準備打包成單字表
    #[allow(dead_code)]
    pub selected_history: HashSet<SharedString>,
    pub peek_state: Option<PeekState>,
    pub hover_seq: usize,
    pub word_cache: HashMap<String, WordCardData>,
}

impl LexicalSearchView {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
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
            this.trigger_search(event.0.clone(), cx);
        })
        .detach();

        Self {
            text_input,
            result_text: "請輸入單字並按 Enter 查詢".into(),
            current_card: None,
            history: Vec::new(),
            selected_history: HashSet::new(),
            peek_state: None,
            hover_seq: 0,
            word_cache: HashMap::new(),
        }
    }

    /// 觸發主單字查詢
    pub fn trigger_search(&mut self, query: String, cx: &mut Context<Self>) {
        let query = query.trim().to_string();
        if query.is_empty() {
            return;
        }

        self.peek_state = None;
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
                        this.word_cache.insert(card.word.clone(), card.clone());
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

    /// 觸發關聯詞懸停預覽（300ms 防抖動 + 樂觀載入提示）
    pub fn trigger_hover_word(
        &mut self,
        word: Option<String>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hover_seq = self.hover_seq.wrapping_add(1);
        let current_seq = self.hover_seq;

        let Some(target) = word else {
            return;
        };

        if let Some(cached) = self.word_cache.get(&target).cloned() {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(300))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if this.hover_seq == current_seq {
                        this.peek_state = Some(PeekState::Loaded(cached));
                        cx.notify();
                    }
                });
            })
            .detach();
            return;
        }

        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(300))
                .await;

            let should_fetch = this
                .update(cx, |this, cx| {
                    if this.hover_seq == current_seq {
                        this.peek_state = Some(PeekState::Loading(target.clone()));
                        cx.notify();
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);

            if !should_fetch {
                return;
            }

            match api::fetch_word(&target).await {
                Ok(fetched) => {
                    let _ = this.update(cx, |this, cx| {
                        this.word_cache.insert(target, fetched.clone());
                        if this.hover_seq == current_seq {
                            this.peek_state = Some(PeekState::Loaded(fetched));
                            cx.notify();
                        }
                    });
                }
                Err(_) => {
                    let _ = this.update(cx, |this, cx| {
                        if this.hover_seq == current_seq {
                            this.peek_state = Some(PeekState::NotFound(target));
                            cx.notify();
                        }
                    });
                }
            }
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
            .font_family("Noto Sans")
            .child(header::render_header(
                self.text_input.clone(),
                &self.history,
            ))
            .child(workspace::render_workspace(
                &self.history,
                self.current_card.as_ref(),
                self.peek_state.as_ref(),
                self.result_text.clone(),
                cx.listener(
                    |this: &mut LexicalSearchView, word: &SharedString, _window, cx| {
                        this.trigger_search(word.to_string(), cx);
                    },
                ),
                cx.listener(|this: &mut LexicalSearchView, word: &String, _window, cx| {
                    this.trigger_search(word.clone(), cx);
                }),
                cx.listener(
                    |this: &mut LexicalSearchView, word: &Option<String>, window, cx| {
                        this.trigger_hover_word(word.clone(), window, cx);
                    },
                ),
            ))
    }
}
