use super::{CrosswordView, MINT, bare};
use gpui::{Context, MouseButton, Window, div, prelude::*, px, rgb};

const ROW: f32 = 39.;
const GAP: f32 = 5.;
const MARGIN: f32 = 24.;

// Each horizontal band reserves only its occupied span. A neighbouring
// sentence can fit alongside a vertical stem without a rectangular card.
struct Tile<'a> {
    x: f32,
    row: i32,
    width: f32,
    vertical: bool,
    text: Option<&'a str>,
}

impl CrosswordView {
    pub(super) fn overview(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let g = &self.game;
        let style = window.text_style();
        let measure = |text: &str| {
            let run = style.to_run(text.len());
            f32::from(
                window
                    .text_system()
                    .shape_line(text.to_owned().into(), px(16.), &[run], None)
                    .width,
            )
            .ceil()
                + 20.
        };
        // Reserve room for any selection so choosing a word never shifts the board.
        let slot = g.bank.iter().map(|w| measure(w) + 25.).fold(96., f32::max);
        let limit = (f32::from(window.viewport_size().width) - 2. * MARGIN).max(1100.);
        let mut occupied: Vec<(i32, f32, f32)> = Vec::new();
        let mut width = limit;
        let mut bottom = 0;
        let mut elements = Vec::new();
        for (i, pair) in g.crosses.iter().enumerate() {
            let mut tiles = vec![Tile {
                x: 0.,
                row: 0,
                width: slot,
                vertical: false,
                text: None,
            }];
            for (vertical, line) in [(false, &pair.across), (true, &pair.down)] {
                let (prefix, suffix) = line.tokens[line.blank].split_once(line.answer()).unwrap();
                for before in [true, false] {
                    let mark = if before { prefix } else { suffix };
                    let mut edge = if before { 0. } else { slot };
                    let sign = if before { -1 } else { 1 };
                    for step in 0..=line.tokens.len() {
                        let text = if step == 0 {
                            if mark.is_empty() {
                                continue;
                            }
                            mark
                        } else {
                            let index = line.blank as i32 + sign * step as i32;
                            let Some(t) = line.tokens.get(index as usize) else {
                                break;
                            };
                            t.as_str()
                        };
                        let w = measure(text);
                        let (x, row) = if vertical {
                            (
                                (slot - w) * 0.5,
                                sign * (step as i32 + i32::from(!mark.is_empty())),
                            )
                        } else if before {
                            edge -= w + GAP;
                            (edge, 0)
                        } else {
                            edge += w + GAP;
                            (edge - w, 0)
                        };
                        tiles.push(Tile {
                            x,
                            row,
                            width: w,
                            vertical,
                            text: Some(text),
                        });
                    }
                }
            }
            let left = tiles.iter().map(|t| t.x).fold(0., f32::min);
            let right = tiles.iter().map(|t| t.x + t.width).fold(slot, f32::max);
            let top = tiles.iter().map(|t| t.row).min().unwrap();
            let mut y = -top;
            let mut x;
            // Jump past collisions, then move down one row if there is no room.
            'place: loop {
                x = -left;
                while x + right <= limit.max(right - left) + 0.1 {
                    let mut next = x;
                    for t in &tiles {
                        for &(r, a, b) in &occupied {
                            if (r - y - t.row).abs() <= 1
                                && x + t.x + t.width + MARGIN > a
                                && x + t.x < b + MARGIN
                            {
                                next = next.max(b + MARGIN - t.x);
                            }
                        }
                    }
                    if next <= x {
                        break 'place;
                    }
                    x = next;
                }
                y += 1;
            }
            let active = i == g.selected;
            for (j, t) in tiles.into_iter().enumerate() {
                let start = x + t.x;
                let row = y + t.row;
                occupied.push((row, start, start + t.width));
                width = width.max(start + t.width);
                bottom = bottom.max(row + 1);
                let tile = div()
                    .id(gpui::SharedString::from(format!(
                        "board-{}-{i}-{j}",
                        self.generation
                    )))
                    .absolute()
                    .left(px(start + MARGIN))
                    .top(px(row as f32 * ROW + MARGIN))
                    .w(px(t.width))
                    .h(px(ROW - GAP))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(16.))
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(0x11151c));
                if let Some(text) = t.text {
                    let token = bare(text).to_owned();
                    let inspect = self.inspect.clone();
                    let key = token.to_ascii_lowercase();
                    let bg = match (t.vertical, active) {
                        (true, true) => 0x205745,
                        (true, false) => 0x18332f,
                        (false, true) => 0x304e73,
                        (false, false) => 0x212e42,
                    };
                    elements.push(
                        tile.bg(rgb(bg))
                            .text_color(rgb(if t.vertical { 0xb1f3de } else { 0xd2e6ff }))
                            .when(!token.is_empty(), |d| {
                                d.cursor_pointer()
                                    .hover(|d| d.border_color(rgb(MINT)))
                                    .hoverable_tooltip(self.hints.tooltip(token))
                                    .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                                        inspect(key.clone(), w, cx)
                                    })
                            })
                            .child(text.to_owned()),
                    );
                } else {
                    let pick = g.picks[i].map(|j| g.bank[j].clone());
                    let bg = if g.checked && pick.is_some() {
                        if g.correct(i) { 0x165e4c } else { 0x763441 }
                    } else if active {
                        0x275bb0
                    } else {
                        0x21416a
                    };
                    elements.push(
                        tile.bg(rgb(bg))
                            .cursor_pointer()
                            .border_color(rgb(if active { MINT } else { 0x658bb4 }))
                            .hover(|s| s.border_color(rgb(MINT)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |v, _, _, cx| {
                                    v.game.selected = i;
                                    cx.notify();
                                }),
                            )
                            .when_some(pick.clone(), |d, w| {
                                d.hoverable_tooltip(self.hints.tooltip(w))
                            })
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0xbddaff))
                                    .child(format!("{}", i + 1)),
                            )
                            .child(pick.unwrap_or_else(|| "_____".into())),
                    );
                }
            }
        }
        div()
            .id(("sentence-canvas", self.generation as usize))
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_scroll()
            .child(
                div()
                    .relative()
                    .w(px(width + 2. * MARGIN))
                    .h(px(bottom as f32 * ROW + 2. * MARGIN))
                    .children(elements),
            )
    }
}
