//! Two examples share a single missing word, including at sentence boundaries.
use dict_protocol::SentenceContext;
use std::collections::{BTreeMap, HashSet};

pub struct Line {
    pub tokens: Vec<String>,
    pub blank: usize,
}
pub fn bare(token: &str) -> &str {
    token.trim_matches(|c: char| !c.is_alphanumeric())
}
impl Line {
    fn parse(c: SentenceContext) -> Option<Self> {
        let text = c.text.trim();
        let body = text.trim_matches(['"', '“', '”', '‘', '’', '\'']);
        if c.is_sense
            || !body.starts_with(|ch: char| ch.is_ascii_uppercase())
            || !body.ends_with(['.', '?', '!'])
            || body.ends_with("...")
            || body.contains('…')
            || [". ", "? ", "! "].iter().any(|sep| body.contains(sep))
        {
            return None;
        }
        let tokens: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        if !(4..=10).contains(&tokens.len())
            || tokens.iter().any(|s| {
                bare(s).is_empty()
                    || bare(s).len() > 16
                    || !bare(s)
                        .chars()
                        .all(|c| c.is_ascii_alphabetic() || matches!(c, '-' | '’' | '\''))
            })
        {
            return None;
        }
        let mut hits = tokens
            .iter()
            .enumerate()
            .filter(|(_, w)| bare(w).eq_ignore_ascii_case(&c.word));
        let blank = hits.next()?.0;
        if hits.next().is_some() {
            return None;
        }
        Some(Self { tokens, blank })
    }
    pub fn answer(&self) -> &str {
        bare(&self.tokens[self.blank])
    }
    pub fn clue(&self, fill: &str) -> String {
        let mut words = self.tokens.clone();
        let fill = if fill.eq_ignore_ascii_case(self.answer()) {
            self.answer()
        } else {
            fill
        };
        words[self.blank] = words[self.blank].replacen(self.answer(), fill, 1);
        words.join(" ")
    }
    fn key(&self) -> String {
        self.tokens
            .iter()
            .map(|t| bare(t).to_ascii_lowercase())
            .collect::<Vec<_>>()
            .join(" ")
    }
    fn cost(&self) -> usize {
        let left = self.blank;
        let right = self.tokens.len() - left - 1;
        left.max(right).saturating_sub(4) + self.tokens.len().abs_diff(6)
    }
}
pub struct Cross {
    pub across: Line,
    pub down: Line,
}

#[derive(Default)]
pub struct Game {
    pub crosses: Vec<Cross>,
    pub bank: Vec<String>,
    pub picks: Vec<Option<usize>>,
    pub selected: usize,
    pub checked: bool,
}

impl Game {
    pub fn new(rows: Vec<SentenceContext>) -> Self {
        let mut groups: BTreeMap<String, Vec<Line>> = BTreeMap::new();
        for line in rows.into_iter().filter_map(Line::parse) {
            groups
                .entry(line.answer().to_ascii_lowercase())
                .or_default()
                .push(line);
        }
        let mut seen = HashSet::new();
        let mut crosses = Vec::new();
        for (_, mut lines) in groups {
            lines.sort_by_key(Line::cost);
            let mut choices = lines.into_iter().filter(|l| !seen.contains(&l.key()));
            let Some(across) = choices.next() else {
                continue;
            };
            let key = across.key();
            let Some(down) = choices.find(|l| l.key() != key) else {
                continue;
            };
            seen.insert(key);
            seen.insert(down.key());
            crosses.push(Cross { across, down });
        }
        Self {
            crosses,
            ..Self::default()
        }
    }
    pub fn prepare(&mut self) {
        self.crosses.truncate(10);
        self.bank = self
            .crosses
            .iter()
            .map(|c| c.across.answer().to_ascii_lowercase())
            .collect();
        self.bank.sort();
        self.picks = vec![None; self.bank.len()];
        self.selected = 0;
        self.checked = false;
    }
    pub fn clear(&mut self) {
        self.picks[self.selected] = None;
        self.checked = false;
    }
    pub fn correct(&self, i: usize) -> bool {
        self.picks[i].is_some_and(|j| {
            self.crosses[i]
                .across
                .answer()
                .eq_ignore_ascii_case(&self.bank[j])
        })
    }
    pub fn score(&self) -> usize {
        (0..self.crosses.len()).filter(|&i| self.correct(i)).count()
    }
    pub fn choose(&mut self, j: usize) {
        let i = self.selected;
        if let Some(k) = self.picks.iter().position(|p| *p == Some(j)) {
            if i == k {
                self.picks[i] = None
            } else {
                self.picks.swap(i, k)
            }
        } else {
            self.picks[i] = Some(j)
        }
        self.checked = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(text: &str) -> SentenceContext {
        SentenceContext {
            word: "book".into(),
            text: text.into(),
            is_sense: false,
        }
    }
    #[test]
    fn intersection_preserves_punctuation() {
        let mut g = Game::new(vec![
            row("While reading a book, I fell asleep."),
            row("Did you say “book”? No."),
            row("Is this “book” yours?"),
        ]);
        g.prepare();
        assert_eq!(g.bank, ["book"]);
        let cross = &g.crosses[0];
        let clues = [cross.across.clue("___"), cross.down.clue("___")];
        assert!(clues.contains(&"While reading a ___, I fell asleep.".into()));
        assert!(clues.contains(&"Is this “___” yours?".into()));
        g.choose(0);
        assert_eq!(g.score(), 1);
    }
    #[test]
    fn accepts_corners_and_t_junctions() {
        for text in ["Book a room for two.", "Can you book a room?"] {
            let mut g = Game::new(vec![row("This is a book."), row(text)]);
            g.prepare();
            assert_eq!(g.bank, ["book"]);
            let pair = &g.crosses[0];
            assert!(
                [pair.across.clue("___"), pair.down.clue("___")]
                    .contains(&"This is a ___.".to_string())
            );
        }
    }
    #[test]
    fn requires_two_different_examples() {
        let mut definition = row("A book contains pages.");
        definition.is_sense = true;
        let g = Game::new(vec![
            definition,
            row("A book is missing."),
            row("A book is missing!"),
            row("This book and that book."),
            row("A book of poems"),
        ]);
        assert!(g.crosses.is_empty());
    }
}
