use crate::local_db::{DbEvent, LocalDbClient};
use crate::models::{DictAction, UiAction};
use gpui::prelude::FluentBuilder;
use gpui::*;
use serde_json::Value;
use std::collections::HashMap;
use std::collections::HashSet;
use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct HistorySyncedEvent(pub HashMap<String, u64>);

pub(super) struct CloseHistory;
impl EventEmitter<CloseHistory> for HistorySidebar {}
impl EventEmitter<HistorySyncedEvent> for HistorySidebar {}

const QUERY_HISTORY_DATALOG: &str = r#"(query [:find ?word ?ts
        :where [?rel :displayed :history]
               [?rel :rel/text ?word]
               [?rel :rel/last-lookup ?ts]])"#;

const QUERY_DECK_WORDS_DATALOG: &str = r#"(query [:find ?word
        :where [?rel :in :deck]
               [?rel :rel/text ?word]])"#;

pub struct HistorySidebar {
    db: Entity<LocalDbClient>,
    history: Vec<SharedString>,
    active_word: Option<SharedString>,
    deck_words: HashSet<String>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
    _subscriptions: Vec<Subscription>,
}

impl HistorySidebar {
    pub fn new(
        db: Entity<LocalDbClient>,
        on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
        cx: &mut Context<Self>,
    ) -> Self {
        // 訂閱資料庫就緒與重置事件：每次 Ready 時自動重新撈取歷史清單
        let sub = cx.subscribe(&db, |this, _, event, cx| {
            if matches!(
                event,
                DbEvent::Ready | DbEvent::DataChanged | DbEvent::ResetDone
            ) {
                this.reload_from_db(cx);
            }
        });

        let mut sidebar = Self {
            db: db.clone(),
            history: Vec::new(),
            active_word: None,
            deck_words: HashSet::new(),
            on_action,
            _subscriptions: vec![sub],
        };

        // 若建立時 db 已經就緒，立刻主動發起查詢（sidebar -> query -> load）
        if db.read(cx).is_ready() {
            sidebar.reload_from_db(cx);
        }

        sidebar
    }

    /// 供外部（如查詢新單字、清空歷史、加入/移出單字本）同步即時 UI 狀態
    pub fn set_active_word(&mut self, word: Option<SharedString>, cx: &mut Context<Self>) {
        self.active_word = word;
        cx.notify();
    }

    pub fn push_lookup(&mut self, word: &str, cx: &mut Context<Self>) {
        let clean = word.trim();
        if clean.is_empty() {
            return;
        }
        self.history.retain(|w| w.as_ref() != clean);
        self.history.push(SharedString::from(clean));
        self.active_word = Some(SharedString::from(clean));
        cx.notify();
    }

    pub fn remove_word(&mut self, word: &str, cx: &mut Context<Self>) {
        let clean = word.trim();
        self.history.retain(|w| w.as_ref() != clean);
        cx.notify();
    }

    pub fn clear_all(&mut self, cx: &mut Context<Self>) {
        self.history.clear();
        cx.notify();
    }

    pub fn set_in_deck(&mut self, word: &str, in_deck: bool, cx: &mut Context<Self>) {
        let clean = word.trim().to_string();
        if in_deck {
            self.deck_words.insert(clean);
        } else {
            self.deck_words.remove(&clean);
        }
        cx.notify();
    }

    pub fn history_words(&self) -> &[SharedString] {
        &self.history
    }

