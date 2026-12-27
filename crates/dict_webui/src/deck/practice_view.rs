use super::{DeckView, actions::current_day};
use crate::models::{DeckAction, UiAction, VocabItem, format_pos_label};
use crate::text_input::{SubmitEvent, TextInput};
use crate::tts;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, MouseButton, SharedString, Subscription, Window,
    div, prelude::*, px, rgb,
};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub struct PracticeView {
    deck: Entity<DeckView>,
    inputs: HashMap<String, Entity<TextInput>>,
    input_subs: HashMap<String, [Subscription; 3]>,
    wrong_words: HashSet<String>,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
    _deck_sub: Subscription,
}

impl PracticeView {
    pub fn new(
        deck: Entity<DeckView>,
        on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
        cx: &mut Context<Self>,
    ) -> Self {
        let deck_sub = cx.observe(&deck, |_, _, cx| cx.notify());
        Self {
            deck,
            inputs: HashMap::new(),
            input_subs: HashMap::new(),
            wrong_words: HashSet::new(),
            on_action,
            _deck_sub: deck_sub,
        }
    }

    fn ensure_inputs(&mut self, due_words: &[String], window: &mut Window, cx: &mut Context<Self>) {
        let active_set: HashSet<&str> = due_words.iter().map(String::as_str).collect();
        self.inputs.retain(|w, _| active_set.contains(w.as_str()));
        self.input_subs
            .retain(|w, _| active_set.contains(w.as_str()));
        self.wrong_words.retain(|w| active_set.contains(w.as_str()));

        for word in due_words {
            if self.inputs.contains_key(word) {
                continue;
            }
            let input = cx.new(|cx| TextInput {
                focus_handle: cx.focus_handle(),
                content: "".into(),
                placeholder: "輸入這個單字...".into(),
                selected_range: 0..0,
                selection_reversed: false,
                marked_range: None,
                last_layout: None,
                last_bounds: None,
                is_selecting: false,
            });
            let w_sub = word.clone();
            let sub = cx.subscribe(&input, move |this, _, ev: &SubmitEvent, cx| {
                this.confirm_word(&w_sub, &ev.0, cx);
            });
            // The answer is drawn by the row, outside the input's own render tree.
            let focus = input.read(cx).focus_handle.clone();
            let on_focus = cx.on_focus(&focus, window, |_, _, cx| cx.notify());
            let on_blur = cx.on_blur(&focus, window, |_, _, cx| cx.notify());
            self.inputs.insert(word.clone(), input);
            self.input_subs
                .insert(word.clone(), [sub, on_focus, on_blur]);
        }
    }

    fn confirm_word(&mut self, word: &str, typed: &str, cx: &mut Context<Self>) {
        tts::speak(word, tts::Accent::Us);

        if !typed.trim().eq_ignore_ascii_case(word.trim()) {
            self.wrong_words.insert(word.to_string());
            cx.notify();
            return;
        }

        self.wrong_words.remove(word);
        let today = current_day();
        self.deck.update(cx, |deck, cx| {
            if let Some(item) = deck.vocab_book.get_mut(word)
                && item.complete_review(today)
            {
                deck.sync_vocab_upsert(word, cx);
                cx.notify();
            }
        });
        cx.notify();
    }
}
impl PracticeView {
    fn render_row(
        &self,
        idx: usize,
        compact: bool,
        masked: bool,
        today: u32,
        item: &VocabItem,
        input: Entity<TextInput>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let word = item.word.clone();
        let w_speak = word.clone();
        let w_confirm = word.clone();
        let input_for_btn = input.clone();
        let focus = input.read(cx).focus_handle.clone();
        let late = today.saturating_sub(item.grace_until());
        let (stage, days) = item.next_step(today);
        let is_wrong = self.wrong_words.contains(&word);

        div()
            .w_full()
            .flex_shrink_0()
            .when(compact, |d| d.flex_wrap().px_3())
            .when(!compact, |d| d.px_5())
            .py(px(10.0))
            .bg(if idx % 2 == 0 {
                rgb(0x161618)
            } else {
                rgb(0x1a1a1e)
            })
            .border_b_1()
            .border_color(rgb(0x27272a))
            .flex()
            .items_center()
            .gap(px(10.0))
            .hover(|s| s.bg(rgb(0x222227)))
            .child(
                div()
                    .when(!compact, |d| d.w(px(110.)))
                    .max_w_full()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xf4f4f5))
                    .flex()
                    .flex_col()
                    .when(masked, |d| {
                        d.flex()
                            .items_center()
                            .h(px(28.))
                            .child(div().w(px(92.)).h(px(18.)).rounded_md().bg(rgb(0x42424c)))
                    })
                    .when(!masked, |d| d.child(word))
                    .when(late == 0 && today > item.due_day(), |el| {
                        el.child(div().text_xs().text_color(rgb(0x93c5fd)).child("寬限期內"))
                    })
                    .when(late > 0, |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(rgb(0xfbbf24))
                                .child(format!("逾期 {late} 天")),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x93c5fd))
                            .child(format!("答對 → 第{stage}階 · {days}天")),
                    ),
            )
            .child(
                div()
                    .id(SharedString::from(format!("practice-ipa-{}", w_speak)))
                    .when(!compact, |d| d.w(px(105.)))
                    .max_w_full()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(rgb(0x252529))
                    .text_base()
                    .text_color(rgb(0xa1a1aa))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x323238)).text_color(rgb(0x93c5fd)))
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        if masked {
                            window.focus(&focus, cx);
                        }
                        tts::speak(&w_speak, tts::Accent::Us);
                    })
                    .child(if masked || item.phonetic.is_empty() {
                        "🔊 發音".into()
                    } else {
                        format!("🔊 {}", item.phonetic)
                    }),
            )
            .child(
                div()
                    .when(compact, |d| d.w_full())
                    .when(!compact, |d| {
                        d.flex_1().min_w(px(180.)).max_w(px(460.)).pl(px(10.))
                    })
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .children(item.senses.iter().enumerate().map(|(s_idx, s)| {
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .px(px(5.0))
                                    .py(px(1.0))
                                    .rounded(px(4.0))
                                    .bg(rgb(0x2e1065))
                                    .text_xs()
                                    .text_color(rgb(0xd8b4fe))
                                    .child(format_pos_label(&s.pos)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_base()
                                    .font_weight(if s_idx == 0 {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if s_idx == 0 {
                                        rgb(0xf4f4f5)
                                    } else {
                                        rgb(0xd4d4d8)
                                    })
                                    .child(s.gloss.clone()),
                            )
                    })),
            )
            .child(
                div()
                    .when(compact, |d| d.flex_1().min_w_0())
                    .when(!compact, |d| d.w(px(300.)))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(rgb(0x27272a))
                    .border_1()
                    .border_color(if is_wrong {
                        rgb(0xf87171)
                    } else {
                        rgb(0x3b82f6)
                    })
                    .child(input),
            )
            .child(
                div()
                    .id(SharedString::from(format!("confirm-mem-{}", w_confirm)))
                    .w(px(56.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(rgb(0x2563eb))
                    .hover(|s| s.bg(rgb(0x1d4ed8)))
                    .flex()
                    .justify_center()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xffffff))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            if masked {
                                window.focus(&input_for_btn.read(cx).focus_handle.clone(), cx);
                            }
                            let typed = input_for_btn.read(cx).content.to_string();
                            this.confirm_word(&w_confirm, &typed, cx);
                        }),
                    )
                    .child("確定"),
            )
            .into_any_element()
    }
}

