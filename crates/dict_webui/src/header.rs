use crate::local_db::{DbEvent, LocalDbClient};
use crate::models::{AppTab, UiAction};
use gpui::{
    App, Context, Entity, FontWeight, MouseButton, Subscription, Window, div, prelude::*, px, rgb,
};
use serde_json::Value;
use std::rc::Rc;

const QUERY_DECK_RELS_DATALOG: &str = r#"(query [:find ?rel :where [?rel :in :deck]])"#;

pub struct AppHeader {
    db: Entity<LocalDbClient>,
    active_tab: AppTab,
    deck_count: usize,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
    _subscriptions: Vec<Subscription>,
}

impl AppHeader {
    pub fn new(
        db: Entity<LocalDbClient>,
        on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
        cx: &mut Context<Self>,
    ) -> Self {
        let sub = cx.subscribe(&db, |this, _, event, cx| {
            if matches!(
                event,
                DbEvent::Ready | DbEvent::DataChanged | DbEvent::ResetDone
            ) {
                this.reload_count(cx);
            }
        });

        let mut header = Self {
            db: db.clone(),
            active_tab: AppTab::Dictionary,
            deck_count: 0,
            on_action,
            _subscriptions: vec![sub],
        };

        if db.read(cx).is_ready() {
            header.reload_count(cx);
        }

        header
    }

    pub fn set_active_tab(&mut self, tab: AppTab, cx: &mut Context<Self>) {
        self.active_tab = tab;
        cx.notify();
    }

    pub fn reload_count(&mut self, cx: &mut Context<Self>) {
        let fut = self.db.read(cx).query(QUERY_DECK_RELS_DATALOG);
        cx.spawn(async move |this, cx| {
            if let Ok(json) = fut.await {
                let _ = this.update(cx, |header, cx| {
                    header.deck_count = parse_row_count(&json);
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

fn parse_row_count(json_str: &str) -> usize {
    serde_json::from_str::<Value>(json_str)
        .ok()
        .and_then(|v| v.get("results")?.as_array().map(|arr| arr.len()))
        .unwrap_or(0)
}

impl Render for AppHeader {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let small = window.viewport_size().width < px(440.);
        let tab_btn = |label: String, tab: AppTab| {
            let is_active = self.active_tab == tab;
            let on_act = self.on_action.clone();
            div()
                .when(small, |d| d.px_2())
                .when(!small, |d| d.px_3p5())
                .py_1p5()
                .rounded_md()
                .bg(if is_active {
                    rgb(0x2b4c7e)
                } else {
                    rgb(0x1e1e24)
                })
                .hover(|s| if is_active { s } else { s.bg(rgb(0x282830)) })
                .border_1()
                .border_color(if is_active {
                    rgb(0x4a90e2)
                } else {
                    rgb(0x2e2e38)
                })
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(if is_active {
                    rgb(0xffffff)
                } else {
                    rgb(0xa0a0b0)
                })
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                    on_act(UiAction::SwitchTab(tab), window, cx);
                })
                .child(label)
        };

        div()
            .flex_shrink_0()
            .h(px(48.0))
            .w_full()
            .px_2()
            .bg(rgb(0x131317))
            .border_b_1()
            .border_color(rgb(0x28282e))
            .flex()
            .items_center()
            .justify_between()
            .when(window.viewport_size().width >= px(770.), |row| {
                row.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0x63b3ed))
                                .child("🕸️ Lexical Graph"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x636370))
                                .child("圖譜詞典與記憶工作台"),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(tab_btn(
                        if small { "詞典" } else { "🔍 詞典圖譜" }.into(),
                        AppTab::Dictionary,
                    ))
                    .child(tab_btn(
                        if small {
                            format!("單字本 ({})", self.deck_count)
                        } else {
                            format!("📚 我的單字本 ({})", self.deck_count)
                        },
                        AppTab::Decks,
                    ))
                    .child(tab_btn("縱橫填句".into(), AppTab::Crossword)),
            )
    }
}
