use crate::models::PeekState;
use crate::tts::Accent;
use crate::ui::speak_btn;
use gpui::{App, FontWeight, MouseButton, Window, div, prelude::*, px, rgb, rgba};
use std::rc::Rc;

pub(super) fn render_peek_card<F>(state: &PeekState, on_select_word: Rc<F>) -> impl IntoElement
where
    F: Fn(&String, &mut Window, &mut App) + 'static,
{
    let (word_title, ipa_text, body_text, body_color, can_dive) = match state {
        PeekState::Loading(w) => (
            w.clone(),
            "正在查詢詞庫...".to_string(),
            "⏳ 載入中...".to_string(),
            rgb(0x90cdf4),
            false,
        ),
        PeekState::NotFound(w) => (
            w.clone(),
            "US: -".to_string(),
            "⚠️ 本地詞庫尚未收錄此單字".to_string(),
            rgb(0xfc8181),
            false,
        ),
        PeekState::Loaded(peek) => {
            let zh_list: Vec<&str> = peek
                .senses
                .iter()
                .filter(|s| s.lang_code.to_lowercase().starts_with("zh"))
                .map(|s| s.gloss.as_str())
                .take(3)
                .collect();

            let preview = if !zh_list.is_empty() {
                zh_list.join(" ； ")
            } else {
                peek.senses
                    .first()
                    .map(|s| s.gloss.clone())
                    .unwrap_or_else(|| "無釋義資料".into())
            };

            (
                peek.word.clone(),
                format!("US: {}", peek.ipa_us.as_deref().unwrap_or("-")),
                preview,
                rgb(0xf6e05e),
                true,
            )
        }
    };

    let jump_word = word_title.clone();

    div()
        .w(px(320.0))
        .p_3()
        .rounded_lg()
        .bg(rgba(0x1e1e26f2))
        .border_1()
        .border_color(if can_dive {
            rgb(0x4a90e2)
        } else {
            rgb(0x4a5568)
        })
        .shadow_xl()
        .absolute()
        .bottom_3()
        .right_4()
        .flex()
        .flex_col()
        .gap_1p5()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xffffff))
                                .child(word_title.clone()),
                        )
                        .child(speak_btn("🔊", word_title, Accent::Us)),
                )
                .when(can_dive, |d| {
                    d.child(
                        div()
                            .px_2()
                            .py(px(2.0))
                            .rounded_sm()
                            .bg(rgb(0x2b4c7e))
                            .hover(|s| s.bg(rgb(0x3182ce)))
                            .text_xs()
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                                on_select_word(&jump_word, window, cx);
                            })
                            .child("深入探索 ➡"),
                    )
                }),
        )
        .child(div().text_xs().text_color(rgb(0xa0aec0)).child(ipa_text))
        .child(div().text_sm().text_color(body_color).child(body_text))
}
