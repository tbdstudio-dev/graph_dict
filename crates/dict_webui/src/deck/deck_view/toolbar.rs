use super::DeckListView;
use crate::models::{DeckAction, DeckFilter, UiAction};
use gpui::{MouseButton, SharedString, div, prelude::*, px, rgb};
use std::collections::BTreeSet;

impl DeckListView {
    pub(super) fn render_toolbar(
        &self,
        total_count: usize,
        due_count: usize,
        reviewed_count: usize,
        untagged_count: usize,
        all_tags: &BTreeSet<String>,
        active_filter: &DeckFilter,
        compact: bool,
    ) -> impl IntoElement {
        let act_practice = self.on_action.clone();

        div()
            .w_full()
            .flex_shrink_0()
            .when(compact, |d| d.flex_wrap().px_3())
            .when(!compact, |d| d.px_5())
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
                    .id("deck-filters")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .when(compact, |d| d.w_full().max_h(px(106.)).overflow_y_scroll())
                    .flex_wrap()
                    .child(self.filter_chip(
                        format!("今日到期 ({})", due_count),
                        *active_filter == DeckFilter::DueToday,
                        DeckFilter::DueToday,
                    ))
                    .child(self.filter_chip(
                        format!("曾複習 ({reviewed_count})"),
                        *active_filter == DeckFilter::Reviewed,
                        DeckFilter::Reviewed,
                    ))
                    .child(self.filter_chip(
                        format!("全部單字 ({})", total_count),
                        *active_filter == DeckFilter::All,
                        DeckFilter::All,
                    ))
                    .child(self.filter_chip(
                        format!("未分類 ({})", untagged_count),
                        *active_filter == DeckFilter::Untagged,
                        DeckFilter::Untagged,
                    ))
                    .children(all_tags.iter().map(|tag| {
                        let target = DeckFilter::Tag(tag.clone());
                        self.filter_chip(format!("#{}", tag), *active_filter == target, target)
                    })),
            )
            .child(
                div().flex().items_center().gap(px(8.0)).child(
                    div()
                        .id("btn-start-practice")
                        .px(px(14.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(rgb(0x2563eb))
                        .text_size(px(12.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgb(0xffffff))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x1d4ed8)))
                        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                            act_practice(UiAction::Deck(DeckAction::StartPractice), w, cx);
                        })
                        .child(format!("▶ 開始記憶練習 ({})", due_count)),
                ),
            )
    }

    fn filter_chip(&self, label: String, active: bool, filter: DeckFilter) -> impl IntoElement {
        let on_act = self.on_action.clone();
        div()
            .id(SharedString::from(format!("filter-{}", label)))
            .px(px(10.0))
            .py(px(4.0))
            .rounded(px(999.0))
            .bg(if active { rgb(0x2563eb) } else { rgb(0x27272a) })
            .text_size(px(12.0))
            .text_color(if active { rgb(0xffffff) } else { rgb(0xd4d4d8) })
            .cursor_pointer()
            .hover(|s| s.bg(if active { rgb(0x1d4ed8) } else { rgb(0x3f3f46) }))
            .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                on_act(UiAction::Deck(DeckAction::SetFilter(filter.clone())), w, cx);
            })
            .child(label)
    }

    pub(super) fn render_empty_state(&self) -> impl IntoElement {
        div()
            .w_full()
            .py(px(48.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.0))
            .text_color(rgb(0x71717a))
            .child(div().text_size(px(14.0)).child("目前篩選條件下沒有單字"))
    }
}
