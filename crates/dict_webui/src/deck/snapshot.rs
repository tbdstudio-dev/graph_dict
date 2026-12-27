use super::DeckView;
use crate::models::{SavedSense, VocabItem};
use dict_protocol::WordCard;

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
