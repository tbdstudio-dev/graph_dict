use crate::models::{AppTab, DeckAction, DeckFilter, UiAction, VocabItem, WordCardData};
use crate::text_input::TextInput;
use crate::tts::Accent;
use crate::ui::speak_btn;
use gpui::{App, Entity, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

#[allow(clippy::too_many_arguments)]
pub(super) fn render(
    vocab_book: &HashMap<String, VocabItem>,
    current_filter: &DeckFilter,
    today_day: u32,
    tagging_word: Option<&str>,
    tag_input: Entity<TextInput>,
    word_cache: &HashMap<String, WordCardData>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let mut due_count = 0usize;
    let mut untagged_count = 0usize;
    let mut tag_counts: BTreeMap<String, usize> = BTreeMap::new();

    for item in vocab_book.values() {
        if item.next_review_day <= today_day {
            due_count += 1;
        }
        if item.tags.is_empty() {
            untagged_count += 1;
        } else {
            for t in &item.tags {
                *tag_counts.entry(t.clone()).or_insert(0) += 1;
            }
        }
    }

    let all_tag_names: Vec<String> = tag_counts.keys().cloned().collect();

    let mut filtered_items: Vec<&VocabItem> = vocab_book
        .values()
        .filter(|item| match current_filter {
            DeckFilter::DueToday => item.next_review_day <= today_day,
            DeckFilter::All => true,
            DeckFilter::Untagged => item.tags.is_empty(),
            DeckFilter::Tag(target_tag) => item.tags.contains(target_tag),
        })
        .collect();

    filtered_items.sort_by(|a, b| {
        let a_due = a.next_review_day <= today_day;
        let b_due = b.next_review_day <= today_day;
        b_due
            .cmp(&a_due)
            .then_with(|| b.added_day.cmp(&a.added_day))
            .then_with(|| a.word.cmp(&b.word))
    });

    let act_back = on_action.clone();
    let act_practice = on_action.clone();
    let can_practice = !filtered_items.is_empty();

    let header = div()
        .p_6()
        .border_b_1()
        .border_color(rgb(0x28282e))
        .bg(rgb(0x16161a))
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .text_2xl()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xffffff))
                                        .child("📖 我的單字本"),
                                )
                                .child(
                                    div()
                                        .px_2p5()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(rgb(0x2d2a1e))
                                        .text_xs()
                                        .text_color(rgb(0xf6e05e))
                                        .child(format!(
                                            "總收錄 {} 字 · 今日到期 {} 字",
                                            vocab_book.len(),
                                            due_count
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x9a9aa6))
                                .cursor_pointer()
                                .hover(|s| s.text_color(rgb(0xffffff)))
                                .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                    act_back(UiAction::SwitchTab(AppTab::Dictionary), window, cx);
                                })
                                .child("← 返回查詞與語意星系圖"),
                        ),
                )
                .child(
                    div()
                        .px_5()
                        .py_2p5()
                        .rounded_lg()
                        .bg(if can_practice {
                            rgb(0x3182ce)
                        } else {
                            rgb(0x28282e)
                        })
                        .hover(|s| if can_practice { s.bg(rgb(0x4299e1)) } else { s })
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if can_practice {
                            rgb(0xffffff)
                        } else {
                            rgb(0x636370)
                        })
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                            if can_practice {
                                act_practice(UiAction::Deck(DeckAction::StartPractice), window, cx);
                            }
                        })
                        .child(format!("⌨️ 開始練習 ({} 字)", filtered_items.len())),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(filter_chip(
                    "🔥 今日到期",
                    due_count,
                    current_filter == &DeckFilter::DueToday,
                    DeckFilter::DueToday,
                    on_action.clone(),
                ))
                .child(filter_chip(
                    "📚 全部",
                    vocab_book.len(),
                    current_filter == &DeckFilter::All,
                    DeckFilter::All,
                    on_action.clone(),
                ))
                .children(tag_counts.into_iter().map(|(tag, count)| {
                    let target = DeckFilter::Tag(tag.clone());
                    let is_active = current_filter == &target;
                    filter_chip(
                        format!("#{}", tag),
                        count,
                        is_active,
                        target,
                        on_action.clone(),
                    )
                }))
                .child(filter_chip(
                    "🏷️ 未分類",
                    untagged_count,
                    current_filter == &DeckFilter::Untagged,
                    DeckFilter::Untagged,
                    on_action.clone(),
                )),
        );

    let list_body = if filtered_items.is_empty() {
        div()
            .flex_1()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0x1b1b1f))
            .text_sm()
            .text_color(rgb(0x9a9aa6))
            .child(if vocab_book.is_empty() {
                "單字本目前是空的，在詞典頁面點擊「☆ 加入單字本」即可收錄"
            } else {
                "目前篩選條件下沒有符合的單字"
            })
            .into_any_element()
    } else {
        div()
            .id("deck-word-list-scroll")
            .flex_1()
            .w_full()
            .p_6()
            .flex()
            .flex_col()
            .gap_2p5()
            .bg(rgb(0x1b1b1f))
            .overflow_y_scroll()
            .children(filtered_items.into_iter().map(|item| {
                render_word_row(
                    item,
                    today_day,
                    tagging_word == Some(item.word.as_str()),
                    tag_input.clone(),
                    &all_tag_names,
                    word_cache,
                    on_action.clone(),
                )
            }))
            .into_any_element()
    };

    div()
        .flex_1()
        .h_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(header)
        .child(list_body)
}
fn filter_chip(
    label: impl Into<SharedString>,
    count: usize,
    is_active: bool,
    target_filter: DeckFilter,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let label_str: SharedString = label.into();
    div()
        .px_3()
        .py(px(4.0))
        .rounded_full()
        .bg(if is_active {
            rgb(0x2b4c7e)
        } else {
            rgb(0x22222a)
        })
        .hover(|s| if is_active { s } else { s.bg(rgb(0x2c2c36)) })
        .border_1()
        .border_color(if is_active {
            rgb(0x4a90e2)
        } else {
            rgb(0x36363e)
        })
        .text_xs()
        .font_weight(if is_active {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(if is_active {
            rgb(0xffffff)
        } else {
            rgb(0xd0d0dc)
        })
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
            on_action(
                UiAction::Deck(DeckAction::SetFilter(target_filter.clone())),
                window,
                cx,
            );
        })
        .child(format!("{} ({})", label_str, count))
}

