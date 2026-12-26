use super::DictView;
use super::pills::filter_pill;
use crate::models::{GraphViewMode, UiAction};
use gpui::{CursorStyle, FontWeight, MouseButton, div, prelude::*, px, rgb};

impl DictView {
    pub(super) fn render_search_bar(
        &self,
        drawer: bool,
        narrow: bool,
        compact: bool,
        cx: &mut gpui::Context<Self>,
    ) -> impl IntoElement {
        let history = div()
            .flex_shrink_0()
            .rounded_md()
            .px_2()
            .py_2()
            .cursor_pointer()
            .text_sm()
            .text_color(rgb(0x91caff))
            .hover(|s| s.bg(rgb(0x233348)))
            .child(if drawer || self.sidebar_hidden {
                "歷史"
            } else {
                "‹ 收合"
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    if drawer {
                        this.drawer_open = true;
                        window.focus(&this.drawer_focus, cx);
                    } else {
                        this.sidebar_hidden = !this.sidebar_hidden;
                    }
                    cx.notify();
                }),
            );
        let filters = div()
            .flex()
            .items_center()
            .gap_1p5()
            .text_xs()
            .child(filter_pill("▲ 上位", 0x382d1a, 0xf6ad55))
            .child(filter_pill("≈ 同義", 0x1a3328, 0x68d391))
            .child(filter_pill("≠ 反義", 0x3b2025, 0xfc8181))
            .child(filter_pill("🧩 部分", 0x1c2e42, 0x63b3ed))
            .child(filter_pill("🔗 相關", 0x2c223d, 0xb794f4));
        let status = div()
            .text_xs()
            .text_color(rgb(0x9a9aa6))
            .truncate()
            .min_w_0()
            .child(self.result_text.clone());
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(0x28282e))
            .bg(rgb(0x16161a))
            .child(
                div()
                    .h(px(52.))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(history)
                    .child(
                        div()
                            .min_w_0()
                            .when(compact, |d| d.flex_1())
                            .when(!compact, |d| d.w(px(260.)))
                            .child(self.text_input.clone()),
                    )
                    .when(!compact, |d| d.child(filters))
                    .when(narrow && self.current_card.is_some(), |d| {
                        d.child(
                            div()
                                .cursor_pointer()
                                .rounded_md()
                                .px_2()
                                .py_2()
                                .text_sm()
                                .bg(rgb(0x243952))
                                .text_color(rgb(0xafd7ff))
                                .child(if self.show_graph { "釋義" } else { "圖譜" })
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.show_graph = !this.show_graph;
                                        cx.notify();
                                    }),
                                ),
                        )
                    })
                    .when(!narrow, |d| d.child(self.render_mode_switcher())),
            )
            .child(
                div()
                    .flex()
                    .px_3()
                    .pb_2()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(status)
                    .when(
                        narrow && self.show_graph && self.active_sentence.is_some(),
                        |d| d.child(self.render_mode_switcher()),
                    ),
            )
    }

    fn render_mode_switcher(&self) -> impl IntoElement {
        let has_sentence = self.active_sentence.is_some();

        div()
            .p(px(2.0))
            .rounded_md()
            .bg(rgb(0x101014))
            .border_1()
            .border_color(rgb(0x2d2d36))
            .flex()
            .items_center()
            .gap_1()
            .child(self.mode_tab("🌐 詞彙圖譜", GraphViewMode::WordGraph, true))
            .child(self.mode_tab("🧩 句子拆解", GraphViewMode::SentenceGraph, has_sentence))
    }

    fn mode_tab(
        &self,
        label: &'static str,
        mode: GraphViewMode,
        enabled: bool,
    ) -> impl IntoElement {
        let active = self.graph_mode == mode && enabled;
        let on_act = self.on_action.clone();

        div()
            .px_2p5()
            .py(px(3.0))
            .rounded_sm()
            .bg(if active { rgb(0x2b4c7e) } else { rgb(0x101014) })
            .hover(|s| {
                if !enabled {
                    s
                } else if active {
                    s.bg(rgb(0x315994))
                } else {
                    s.bg(rgb(0x22222a))
                }
            })
            .text_xs()
            .font_weight(if active {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(if !enabled {
                rgb(0x4a4a55)
            } else if active {
                rgb(0xffffff)
            } else {
                rgb(0x9a9aa6)
            })
            .cursor(if enabled {
                CursorStyle::PointingHand
            } else {
                CursorStyle::Arrow
            })
            .on_mouse_down(MouseButton::Left, move |_e, win, cx| {
                if enabled {
                    on_act(UiAction::SetGraphViewMode(mode), win, cx);
                }
            })
            .child(label)
    }
}
