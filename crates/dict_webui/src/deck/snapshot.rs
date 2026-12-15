use super::DeckView;
use crate::models::{SavedSense, VocabItem};
use dict_server::WordCard;

/// 收集字典卡片內所有出現過的詞性（去重、轉小寫，供 [:word/<id> :word/pos :pos/<slug>] 使用）
pub(super) fn extract_dict_pos(card: &WordCard) -> Vec<String> {
    let mut pos_list: Vec<String> = Vec::new();
    for s in &card.senses {
        let p = s.pos.trim().to_lowercase();
        if !p.is_empty() && p != "-" && !pos_list.contains(&p) {
            pos_list.push(p);
        }
    }
    pos_list
}

/// 加入單字本時，從字典抓取預設第一筆核心解釋（中文優先，無中文取英文第一筆）
pub(super) fn extract_default_snapshot(card: &WordCard, now_ms: u64) -> (String, Vec<SavedSense>) {
    let phonetic = card
        .ipa_us
        .clone()
        .or_else(|| card.kk_us.clone())
        .or_else(|| card.ipa_uk.clone())
        .unwrap_or_default();

    let best = card
        .senses
        .iter()
        .find(|s| !s.gloss.trim().is_empty() && s.lang_code.to_lowercase().starts_with("zh"))
        .or_else(|| card.senses.iter().find(|s| !s.gloss.trim().is_empty()));

    let senses = if let Some(s) = best {
        let pos = if s.pos.trim().is_empty() {
            "-".to_string()
        } else {
            s.pos.trim().to_string()
        };
        let clean_word = card.word.trim();
        vec![SavedSense {
            id: format!("{clean_word}-{now_ms}"),
            pos,
            gloss: s.gloss.trim().to_string(),
            added_at: now_ms,
        }]
    } else {
        Vec::new()
    };

    (phonetic, senses)
}

/// 收集該單字「所有詞性」的候選釋義供「+ 新增核心解釋」挑選（中文優先）
pub(super) fn collect_all_sense_candidates(card: &WordCard) -> Vec<(String, String, String)> {
    let mut list: Vec<(String, String, String)> = card
        .senses
        .iter()
        .filter(|s| !s.gloss.trim().is_empty())
        .map(|s| {
            let pos = if s.pos.trim().is_empty() {
                "-".to_string()
            } else {
                s.pos.trim().to_string()
            };
            (pos, s.lang_code.clone(), s.gloss.trim().to_string())
        })
        .collect();
    list.sort_by_key(|(_, lang, _)| !lang.to_lowercase().starts_with("zh"));
    list
}

impl DeckView {
    pub(super) fn load_mock_demo_items(&mut self, today: u32) {
        let base = js_sys::Date::now() as u64;
        let demos = [
            VocabItem {
                word: "abandon".into(),
                phonetic: "/əˈbændən/".into(),
                dict_pos: vec!["v.".into(), "n.".into()],
                senses: vec![
                    SavedSense {
                        id: format!("abandon-{}", base),
                        pos: "v.".into(),
                        gloss: "放棄；遺棄；中止".into(),
                        added_at: base,
                    },
                    SavedSense {
                        id: format!("abandon-{}", base + 1),
                        pos: "n.".into(),
                        gloss: "放任；無拘無束；狂熱".into(),
                        added_at: base + 1,
                    },
                ],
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
                dict_pos: vec!["adj.".into()],
                senses: vec![SavedSense {
                    id: format!("ephemeral-{}", base + 2),
                    pos: "adj.".into(),
                    gloss: "lasting for a very short time; transitory".into(),
                    added_at: base + 2,
                }],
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
                dict_pos: vec!["v.".into(), "n.".into()],
                senses: vec![
                    SavedSense {
                        id: format!("set-{}", base + 3),
                        pos: "v.".into(),
                        gloss: "設定；放置；樹立".into(),
                        added_at: base + 3,
                    },
                    SavedSense {
                        id: format!("set-{}", base + 4),
                        pos: "n.".into(),
                        gloss: "一套；集合；佈景".into(),
                        added_at: base + 4,
                    },
                ],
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