fn render_word_row(
    item: &VocabItem,
    today_day: u32,
    is_tagging_this: bool,
    tag_input: Entity<TextInput>,
    all_tag_names: &[String],
    word_cache: &HashMap<String, WordCardData>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let zh_text = word_cache
        .get(&item.word)
        .map(|card| {
            let list: Vec<&str> = card
                .senses
                .iter()
                .filter(|s| s.lang_code.to_lowercase().starts_with("zh"))
                .map(|s| s.gloss.as_str())
                .take(3)
                .collect();
            if list.is_empty() {
                "（暫無中文釋義）".to_string()
            } else {
                list.join(" ； ")
            }
        })
        .unwrap_or_else(|| "點擊 🔍 載入完整釋義".to_string());

    let is_due = item.next_review_day <= today_day;
    let stage_label: SharedString = if item.review_count == 0 {
        "新字 · 今日到期".into()
    } else if is_due {
        format!("間隔 {}天 · 今日到期", item.interval_days).into()
    } else {
        let remain = item.next_review_day.saturating_sub(today_day).max(1);
        format!("間隔 {}天 · {}天後複習", item.interval_days, remain).into()
    };

    let mut tag_strip = div().flex().flex_wrap().items_center().gap_1p5();
    for tag in &item.tags {
        let w = item.word.clone();
        let t = tag.clone();
        let act_rm_tag = on_action.clone();
        tag_strip = tag_strip.child(
            div()
                .px_2()
                .py(px(1.0))
                .rounded_full()
                .bg(rgb(0x1c3329))
                .hover(|s| s.bg(rgb(0x522b32)).border_color(rgb(0xfc8181)))
                .border_1()
                .border_color(rgb(0x2f6b50))
                .text_xs()
                .text_color(rgb(0x68d391))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                    act_rm_tag(
                        UiAction::Deck(DeckAction::RemoveTag {
                            word: w.clone(),
                            tag: t.clone(),
                        }),
                        window,
                        cx,
                    );
                })
                .child(format!("#{} ✕", tag)),
        );
    }

    if is_tagging_this {
        let act_cancel = on_action.clone();
        tag_strip = tag_strip.child(div().w(px(140.0)).child(tag_input)).child(
            div()
                .px_1p5()
                .py(px(2.0))
                .rounded_sm()
                .bg(rgb(0x28282e))
                .hover(|s| s.bg(rgb(0x3a3a44)))
                .text_xs()
                .text_color(rgb(0xa0aec0))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                    act_cancel(UiAction::Deck(DeckAction::CancelTagging), window, cx);
                })
                .child("取消"),
        );
    } else {
        let w_start = item.word.clone();
        let act_start = on_action.clone();
        tag_strip = tag_strip.child(
            div()
                .px_2()
                .py(px(1.0))
                .rounded_full()
                .bg(rgb(0x22222a))
                .hover(|s| s.bg(rgb(0x3182ce)).text_color(rgb(0xffffff)))
                .border_1()
                .border_color(rgb(0x3a3a48))
                .text_xs()
                .text_color(rgb(0x90cdf4))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                    act_start(
                        UiAction::Deck(DeckAction::StartTagging(w_start.clone())),
                        window,
                        cx,
                    );
                })
                .child("＋ 標籤"),
        );
    }

    let inspect_w = item.word.clone();
    let remove_w = item.word.clone();
    let act_inspect = on_action.clone();
    let act_remove = on_action.clone();

    let mut row_card = div()
        .px_4()
        .py_3()
        .rounded_lg()
        .bg(rgb(0x25252b))
        .hover(|s| s.bg(rgb(0x2c2c34)))
        .border_1()
        .border_color(if is_tagging_this {
            rgb(0x4a90e2)
        } else {
            rgb(0x36363e)
        })
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w(px(140.0))
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xffffff))
                                .child(item.word.clone()),
                        )
                        .child(speak_btn("🔊", item.word.clone(), Accent::Us))
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .text_color(rgb(0xd0d0dc))
                                .child(zh_text),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .child(tag_strip)
                        .child(
                            div()
                                .px_2p5()
                                .py(px(2.0))
                                .rounded_full()
                                .bg(if is_due { rgb(0x3d321c) } else { rgb(0x1c3329) })
                                .text_xs()
                                .text_color(if is_due { rgb(0xf6e05e) } else { rgb(0x68d391) })
                                .child(stage_label),
                        )
                        .child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded_sm()
                                .bg(rgb(0x28282e))
                                .hover(|s| s.bg(rgb(0x4a90e2)).text_color(rgb(0xffffff)))
                                .text_xs()
                                .cursor_pointer()
                                .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                    act_inspect(
                                        UiAction::InspectWordInDict(inspect_w.clone()),
                                        window,
                                        cx,
                                    );
                                })
                                .child("🔍 圖譜"),
                        )
                        .child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded_sm()
                                .hover(|s| s.bg(rgb(0x522b32)).text_color(rgb(0xfc8181)))
                                .text_xs()
                                .text_color(rgb(0x718096))
                                .cursor_pointer()
                                .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                    act_remove(
                                        UiAction::Deck(DeckAction::ToggleWord(remove_w.clone())),
                                        window,
                                        cx,
                                    );
                                })
                                .child("✕"),
                        ),
                ),
        );

    if is_tagging_this {
        let suggestions: Vec<&String> = all_tag_names
            .iter()
            .filter(|t| !item.tags.contains(t))
            .collect();

        if !suggestions.is_empty() {
            row_card = row_card.child(
                div()
                    .pl_2()
                    .pt_1()
                    .border_t_1()
                    .border_color(rgb(0x32323c))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .text_xs()
                    .child(div().text_color(rgb(0x9a9aa6)).child("點選既有標籤："))
                    .children(suggestions.into_iter().map(|tag| {
                        let w = item.word.clone();
                        let t = tag.clone();
                        let act_add = on_action.clone();
                        div()
                            .px_2()
                            .py(px(1.0))
                            .rounded_full()
                            .bg(rgb(0x1c2e42))
                            .hover(|s| s.bg(rgb(0x2b4c7e)).text_color(rgb(0xffffff)))
                            .border_1()
                            .border_color(rgb(0x3b638f))
                            .text_color(rgb(0x90cdf4))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                act_add(
                                    UiAction::Deck(DeckAction::AddTag {
                                        word: w.clone(),
                                        tag: t.clone(),
                                    }),
                                    window,
                                    cx,
                                );
                            })
                            .child(format!("＋ #{}", tag))
                    })),
            );
        }
    }
    row_card
}
