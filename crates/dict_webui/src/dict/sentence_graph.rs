use crate::models::{ActiveSentenceGraph, DictAction, UiAction};
use crate::tts::{Accent, speak};
use dict_server::{ExampleDetail, SenseDetail, SentenceTokenNode, WordCard};
use gpui::{App, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

pub(super) fn render_sentence_graph(
    sent_graph: &ActiveSentenceGraph,
    peek_state: Option<&crate::models::PeekState>,
    on_select_word: Rc<dyn Fn(&String, &mut Window, &mut App)>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let act_close = on_action.clone();

    div()
        .relative()
        .w_full()
        .h(px(270.0))
        .bg(rgb(0x131317))
        .border_b_1()
        .border_color(rgb(0x28282e))
        .flex()
        .flex_col()
        .overflow_hidden()
        // 頂部狀態列：原句提示 + 右上角關閉按鈕
        .child(
            div()
                .px_4()
                .py_2p5()
                .border_b_1()
                .border_color(rgb(0x1f222c))
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .overflow_hidden()
                        .child(
                            div()
                                .px_2()
                                .py(px(1.0))
                                .rounded_sm()
                                .bg(rgb(0x1c2e42))
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0x63b3ed))
                                .child(if sent_graph.is_sense {
                                    format!("📖 詞義 #{}", sent_graph.sent_id)
                                } else {
                                    format!("🧩 句子 #{}", sent_graph.sent_id)
                                }),
                        )
                        .child(
                            div()
                                .text_base()
                                .text_color(rgb(0xe2e2ec))
                                .truncate()
                                .child(format!("\"{}\"", sent_graph.text)),
                        ),
                )
                .child(
                    div()
                        .px_2p5()
                        .py_1()
                        .rounded_md()
                        .bg(rgb(0x22222a))
                        .hover(|s| s.bg(rgb(0x3182ce)).text_color(rgb(0xffffff)))
                        .border_1()
                        .border_color(rgb(0x3a3a48))
                        .text_sm()
                        .text_color(rgb(0xa0aec0))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                            act_close(UiAction::CloseSentenceGraph, win, cx);
                        })
                        .child("❌ 關閉句子流程"),
                ),
        )
        // 中央流程圖畫布區（支援長句子橫向捲動）
        .child(if sent_graph.is_loading {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_base()
                .text_color(rgb(0x9a9aa6))
                .child("⏳ 正在建立句子語序流程圖...")
                .into_any_element()
        } else {
            // 改以「小寫單字名稱」建立查詢表，徹底避免 index 錯位導致單字重複出現（如 2 few 與 3 few）
            let db_map: std::collections::HashMap<String, &SentenceTokenNode> = sent_graph
                .tokens
                .iter()
                .map(|t| (t.word.to_lowercase(), t))
                .collect();

            let raw_words: Vec<&str> = sent_graph.text.split_whitespace().collect();
            let total_items = raw_words.len();

            div()
                .id("sentence-flow-scroll")
                .flex_1()
                .w_full()
                .px_8()
                .pt_7() // 頂部留白，讓整條主幹水平線位於畫布上半部視覺黃金位置
                .pb_4()
                .flex()
                .items_start() // 👈 關鍵修正：靠上對齊，讓所有主幹單字與箭頭排成完美的水平直線！
                .justify_start()
                .overflow_x_scroll()
                .children(raw_words.into_iter().enumerate().map(|(i, raw)| {
                    let clean_word = raw
                        .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-')
                        .to_string();
                    let lookup_key = clean_word.to_lowercase();
                    let db_tok = db_map.get(&lookup_key).copied();

                    let display_word = if clean_word.is_empty() {
                        raw.to_string()
                    } else {
                        clean_word
                    };

                    let has_db_data = db_tok.is_some();
                    let glosses = db_tok.map(|t| t.glosses.as_slice()).unwrap_or(&[]);
                    let first_gloss = glosses.first().map(|s| s.as_str());
                    let extra_count = glosses.len().saturating_sub(1);
                    let is_last = i + 1 == total_items;

                    div()
                        .flex()
                        .items_start()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                // 1. 主幹單字節點方塊（所有節點頂部切齊同一條水平線）
                                .child({
                                    let speak_word = display_word.clone();
                                    // 優先使用資料庫正規化後的標準詞條（例如 clouds -> cloud），確保 PeekCard 100% 查得到
                                    let hover_word = db_tok
                                        .map(|t| t.word.clone())
                                        .unwrap_or_else(|| display_word.clone());
                                    let act_hover = on_action.clone();

                                    div()
                                        .id(SharedString::from(format!("flow-word-{}", i))) // 👈 加上 id 才能用 .on_hover
                                        .min_w(px(88.0))
                                        .h(px(38.0))
                                        .px_3p5()
                                        .rounded_md()
                                        .bg(if has_db_data {
                                            rgb(0x1b2232)
                                        } else {
                                            rgb(0x181920)
                                        })
                                        .hover(|s| s.bg(rgb(0x2b4c7e)).border_color(rgb(0x63b3ed)))
                                        .border_2()
                                        .border_color(if has_db_data {
                                            rgb(0x3b638f)
                                        } else {
                                            rgb(0x2d3240)
                                        })
                                        .shadow_sm()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .gap_1p5()
                                        .cursor_pointer()
                                        // 點擊：本機離線發音
                                        .on_mouse_down(MouseButton::Left, move |_e, _win, _cx| {
                                            if !speak_word.is_empty() {
                                                speak(&speak_word, Accent::Us);
                                            }
                                        })
                                        // 懸停 300ms：自動在畫面浮出該單字的 PeekCard（裡面可直接點選跳轉完整單字頁）
                                        .on_hover(move |&hovered, win, cx| {
                                            if hovered && !hover_word.is_empty() {
                                                act_hover(
                                                    UiAction::Dict(DictAction::HoverWord(Some(
                                                        hover_word.clone(),
                                                    ))),
                                                    win,
                                                    cx,
                                                );
                                            } else {
                                                act_hover(
                                                    UiAction::Dict(DictAction::HoverWord(None)),
                                                    win,
                                                    cx,
                                                );
                                            }
                                        })
                                        .child(
                                            div()
                                                .text_base()
                                                .text_color(rgb(0x63b3ed))
                                                .child(format!("🔊 {}", i)),
                                        )
                                        .child(
                                            div()
                                                .text_base()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(if has_db_data {
                                                    rgb(0xffffff)
                                                } else {
                                                    rgb(0xa0aec0)
                                                })
                                                .child(display_word.clone()),
                                        )
                                })
                                // 2. 只有當資料庫有釋義時，才往下長出分叉線與釋義卡片（滑鼠移入浮出完整釋義 Tooltip）
                                .when_some(first_gloss, |this, gloss| {
                                    let tooltip_word = display_word.clone();
                                    let all_glosses: Vec<String> = glosses.to_vec();

                                    this.child(div().w(px(2.0)).h(px(22.0)).bg(rgb(0x3b638f)))
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("gloss-card-{}", i)))
                                                .w(px(124.0))
                                                .px_2p5()
                                                .py_1p5()
                                                .rounded_md()
                                                .bg(rgb(0x1e2028))
                                                .hover(|s| {
                                                    s.bg(rgb(0x262a36)).border_color(rgb(0x68d391))
                                                })
                                                .border_1()
                                                .border_color(rgb(0x4a5568))
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .gap_0p5()
                                                // 👇 滑鼠停留在翻譯卡片上時，游標旁自動彈出所有完整釋義
                                                .tooltip(move |_window, cx| {
                                                    let w = tooltip_word.clone();
                                                    let g = all_glosses.clone();
                                                    cx.new(|_| GlossTooltipView {
                                                        word: w,
                                                        glosses: g,
                                                    })
                                                    .into()
                                                })
                                                .child(
                                                    div()
                                                        .text_base()
                                                        .text_color(rgb(0x9ae6b4))
                                                        .text_center()
                                                        .max_w(px(110.0))
                                                        .truncate()
                                                        .child(gloss.to_string()),
                                                )
                                                .when(extra_count > 0, |card| {
                                                    card.child(
                                                        div()
                                                            .text_base()
                                                            .text_color(rgb(0x718096))
                                                            .child(format!("+{} 義", extra_count)),
                                                    )
                                                }),
                                        )
                                }),
                        )
                        // 3. 主幹單字之間的水平連接線與箭頭（高度固定 38px，與單字方塊中心完美對齊）
                        .when(!is_last, |this| {
                            this.child(
                                div()
                                    .h(px(38.0))
                                    .px_1()
                                    .flex()
                                    .items_center()
                                    .child(div().w(px(24.0)).h(px(2.0)).bg(rgb(0x4a90e2)))
                                    .child(div().text_base().text_color(rgb(0x4a90e2)).child("▶")),
                            )
                        })
                }))
                .into_any_element()
        })
        .when_some(peek_state, |this, peek| {
            let cb = on_select_word.clone();
            this.child(super::peek_card::render_peek_card(
                peek,
                Rc::new(move |w: &String, win: &mut Window, cx: &mut App| cb(w, win, cx)),
            ))
        })
}
struct GlossTooltipView {
    word: String,
    glosses: Vec<String>,
}

