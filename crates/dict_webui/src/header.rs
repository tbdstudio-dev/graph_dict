use crate::models::{AppTab, UiAction};
use gpui::{App, FontWeight, MouseButton, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

pub fn render_header(
    active_tab: AppTab,
    deck_count: usize,
    on_action: Rc<dyn Fn(UiAction, &mut Window, &mut App)>,
) -> impl IntoElement {
    let tab_btn = |label: String, tab: AppTab| {
        let is_active = active_tab == tab;
        let on_act = on_action.clone();
        div()
            .px_3p5()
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
        .h(px(48.0))
        .w_full()
        .px_5()
        .bg(rgb(0x131317))
        .border_b_1()
        .border_color(rgb(0x28282e))
        .flex()
        .items_center()
        .justify_between()
        .child(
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
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(tab_btn("🔍 詞典圖譜".into(), AppTab::Dictionary))
                .child(tab_btn(
                    format!("📚 我的單字本 ({})", deck_count),
                    AppTab::Decks,
                )),
        )
}
