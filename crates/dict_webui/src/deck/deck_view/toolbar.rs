use super::DeckListView;
use crate::models::{DeckAction, DeckFilter, UiAction};
use gpui::{MouseButton, SharedString, div, prelude::*, px, rgb};
use std::collections::BTreeSet;

impl DeckListView {
    pub(super) fn render_toolbar(
        &self,
        total_count: usize,
        due_count: usize,
        untagged_count: usize,
        all_tags: &BTreeSet<String>,
        active_filter: &DeckFilter,
    ) -> impl IntoElement {
        let act_demo = self.on_action.clone();
        let act_practice = self.on_action.clone();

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
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .flex_wrap()
                    .child(self.filter_chip(
                        format!("今日到期 ({})", due_count),
                        *active_filter == DeckFilter::DueToday,
                        DeckFilter::DueToday,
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
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("btn-load-demo")
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .bg(rgb(0x27272a))
                            .border_1()
                            .border_color(rgb(0x3f3f46))
                            .text_size(px(12.0))
                            .text_color(rgb(0xa1a1aa))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x3f3f46)).text_color(rgb(0xf4f4f5)))
                            .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                                act_demo(UiAction::Deck(DeckAction::LoadMockDemo), w, cx);
                            })
                            .child("🧪 載入假資料"),
                    )
                    .child(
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
        let on_act = self.on_action.clone();
        div()
            .w_full()
            .py(px(48.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.0))
            .text_color(rgb(0x71717a))
            .child(div().text_size(px(14.0)).child("目前篩選條件下沒有單字"))
            .child(
                div()
                    .id("empty-load-demo")
                    .px(px(14.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(rgb(0x27272a))
                    .border_1()
                    .border_color(rgb(0x3f3f46))
                    .text_size(px(12.0))
                    .text_color(rgb(0xd4d4d8))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x3f3f46)))
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                        on_act(UiAction::Deck(DeckAction::LoadMockDemo), w, cx);
                    })
                    .child("🧪 載入 3 筆測試假資料（僅記憶體）"),
            )
    }
}