impl Render for PracticeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let today = current_day();
        let mut due_items: Vec<VocabItem> = self
            .deck
            .read(cx)
            .vocab_book
            .values()
            .filter(|item| item.due_day() <= today)
            .cloned()
            .collect();
        due_items.sort_by(|a, b| {
            a.due_day()
                .cmp(&b.due_day())
                .then_with(|| a.word.to_lowercase().cmp(&b.word.to_lowercase()))
        });

        let due_words: Vec<String> = due_items.iter().map(|i| i.word.clone()).collect();
        self.ensure_inputs(&due_words, window, cx);

        let is_empty = due_items.is_empty();
        let on_back = self.on_action.clone();
        let mut rows = Vec::with_capacity(due_items.len());
        let compact = window.viewport_size().width < px(850.);
        for (idx, item) in due_items.iter().enumerate() {
            if let Some(input) = self.inputs.get(&item.word).cloned() {
                let masked = input.read(cx).focus_handle.is_focused(window);
                rows.push(self.render_row(idx, compact, masked, today, item, input, cx));
            }
        }

        div()
            .flex_1()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(rgb(0x161618))
            .child(
                div()
                    .w_full()
                    .px(px(20.0))
                    .py(px(12.0))
                    .bg(rgb(0x1c1c1f))
                    .border_b_1()
                    .border_color(rgb(0x2e2e32))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(999.0))
                            .bg(rgb(0x2563eb))
                            .text_size(px(12.0))
                            .text_color(rgb(0xffffff))
                            .child(format!("今日到期 ({})", due_items.len())),
                    )
                    .child(
                        div()
                            .id("btn-back-to-deck")
                            .px(px(14.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(rgb(0x27272a))
                            .hover(|s| s.bg(rgb(0x3f3f46)))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xd4d4d8))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                                on_back(UiAction::Deck(DeckAction::BackToList), w, cx);
                            })
                            .child("← 返回單字列表"),
                    ),
            )
            .when(!compact, |d| {
                d.child(
                    div()
                        .w_full()
                        .px(px(20.0))
                        .py(px(8.0))
                        .bg(rgb(0x202024))
                        .border_b_1()
                        .border_color(rgb(0x2e2e32))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xa1a1aa))
                        .child(div().w(px(110.0)).child("單字"))
                        .child(div().w(px(105.0)).child("音標（點擊發音）"))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(180.0))
                                .max_w(px(460.0))
                                .pl(px(10.0))
                                .child("核心釋義"),
                        )
                        .child(div().w(px(300.0)).child("輸入拼寫"))
                        .child(div().w(px(56.0)).child("")),
                )
            })
            .child(
                div()
                    .id("practice-table-scroll")
                    .flex_1()
                    .w_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .when(is_empty, |el| {
                        el.child(
                            div()
                                .w_full()
                                .py(px(48.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(12.0))
                                .text_color(rgb(0x71717a))
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .child("過期與今天到期的單字都記完了"),
                                ),
                        )
                    })
                    .children(rows),
            )
    }
}
