use crate::app::LexicalSearchView;
use crate::models::VocabItem;
use dict_server::WordCard;
use std::collections::BTreeMap;

impl LexicalSearchView {
    /// 從已快取的 WordCard 擷取音標與「每個詞性一筆代表釋義（中文優先，無中文取英文）」
    pub(super) fn extract_card_snapshot(&self, word: &str) -> (String, Vec<(String, String)>) {
        let card = self
            .current_card
            .as_ref()
            .filter(|c| c.word.eq_ignore_ascii_case(word))
            .or_else(|| self.word_cache.get(word));

        let Some(card) = card else {
            return (String::new(), Vec::new());
        };

        let phonetic = card
            .ipa_us
            .clone()
            .or_else(|| card.kk_us.clone())
            .or_else(|| card.ipa_uk.clone())
            .unwrap_or_default();

        let mut pos_order: Vec<String> = Vec::new();
        let mut best_by_pos: BTreeMap<String, (bool, String)> = BTreeMap::new();

        for s in &card.senses {
            let pos = if s.pos.trim().is_empty() {
                "-".to_string()
            } else {
                s.pos.trim().to_string()
            };
            let is_zh = s.lang_code.to_lowercase().starts_with("zh");
            let gloss = s.gloss.trim().to_string();
            if gloss.is_empty() {
                continue;
            }

            if !pos_order.contains(&pos) {
                pos_order.push(pos.clone());
            }

            match best_by_pos.get(&pos) {
                None => {
                    best_by_pos.insert(pos, (is_zh, gloss));
                }
                Some((existing_is_zh, _)) if !existing_is_zh && is_zh => {
                    best_by_pos.insert(pos, (true, gloss));
                }
                _ => {}
            }
        }

        let pos_senses = pos_order
            .into_iter()
            .filter_map(|pos| best_by_pos.remove(&pos).map(|(_, g)| (pos, g)))
            .collect();

        (phonetic, pos_senses)
    }

    pub(super) fn load_mock_demo_items(&mut self, today: u32) {
        let demos = [
            VocabItem {
                word: "abandon".into(),
                phonetic: "/əˈbændən/".into(),
                pos_senses: vec![
                    ("v.".into(), "放棄；遺棄；中止".into()),
                    ("n.".into(), "放任；無拘無束；狂熱".into()),
                ],
                custom_meaning: Some("棄船而逃、徹底放飛自我".into()),
                note: Some("a- (不) + ban (禁止) -> 不再管束 -> 放任".into()),
                tags: vec!["核心詞彙".into(), "多益".into()],
                added_day: today.saturating_sub(5),
                next_review_day: today,
                interval_days: 3,
                ease_percent: 230,
                review_count: 2,
                lapse_count: 1,
            },
            VocabItem {
                word: "ephemeral".into(),
                phonetic: "/ɪˈfem.ər.əl/".into(),
                pos_senses: vec![(
                    "adj.".into(),
                    "lasting for a very short time; transitory".into(),
                )],
                custom_meaning: None,
                note: None,
                tags: vec!["GRE".into()],
                added_day: today.saturating_sub(2),
                next_review_day: today + 4,
                interval_days: 6,
                ease_percent: 250,
                review_count: 1,
                lapse_count: 0,
            },
            VocabItem {
                word: "set".into(),
                phonetic: "/set/".into(),
                pos_senses: vec![
                    ("v.".into(), "設定；放置；樹立".into()),
                    ("n.".into(), "一套；集合；佈景".into()),
                    ("adj.".into(), "固定的；決意的".into()),
                ],
                custom_meaning: None,
                note: Some("多義字之王，搭配介系詞變化極多".into()),
                tags: vec!["高頻".into()],
                added_day: today.saturating_sub(20),
                next_review_day: today + 21,
                interval_days: 21,
                ease_percent: 265,
                review_count: 5,
                lapse_count: 0,
            },
        ];

        for item in demos {
            self.vocab_book.insert(item.word.clone(), item);
        }
    }
}

pub(super) fn collect_pos_candidates(card: &WordCard, target_pos: &str) -> Vec<(String, String)> {
    let mut list: Vec<(String, String)> = card
        .senses
        .iter()
        .filter(|s| {
            let p = if s.pos.trim().is_empty() {
                "-"
            } else {
                s.pos.trim()
            };
            p.eq_ignore_ascii_case(target_pos)
        })
        .map(|s| (s.lang_code.clone(), s.gloss.clone()))
        .collect();
    list.sort_by_key(|(lang, _)| !lang.to_lowercase().starts_with("zh"));
    list
}