    /// 元件自驅動查詢：向 LocalDbClient 撈取歷史清單與單字本標記
    pub fn reload_from_db(&mut self, cx: &mut Context<Self>) {
        let hist_fut = self.db.read(cx).query(QUERY_HISTORY_DATALOG);
        let deck_fut = self.db.read(cx).query(QUERY_DECK_WORDS_DATALOG);

        cx.spawn(async move |this, cx| {
            let (hist_res, deck_res) = (hist_fut.await, deck_fut.await);
            let _ = this.update(cx, |sidebar, cx| {
                if let Ok(json) = hist_res {
                    let latest_map = sidebar.apply_history_json(&json);
                    // 把撈到的 (單字 -> 最新時間戳) 廣播給外部的 LocalGraphDb 同步快取
                    cx.emit(HistorySyncedEvent(latest_map));
                }
                if let Ok(json) = deck_res {
                    sidebar.apply_deck_words_json(&json);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn apply_history_json(&mut self, json_str: &str) -> HashMap<String, u64> {
        let mut latest_ts_by_word: HashMap<String, u64> = HashMap::new();
        let Ok(parsed) = serde_json::from_str::<Value>(json_str) else {
            return latest_ts_by_word;
        };
        let Some(rows) = parsed.get("results").and_then(|r| r.as_array()) else {
            return latest_ts_by_word;
        };

        for row in rows {
            let Some(cols) = row.as_array() else { continue };
            let Some(word) = cols.first().and_then(|v| v.as_str()) else {
                continue;
            };
            let ts = cols.get(1).and_then(|v| v.as_u64()).unwrap_or(0);
            let clean = word.trim().to_string();

            // 同一個單字若有多筆歷史時間戳，只保留最新（最大）的那一筆，徹底消除重複項目
            latest_ts_by_word
                .entry(clean)
                .and_modify(|prev| *prev = (*prev).max(ts))
                .or_insert(ts);
        }

        let mut pairs: Vec<(String, u64)> = latest_ts_by_word
            .iter()
            .map(|(w, ts)| (w.clone(), *ts))
            .collect();
        pairs.sort_by_key(|(_, ts)| *ts);

        self.history = pairs
            .into_iter()
            .map(|(w, _)| SharedString::from(w))
            .collect();

        latest_ts_by_word
    }

    fn apply_deck_words_json(&mut self, json_str: &str) {
        let Ok(parsed) = serde_json::from_str::<Value>(json_str) else {
            return;
        };
        let Some(rows) = parsed.get("results").and_then(|r| r.as_array()) else {
            return;
        };

        self.deck_words = rows
            .iter()
            .filter_map(|row| {
                row.as_array()?
                    .first()?
                    .as_str()
                    .map(|s| s.trim().to_string())
            })
            .collect();
    }
}
impl Render for HistorySidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = window.viewport_size().width;
        let drawer = width < px(super::DRAWER_AT);
        let act_clear = self.on_action.clone();
        let act_reset = self.on_action.clone();
        let has_history = !self.history.is_empty();

        div()
            .flex_shrink_0()
            .w(if drawer {
                px(280.).min(width * 0.85)
            } else {
                px(240.)
            })
            .h_full()
            .bg(rgb(0x131317))
            .border_r_1()
            .border_color(rgb(0x28282e))
            .p_3()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .when(drawer, |row| {
                        row.child(
                            div()
                                .cursor_pointer()
                                .p_2()
                                .rounded_md()
                                .hover(|s| s.bg(rgb(0x28282e)))
                                .child("←")
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|_, _, _, cx| cx.emit(CloseHistory)),
                                ),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0x9a9aa6))
                            .child(if drawer {
                                "查詢歷史"
                            } else {
                                "查詢歷史 (History)"
                            }),
                    )
                    .when(has_history, |el| {
                        el.child(
                            div()
                                .id("btn-clear-history")
                                .px_1p5()
                                .py_0p5()
                                .rounded_sm()
                                .text_xs()
                                .text_color(rgb(0x9a9aa6))
                                .hover(|s| s.bg(rgb(0x28282e)).text_color(rgb(0xf4f4f6)))
                                .cursor_pointer()
                                .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                    act_clear(UiAction::Dict(DictAction::ClearHistory), window, cx);
                                })
                                .child("清空"),
                        )
                    }),
            )
            .child(
                div()
                    .id("sidebar-history-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(self.history.iter().rev().enumerate().map(|(i, w)| {
                        let w_str = w.to_string();
                        let w_del = w_str.clone();
                        let is_active = self.active_word.as_deref() == Some(w.as_ref());
                        let in_deck = self.deck_words.contains(&w_str);
                        let act_sel = self.on_action.clone();
                        let act_del = self.on_action.clone();

                        div()
                            .id(("hist-row", i))
                            .px_2p5()
                            .py_1p5()
                            .rounded_md()
                            .bg(if is_active {
                                rgb(0x272a3a)
                            } else {
                                rgb(0x1b1b20)
                            })
                            .hover(|s| s.bg(rgb(0x25252c)))
                            .border_1()
                            .border_color(if is_active {
                                rgb(0x528bff)
                            } else {
                                rgb(0x28282e)
                            })
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                act_sel(
                                    UiAction::Dict(DictAction::SearchWord(w_str.clone())),
                                    window,
                                    cx,
                                );
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(if is_active {
                                                FontWeight::BOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(if is_active {
                                                rgb(0xffffff)
                                            } else {
                                                rgb(0xe1e1e6)
                                            })
                                            .truncate()
                                            .child(w.clone()),
                                    )
                                    .when(in_deck, |el| {
                                        el.child(
                                            div()
                                                .px_1()
                                                .rounded_sm()
                                                .bg(rgb(0x1e3326))
                                                .text_xs()
                                                .text_color(rgb(0x68d391))
                                                .child("單字本"),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .id(("hist-del", i))
                                    .px_1()
                                    .rounded_sm()
                                    .text_xs()
                                    .text_color(rgb(0x72727e))
                                    .hover(|s| s.bg(rgb(0x3f2228)).text_color(rgb(0xfc8181)))
                                    .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                        cx.stop_propagation();
                                        act_del(
                                            UiAction::Dict(DictAction::RemoveHistory(
                                                w_del.clone(),
                                            )),
                                            window,
                                            cx,
                                        );
                                    })
                                    .child("×"),
                            )
                    })),
            )
            .child(
                div()
                    .pt_2()
                    .border_t_1()
                    .border_color(rgb(0x28282e))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x636370))
                            .child("OPFS 圖譜庫"),
                    )
                    .child(
                        div()
                            .id("btn-reset-graph-db")
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .bg(rgb(0x2a181c))
                            .hover(|s| s.bg(rgb(0x522b32)).text_color(rgb(0xffffff)))
                            .border_1()
                            .border_color(rgb(0x5c2b35))
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xfc8181))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                act_reset(UiAction::ResetGraphDb, window, cx);
                            })
                            .child("💥 重置 .graph"),
                    ),
            )
    }
}
