mod board;
mod hint;
use crate::api;
use std::rc::Rc;
type Inspect = Rc<dyn Fn(String, &mut Window, &mut App)>;
use dict_learning::crossword::{Game, Line, bare};
use gpui::{App, Context, MouseButton, SharedString, Window, div, prelude::*, px, rgb};

const GRID: u32 = 0x202630;
const MINT: u32 = 0x82e6c5;

// Sample common headwords, then let the dictionary supply both crossing sentences.
const POOL:&str="apple table book room teacher happy read school student work food water mother beautiful play train
time day night week month year hour morning afternoon evening summer winter spring autumn weather rain snow wind sun moon light air
walk run ride drive watch listen talk write make take give find look see hear feel keep remember forget help learn speak live sleep
friend family father child children people man woman girl boy name dog cat bird fish horse garden tree flower street road city town
house home kitchen door window office hospital store shop restaurant hotel bank beach mountain river sea park island world country
car boat plane bus bike station airport ticket trip travel phone computer letter picture paper newspaper music film game story
coffee tea bread milk lunch dinner breakfast chicken salt sugar rice cake fruit glass wine money price job problem question answer
good bad young old new long short high small large hard easy early late open free right wrong different important real strong cold hot";

pub(super) struct CrosswordView {
    inspect: Inspect,
    hints: hint::Hints,
    game: Game,
    generation: u64,
    message: String,
}
fn shuffle<T>(items: &mut [T]) {
    for i in (1..items.len()).rev() {
        let j = (js_sys::Math::random() * (i + 1) as f64) as usize;
        items.swap(i, j);
    }
}
impl CrosswordView {
    pub(super) fn new(inspect: Inspect) -> Self {
        Self {
            hints: hint::Hints::new(inspect.clone()),
            inspect,
            game: Game::default(),
            generation: 0,
            message: String::new(),
        }
    }
    pub(super) fn start(&mut self, cx: &mut Context<Self>) {
        if self.generation == 0 {
            self.deal(cx);
        }
    }
    fn deal(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        let mut related: Vec<_> = self
            .game
            .crosses
            .iter()
            .flat_map(|pair| [&pair.across, &pair.down])
            .flat_map(|line| &line.tokens)
            .map(|t| bare(t).to_ascii_lowercase())
            .filter(|w| (5..=12).contains(&w.len()) && !self.game.bank.contains(w))
            .collect();
        related.sort();
        related.dedup();
        shuffle(&mut related);
        related.truncate(8);
        self.game = Game::default();
        self.hints = hint::Hints::new(self.inspect.clone());
        self.message = "正在配對字典例句…".into();
        cx.notify();
        let mut words: Vec<_> = POOL.split_whitespace().map(str::to_owned).collect();
        shuffle(&mut words);
        words.retain(|w| !related.contains(w));
        related.extend(words.into_iter().take(24));
        let words = related;
        cx.spawn(async move |this, cx| {
            let result = api::fetch_contexts(words).await;
            let _ = this.update(cx, |view, cx| {
                if generation != view.generation {
                    return;
                }
                match result {
                    Ok(mut rows) => {
                        shuffle(&mut rows);
                        let mut game = Game::new(rows);
                        shuffle(&mut game.crosses);
                        game.prepare();
                        // The side arms have less horizontal room than the vertical stack.
                        let longest = |line: &Line| {
                            line.tokens
                                .iter()
                                .enumerate()
                                .filter(|(idx, _)| *idx != line.blank)
                                .map(|(_, t)| t.chars().count())
                                .max()
                                .unwrap_or(0)
                        };
                        for pair in &mut game.crosses {
                            if longest(&pair.across) > longest(&pair.down) {
                                std::mem::swap(&mut pair.across, &mut pair.down);
                            }
                        }
                        view.game = game;
                        view.message = "找不到足夠的交叉例句，請換一局。".into();
                    }
                    Err(e) => view.message = format!("無法載入例句，請確認伺服器已更新。{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn button(
        label: impl Into<String>,
        color: u32,
        cb: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        div()
            .px_2p5()
            .py_1p5()
            .rounded_md()
            .text_base()
            .line_height(px(22.))
            .cursor_pointer()
            .bg(rgb(color))
            .hover(|s| s.bg(rgb(0x365478)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cb(this, cx);
                    cx.notify()
                }),
            )
            .child(label.into())
    }

    fn arm(&self, i: usize, line: &Line, before: bool, vertical: bool) -> impl IntoElement {
        let tokens = if before {
            &line.tokens[..line.blank]
        } else {
            &line.tokens[line.blank + 1..]
        };
        let original = &line.tokens[line.blank];
        let (prefix, suffix) = original.split_once(line.answer()).unwrap();
        let mark = if before { prefix } else { suffix };
        let punctuation = || {
            div()
                .text_lg()
                .text_color(rgb(0xffd59a))
                .child(mark.to_string())
        };
        div()
            .flex()
            .items_center()
            .gap_1()
            .flex_shrink_0()
            .when(vertical, |d| d.flex_col())
            .when(!vertical, |d| {
                d.flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .when(before, |d| d.justify_end())
            })
            .when(!before && !mark.is_empty(), |d| d.child(punctuation()))
            .children(tokens.iter().enumerate().map(|(j, t)| {
                let inspect = self.inspect.clone();
                let key = bare(t).to_ascii_lowercase();
                div()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                        inspect(key.clone(), w, cx)
                    })
                    .id(SharedString::from(format!(
                        "arm-{}-{}-{vertical}-{before}-{j}",
                        self.generation, i
                    )))
                    .when(vertical, |d| d.min_w(px(84.)).justify_center())
                    .max_w_full()
                    .flex()
                    .items_center()
                    .px_2()
                    .py_1()
                    .text_base()
                    .rounded_md()
                    .bg(rgb(if vertical { 0x1a393a } else { 0x243750 }))
                    .text_color(rgb(if vertical { 0xb1f3de } else { 0xd2e6ff }))
                    .hover(|d| d.bg(rgb(0x365478)))
                    .hoverable_tooltip(self.hints.tooltip(bare(t).to_owned()))
                    .child(div().min_w_0().truncate().child(t.clone()))
            }))
            .when(before && !mark.is_empty(), |d| d.child(punctuation()))
    }
    fn grid(&self, i: usize, cx: &mut Context<Self>) -> gpui::Div {
        let g = &self.game;
        let cross = &g.crosses[i];
        let picked = g.picks[i].map(|j| g.bank[j].clone());
        let color = if !g.checked || picked.is_none() {
            0x275bb0
        } else if g.correct(i) {
            0x165e4c
        } else {
            0x763441
        };
        let center = div()
            .id(("intersection", i))
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .min_w(px(92.))
            .px_1()
            .h(px(40.))
            .text_lg()
            .rounded_md()
            .border_1()
            .border_color(rgb(0x9ecaff))
            .bg(rgb(color))
            .cursor_pointer()
            .when_some(picked.clone(), |d, w| {
                d.hoverable_tooltip(self.hints.tooltip(w)).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|v, _, _, cx| {
                        v.game.clear();
                        cx.notify();
                    }),
                )
            })
            .child(picked.unwrap_or_else(|| "_____".into()));
        div()
            .flex_shrink_0()
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .items_center()
            .child(self.arm(i, &cross.down, true, true))
            .child(
                div()
                    .w_full()
                    .max_w(px(960.))
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(self.arm(i, &cross.across, true, false))
                    .child(center)
                    .child(self.arm(i, &cross.across, false, false)),
            )
            .child(self.arm(i, &cross.down, false, true))
    }
}
impl Render for CrosswordView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let g = &self.game;
        let n = g.crosses.len();
        let i = g.selected;
        let width = window.viewport_size().width;
        let desktop = width >= px(900.);
        let root = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x11151c))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .py_2()
                    .bg(rgb(0x1b2029))
                    .child(div().text_base().text_color(rgb(MINT)).child(if desktop {
                        "點交接格選題 · 捲動探索盤面 · 點單字查詞"
                    } else {
                        "兩句填同一字 · 點例句查詞"
                    }))
                    .child(Self::button("換一局", GRID, |v, cx| v.deal(cx), cx)),
            );
        if n == 0 {
            return root.child(div().p_5().text_lg().child(self.message.clone()));
        }
        let root = if desktop {
            root.child(self.overview(window, cx))
        } else {
            root.child(
                div()
                    .id("cross-board")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .p_2()
                    .child(div().flex_1())
                    .child(self.grid(i, cx))
                    .child(div().flex_1()),
            )
        };
        let cross = &g.crosses[i];
        let fill = g.picks[i].map(|j| g.bank[j].as_str()).unwrap_or("_____");
        let clue = div()
            .flex()
            .flex_col()
            .gap_1()
            .text_size(px(17.))
            .line_height(px(23.))
            .child(
                div()
                    .text_color(rgb(0xbad9ff))
                    .child(format!("→  {}", cross.across.clue(fill))),
            )
            .child(
                div()
                    .text_color(rgb(MINT))
                    .child(format!("↓  {}", cross.down.clue(fill))),
            );
        let count = g.picks.iter().flatten().count();
        let status = if !g.checked {
            format!("已填 {count}/{n}")
        } else if g.score() == n {
            "全部答對！".into()
        } else {
            format!("答對 {}/{n}", g.score())
        };
        let bank = g
            .bank
            .iter()
            .enumerate()
            .map(|(j, w)| {
                let used = g.picks.iter().position(|p| *p == Some(j));
                let color = match used {
                    Some(k) if g.checked => {
                        if g.correct(k) {
                            0x165e4c
                        } else {
                            0x763441
                        }
                    }
                    Some(k) if k == i => 0x245991,
                    Some(_) => 0x353c49,
                    None => 0x1c5349,
                };
                let label = used
                    .map(|k| format!("{} · {w}", k + 1))
                    .unwrap_or_else(|| w.clone());
                Self::button(
                    label,
                    color,
                    move |v, _| {
                        v.game.choose(j);
                    },
                    cx,
                )
                .id(gpui::SharedString::from(format!(
                    "answer-{}-{j}",
                    self.generation
                )))
                .hoverable_tooltip(self.hints.tooltip(w.clone()))
                .into_any_element()
            })
            .collect::<Vec<_>>();
        let actions = div()
            .flex()
            .items_center()
            .justify_between()
            .when(desktop, |d| d.gap_3().flex_shrink_0())
            .child(div().text_color(rgb(MINT)).text_base().child(status))
            .child(Self::button(
                "清除此格",
                GRID,
                |v, _| {
                    v.game.clear();
                },
                cx,
            ))
            .child(Self::button(
                "檢查答案",
                0x255baf,
                |v, _| v.game.checked = true,
                cx,
            ));
        let answers = div().flex().flex_wrap().gap_1p5().children(bank);
        if desktop {
            return root.child(
                div()
                    .flex_shrink_0()
                    .px_3()
                    .py_2()
                    .bg(rgb(0x1b2029))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(
                                div()
                                    .text_base()
                                    .text_color(rgb(MINT))
                                    .child(format!("第 {} 題", i + 1)),
                            )
                            .child(div().flex_1().min_w_0().child(clue))
                            .child(actions),
                    )
                    .child(answers),
            );
        }
        root.child(
            div()
                .id("sentence-controls")
                .flex_shrink_0()
                .max_h(gpui::relative(0.62))
                .overflow_y_scroll()
                .p_3()
                .bg(rgb(0x1b2029))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(Self::button(
                            "←",
                            GRID,
                            move |v, _| v.game.selected = (i + n - 1) % n,
                            cx,
                        ))
                        .child(
                            div()
                                .text_base()
                                .text_color(rgb(MINT))
                                .child(format!("第 {} / {n} 題", i + 1)),
                        )
                        .child(Self::button(
                            "→",
                            GRID,
                            move |v, _| v.game.selected = (i + 1) % n,
                            cx,
                        )),
                )
                .child(clue)
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0xadc2da))
                        .child("答案清單   懸停看翻譯與發音，點選填入"),
                )
                .child(answers)
                .child(actions),
        )
    }
}
