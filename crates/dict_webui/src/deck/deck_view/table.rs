use super::DeckListView;
use crate::deck::DeckView;
use crate::models::{
    DeckAction, DeckEditField, DeckSortColumn, DeckState, SavedSense, UiAction, VocabItem,
    format_pos_label, review_date,
};
use crate::text_input::TextInput;
use crate::tts;
use gpui::{Entity, MouseButton, Pixels, SharedString, div, prelude::*, px, rgb};

impl DeckListView {
    pub(super) fn render_table_header(&self, state: &DeckState) -> impl IntoElement {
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
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(rgb(0xa1a1aa))
            .child(self.sort_header("單字", DeckSortColumn::Word, px(110.0), state))
            .child(div().w(px(105.0)).child("音標（點擊發音）"))
            .child(self.sort_header("詞性", DeckSortColumn::Pos, px(85.0), state))
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.0))
                    .child("核心釋義（點擊編輯 · ＋ 新增）"),
            )
            .child(div().w(px(170.0)).child("助記筆記"))
            .child(div().w(px(140.0)).child("標籤"))
            .child(self.sort_header(
                "記憶狀態 / 下次複習",
                DeckSortColumn::NextReview,
                px(135.0),
                state,
            ))
            .child(div().w(px(64.0)).flex().justify_end().child("操作"))
    }

    pub(super) fn render_sort_bar(&self, state: &DeckState) -> impl IntoElement {
        div()
            .flex()
            .flex_shrink_0()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .bg(rgb(0x202024))
            .text_sm()
            .text_color(rgb(0xa1a1aa))
            .child("排序")
            .child(self.sort_header("單字", DeckSortColumn::Word, px(54.), state))
            .child(self.sort_header("詞性", DeckSortColumn::Pos, px(54.), state))
            .child(self.sort_header("下次複習", DeckSortColumn::NextReview, px(84.), state))
    }

    fn sort_header(
        &self,
        title: &'static str,
        col: DeckSortColumn,
        width: Pixels,
        state: &DeckState,
    ) -> impl IntoElement {
        let active = state.sort_col == col;
        let arrow = if active {
            if state.sort_asc { " ↑" } else { " ↓" }
        } else {
            " ↕"
        };
        let on_act = self.on_action.clone();

        div()
            .id(SharedString::from(format!("sort-header-{:?}", col)))
            .w(width)
            .text_color(if active { rgb(0x60a5fa) } else { rgb(0xa1a1aa) })
            .cursor_pointer()
            .hover(|s| s.text_color(rgb(0xf4f4f5)))
            .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                on_act(UiAction::Deck(DeckAction::ToggleSort(col)), w, cx);
            })
            .child(format!("{}{}", title, arrow))
    }

    pub(super) fn render_table_row(
        &self,
        idx: usize,
        item: &VocabItem,
        today: u32,
        deck: &DeckView,
        compact: bool,
    ) -> impl IntoElement {
        let word = item.word.clone();
        let active_field = if deck.state.tagging_word.as_deref() == Some(word.as_str()) {
            deck.state.editing_field.as_ref()
        } else {
            None
        };

        let show_reviews = self.on_action.clone();
        let review_word = word.clone();
        let last = item
            .last_review_day()
            .map(|day| format!("上次 {}", review_date(day)))
            .unwrap_or_else(|| "尚未複習".into());
        let (status_text, status_color) = if item.grace_until() < today {
            (
                format!("逾期 {} 天", today - item.grace_until()),
                rgb(0xf87171),
            )
        } else if item.due_day() < today {
            ("寬限期內".to_string(), rgb(0xfbbf24))
        } else if item.due_day() == today {
            ("今天到期".to_string(), rgb(0xfbbf24))
        } else if item.stage() >= 8 {
            ("已掌握".into(), rgb(0x4ade80))
        } else {
            (format!("{} 天後", item.due_day() - today), rgb(0x60a5fa))
        };

        let mut unique_pos: Vec<String> = Vec::new();
        let raw_pos_iter = if item.dict_pos.is_empty() {
            item.senses
                .iter()
                .map(|s| s.pos.as_str())
                .collect::<Vec<_>>()
        } else {
            item.dict_pos.iter().map(|p| p.as_str()).collect::<Vec<_>>()
        };
        for raw in raw_pos_iter {
            let label = format_pos_label(raw);
            if label != "-" && !unique_pos.contains(&label) {
                unique_pos.push(label);
            }
        }

        let act_inspect = self.on_action.clone();
        let act_remove = self.on_action.clone();
        let w_inspect = word.clone();
        let w_speak = word.clone();
        let w_remove = word.clone();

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
            .items_start()
            .gap(px(10.0))
            .hover(|s| s.bg(rgb(0x222227)))
            .child(
                div()
                    .id(SharedString::from(format!("row-word-{}", word)))
                    .when(!compact, |d| d.w(px(110.)))
                    .max_w_full()
                    .text_xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(0xf4f4f5))
                    .cursor_pointer()
                    .hover(|s| s.text_color(rgb(0x60a5fa)))
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                        act_inspect(UiAction::InspectWordInDict(w_inspect.clone()), w, cx);
                    })
                    .child(word.clone()),
            )
            .child(
                div()
                    .id(SharedString::from(format!("row-ipa-{}", word)))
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
                    .on_mouse_down(MouseButton::Left, move |_, _, _| {
                        tts::speak(&w_speak, tts::Accent::Us);
                    })
                    .child(if item.phonetic.is_empty() {
                        "🔊 發音".into()
                    } else {
                        format!("🔊 {}", item.phonetic)
                    }),
            )
            .child(
                div()
                    .when(!compact, |d| d.w(px(85.)))
                    .max_w_full()
                    .flex()
                    .flex_wrap()
                    .gap(px(4.0))
                    .children(unique_pos.into_iter().map(|pos| {
                        div()
                            .px(px(5.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .bg(rgb(0x2e1065))
                            .text_sm()
                            .text_color(rgb(0xd8b4fe))
                            .child(pos)
                    })),
            )
            .child(self.render_senses_cell(compact, item, active_field, &self.sense_input))
            .child(self.render_note_cell(compact, item, active_field, &self.sense_input))
            .child(self.render_tags_cell(compact, item, active_field, &self.tag_input))
            .child(
                div()
                    .when(!compact, |d| d.w(px(135.)))
                    .when(compact, |d| d.flex_1())
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .text_sm()
                    .text_color(rgb(0xd4d4d8))
                    .child(
                        div()
                            .text_color(status_color)
                            .child(format!("{} · {} 次", status_text, item.review_count)),
                    )
                    .child(last)
                    .child(format!("下次 {}", review_date(item.due_day())))
                    .child(
                        div()
                            .id(SharedString::from(format!("reviews-{word}")))
                            .cursor_pointer()
                            .text_color(rgb(0x93c5fd))
                            .hover(|s| s.text_color(rgb(0xffffff)))
                            .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                                show_reviews(
                                    UiAction::Deck(DeckAction::ShowReviews(review_word.clone())),
                                    w,
                                    cx,
                                );
                            })
                            .child("複習紀錄與重設 ›"),
                    ),
            )
            .child(
                div().w(px(64.0)).flex().justify_end().child(
                    div()
                        .id(SharedString::from(format!("del-btn-{}", word)))
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(4.0))
                        .bg(rgb(0x27272a))
                        .text_sm()
                        .text_color(rgb(0xf87171))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x450a0a)))
                        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                            act_remove(
                                UiAction::Deck(DeckAction::RequestRemoveWord(w_remove.clone())),
                                w,
                                cx,
                            );
                        })
                        .child("🗑 刪除"),
                ),
            )
    }

    fn render_senses_cell(
        &self,
        compact: bool,
        item: &VocabItem,
        active_field: Option<&DeckEditField>,
        input: &Entity<TextInput>,
    ) -> impl IntoElement {
        let can_remove = item.senses.len() > 1;
        let is_adding_new = matches!(active_field, Some(DeckEditField::NewSense));

        div()
            .when(compact, |d| d.w_full())
            .when(!compact, |d| d.flex_1().min_w(px(220.)))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .children(item.senses.iter().enumerate().map(|(idx, sense)| {
                self.render_sense_item(
                    &item.word,
                    idx,
                    sense,
                    can_remove && idx > 0,
                    active_field,
                    input,
                )
            }))
            .child(if is_adding_new {
                inline_input_box(input.clone(), 0x3b82f6, None).into_any_element()
            } else {
                let w_add = item.word.clone();
                let on_act = self.on_action.clone();
                div()
                    .id(SharedString::from(format!("add-sense-btn-{}", w_add)))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .text_xs()
                    .text_color(rgb(0x71717a))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x27272a)).text_color(rgb(0x93c5fd)))
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                        on_act(
                            UiAction::Deck(DeckAction::OpenAddSensePicker {
                                word: w_add.clone(),
                            }),
                            w,
                            cx,
                        );
                    })
                    .child("＋ 新增解釋")
                    .into_any_element()
            })
    }
    fn render_sense_item(
        &self,
        word: &str,
        idx: usize,
        sense: &SavedSense,
        show_delete: bool,
        active_field: Option<&DeckEditField>,
        input: &Entity<TextInput>,
    ) -> gpui::AnyElement {
        let sid = sense.id.clone();
        let is_editing_this =
            matches!(active_field, Some(DeckEditField::EditSense(id)) if id == &sid);

        if is_editing_this {
            return inline_input_box(input.clone(), 0x3b82f6, None).into_any_element();
        }

        let w_pos = word.to_string();
        let sid_pos = sid.clone();
        let act_pos = self.on_action.clone();

        let w_edit = word.to_string();
        let sid_edit = sid.clone();
        let act_edit = self.on_action.clone();

        let w_del = word.to_string();
        let sid_del = sid.clone();
        let act_del = self.on_action.clone();

        let pos_label = format_pos_label(&sense.pos);

        div()
            .id(SharedString::from(format!("sense-row-{}", sid)))
            .px(px(6.0))
            .py(px(2.0))
            .rounded(px(4.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.0))
            .hover(|s| s.bg(rgb(0x2c2c32)))
            .child(
                div()
                    .id(SharedString::from(format!("sense-pos-{}", sid_pos)))
                    .px(px(5.0))
                    .py(px(1.0))
                    .rounded(px(4.0))
                    .bg(rgb(0x2e1065))
                    .text_xs()
                    .text_color(rgb(0xd8b4fe))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x4c1d95)).text_color(rgb(0xffffff)))
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                        cx.stop_propagation();
                        act_pos(
                            UiAction::Deck(DeckAction::OpenSensePosPicker {
                                word: w_pos.clone(),
                                sense_id: sid_pos.clone(),
                            }),
                            w,
                            cx,
                        );
                    })
                    .child(pos_label),
            )
            .child(
                div()
                    .id(SharedString::from(format!("sense-gloss-{}", sid_edit)))
                    .flex_1()
                    .text_base()
                    .font_weight(if idx == 0 {
                        gpui::FontWeight::MEDIUM
                    } else {
                        gpui::FontWeight::NORMAL
                    })
                    .text_color(if idx == 0 {
                        rgb(0xf4f4f5)
                    } else {
                        rgb(0xd4d4d8)
                    })
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                        act_edit(
                            UiAction::Deck(DeckAction::StartEditField {
                                word: w_edit.clone(),
                                field: DeckEditField::EditSense(sid_edit.clone()),
                            }),
                            w,
                            cx,
                        );
                    })
                    .child(sense.gloss.clone()),
            )
            .when(show_delete, |el| {
                el.child(
                    div()
                        .id(SharedString::from(format!("rm-sense-{}", sid_del)))
                        .px(px(4.0))
                        .rounded(px(3.0))
                        .text_xs()
                        .text_color(rgb(0x71717a))
                        .hover(|s| s.bg(rgb(0x3f2228)).text_color(rgb(0xf87171)))
                        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                            cx.stop_propagation();
                            act_del(
                                UiAction::Deck(DeckAction::RemoveSense {
                                    word: w_del.clone(),
                                    sense_id: sid_del.clone(),
                                }),
                                w,
                                cx,
                            );
                        })
                        .child("×"),
                )
            })
            .into_any_element()
    }

    fn render_note_cell(
        &self,
        compact: bool,
        item: &VocabItem,
        active_field: Option<&DeckEditField>,
        input: &Entity<TextInput>,
    ) -> impl IntoElement {
        let is_editing_note = matches!(active_field, Some(DeckEditField::Note));
        let word = item.word.clone();
        let on_act = self.on_action.clone();

        div()
            .when(compact, |d| d.w_full())
            .when(!compact, |d| d.w(px(170.)))
            .child(if is_editing_note {
                inline_input_box(input.clone(), 0x10b981, None).into_any_element()
            } else {
                div()
                    .id(SharedString::from(format!("edit-note-{}", word)))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x27272a)))
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                        on_act(
                            UiAction::Deck(DeckAction::StartEditField {
                                word: word.clone(),
                                field: DeckEditField::Note,
                            }),
                            w,
                            cx,
                        );
                    })
                    .child(match &item.note {
                        Some(n) => div()
                            .text_sm()
                            .text_color(rgb(0x34d399))
                            .child(format!("📝 {}", n)),
                        None => div()
                            .text_sm()
                            .text_color(rgb(0x52525b))
                            .child("📝 新增筆記"),
                    })
                    .into_any_element()
            })
    }

    fn render_tags_cell(
        &self,
        compact: bool,
        item: &VocabItem,
        active_field: Option<&DeckEditField>,
        input: &Entity<TextInput>,
    ) -> impl IntoElement {
        let is_editing_tag = matches!(active_field, Some(DeckEditField::Tag));
        let word = item.word.clone();
        let on_act = self.on_action.clone();

        div()
            .when(compact, |d| d.w_full())
            .when(!compact, |d| d.w(px(140.)))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.0))
            .children(item.tags.iter().map(|tag| {
                let w_str = word.clone();
                let t_str = tag.clone();
                let act_rm = self.on_action.clone();

                div()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(rgb(0x1e3a5f))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .text_sm()
                    .text_color(rgb(0x93c5fd))
                    .child(format!("#{}", tag))
                    .child(
                        div()
                            .id(SharedString::from(format!("rm-tag-{}-{}", w_str, t_str)))
                            .cursor_pointer()
                            .hover(|s| s.text_color(rgb(0xf87171)))
                            .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                                act_rm(
                                    UiAction::Deck(DeckAction::RemoveTag {
                                        word: w_str.clone(),
                                        tag: t_str.clone(),
                                    }),
                                    w,
                                    cx,
                                );
                            })
                            .child("🆇"),
                    )
            }))
            .child(if is_editing_tag {
                inline_input_box(input.clone(), 0x3b82f6, Some(px(110.0))).into_any_element()
            } else {
                div()
                    .id(SharedString::from(format!("add-tag-btn-{}", word)))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(rgb(0x27272a))
                    .text_sm()
                    .text_color(rgb(0xa1a1aa))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x3f3f46)).text_color(rgb(0xffffff)))
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                        on_act(
                            UiAction::Deck(DeckAction::StartTagging(word.clone())),
                            w,
                            cx,
                        );
                    })
                    .child("＋")
                    .into_any_element()
            })
    }
}

fn inline_input_box(
    input: Entity<TextInput>,
    border_hex: u32,
    width: Option<Pixels>,
) -> impl IntoElement {
    div()
        .when_some(width, |el, w| el.w(w))
        .when(width.is_none(), |el| el.w_full())
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(4.0))
        .bg(rgb(0x27272a))
        .border_1()
        .border_color(rgb(border_hex))
        .child(input)
}
