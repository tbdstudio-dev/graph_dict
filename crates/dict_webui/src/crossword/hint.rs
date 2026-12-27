use crate::{api, tts::Accent, ui::speak_btn};
use dict_protocol::WordCard;
use gpui::{AnyView, App, Context, Window, div, prelude::*, px, rgb};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(Clone)]
pub(super) struct Hints(Rc<RefCell<HashMap<String, Rc<Summary>>>>, super::Inspect);

struct Summary {
    us: String,
    uk: String,
    gloss: String,
}

impl From<WordCard> for Summary {
    fn from(card: WordCard) -> Self {
        let mut seen = std::collections::HashSet::new();
        let zh = card
            .senses
            .iter()
            .filter(|s| s.lang_code.starts_with("zh") && !s.gloss.is_empty())
            .flat_map(|s| s.gloss.split(['、', '；']))
            .map(str::trim)
            .filter(|part| part.chars().any(|ch| ('一'..='鿿').contains(&ch)) && seen.insert(*part))
            .take(5)
            .collect::<Vec<_>>()
            .join("、");
        let gloss = if zh.is_empty() {
            card.senses
                .iter()
                .find(|s| s.lang_code == "en")
                .map(|s| format!("暫無中文 · {}", s.gloss))
                .unwrap_or_else(|| "暫無釋義".into())
        } else {
            zh
        };
        Self {
            us: card.ipa_us.unwrap_or_else(|| "—".into()),
            uk: card.ipa_uk.unwrap_or_else(|| "—".into()),
            gloss,
        }
    }
}

struct Hint {
    word: String,
    inspect: super::Inspect,
    result: Option<Result<Rc<Summary>, String>>,
}

impl Hints {
    pub(super) fn new(inspect: super::Inspect) -> Self {
        Self(Default::default(), inspect)
    }
    pub(super) fn tooltip(
        &self,
        word: String,
    ) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
        let self_inspect = self.1.clone();
        let cache = self.clone();
        let word = word.to_ascii_lowercase();
        move |_, cx| {
            cx.new(|cx: &mut Context<Hint>| {
                let cached = cache.0.borrow().get(&word).cloned();
                if cached.is_none() {
                    let key = word.clone();
                    let cache = cache.clone();
                    cx.spawn(async move |this, cx| {
                        let result = api::fetch_word(&key).await.map(|card| {
                            let hint = Rc::new(Summary::from(card));
                            cache.0.borrow_mut().insert(key, hint.clone());
                            hint
                        });
                        let _ = this.update(cx, |hint, cx| {
                            hint.result = Some(result);
                            cx.notify();
                        });
                    })
                    .detach();
                }
                Hint {
                    word: word.clone(),
                    inspect: self_inspect.clone(),
                    result: cached.map(Ok),
                }
            })
            .into()
        }
    }
}

impl Render for Hint {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let inspect = self.inspect.clone();
        let word = self.word.clone();
        let (us, uk, gloss) = match &self.result {
            None => ("…", "…", "正在查詢…"),
            Some(Err(e)) => ("—", "—", e.as_str()),
            Some(Ok(s)) => (s.us.as_str(), s.uk.as_str(), s.gloss.as_str()),
        };
        let mut text: String = gloss.chars().take(72).collect();
        if text.len() < gloss.len() {
            text.push('…');
        }
        div()
            .occlude()
            .w(px(312.).min(window.viewport_size().width - px(20.)))
            .rounded_lg()
            .border_1()
            .border_color(rgb(0x487493))
            .shadow_lg()
            .bg(rgb(0x192433))
            .p_3()
            .flex()
            .flex_col()
            .gap_1p5()
            .text_base()
            .text_color(rgb(0xc4d8ee))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_xl()
                    .text_color(rgb(super::MINT))
                    .child(self.word.clone())
                    .child(
                        div()
                            .cursor_pointer()
                            .text_base()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x254469))
                            .text_color(rgb(0xc4d8ee))
                            .child("查詞典 →")
                            .on_mouse_down(gpui::MouseButton::Left, move |_, win, cx| {
                                inspect(word.clone(), win, cx)
                            }),
                    ),
            )
            .child(
                div()
                    .text_color(rgb(0xffdf96))
                    .line_height(px(24.))
                    .child(text),
            )
            .children(
                [("🔊 美", Accent::Us, us), ("🔊 英", Accent::Uk, uk)]
                    .into_iter()
                    .map(|(label, accent, ipa)| {
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(speak_btn(label, self.word.clone(), accent).text_sm())
                            .child(div().flex_1().min_w_0().child(ipa.to_owned()))
                    }),
            )
    }
}