impl Render for GlossTooltipView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut zh_list = Vec::new();
        let mut en_list = Vec::new();

        for g in &self.glosses {
            let is_zh = g.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
            if is_zh {
                zh_list.push(g.as_str());
            } else {
                en_list.push(g.as_str());
            }
        }

        // 關鍵 1：使用固定寬度 w(px(580.0)) + overflow_hidden()，徹底鎖死外框不橫向撐爆
        let mut container = div()
            .w(px(580.0))
            .p_4()
            .rounded_lg()
            .bg(rgb(0x161b26))
            .border_1()
            .border_color(rgb(0x4a90e2))
            .shadow_lg()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap_2p5()
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0x63b3ed))
                            .child(format!(
                                "📖 {} 的全部釋義（共 {} 條）",
                                self.word,
                                self.glosses.len()
                            )),
                    ),
            );

        // 2. 中文摘要區塊（字級放大為 text_base = 16px，醒目好讀）
        if !zh_list.is_empty() {
            container = container.child(
                div()
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(rgb(0x262318))
                    .border_1()
                    .border_color(rgb(0x5c5028))
                    .text_base()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xf6e05e))
                    .line_height(px(22.0))
                    .child(format!("🀄 {}", zh_list.join(" ； "))),
            );
        }

        if !en_list.is_empty() {
            container = container.child(
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .gap_x_4()
                    .gap_y_2()
                    .children(en_list.into_iter().enumerate().map(|(idx, g)| {
                        div()
                            .w(px(264.0)) // 264 * 2 + 16(gap) + 32(padding) = 576 < 580，絕不溢出
                            .text_base()
                            .line_height(px(20.0))
                            .text_color(rgb(0xe2e8f0))
                            .child(format!("{}. {}", idx + 1, g))
                    })),
            );
        }

        container
    }
}
