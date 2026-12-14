use super::{LocalDbClient, LocalGraphDb, client::QueryFuture};
use crate::models::VocabItem;
use serde_json::Value;
use std::collections::HashMap;

const QUERY_DECK_REL: &str = r#"(query [:find ?word ?a ?v
    :where [?rel :in :deck] [?rel :rel/text ?word] [?rel ?a ?v]])"#;

const QUERY_DECK_WORD: &str = r#"(query [:find ?word ?a ?v
    :where [?rel :in :deck] [?rel :rel/text ?word] [?rel :rel/word ?w] [?w ?a ?v]])"#;

const QUERY_DECK_SM2: &str = r#"(query [:find ?word ?a ?v
    :where [?rel :in :deck] [?rel :rel/text ?word] [?rel :rel/word ?w] [?w :remember ?sm2] [?sm2 ?a ?v]])"#;

const QUERY_ALL_TAGS: &str = r#"(query [:find ?tag ?text
    :where [_ :tagged ?tag] [?tag :tag/text ?text]])"#;

pub struct DeckQueryBatch {
    f_rel: QueryFuture,
    f_word: QueryFuture,
    f_sm2: QueryFuture,
    f_tags: QueryFuture,
}

/// 同步發起 4 筆單字本相關查詢（回傳不帶任何生命週期的 Future 批次）
pub fn start_deck_queries(client: &LocalDbClient) -> DeckQueryBatch {
    DeckQueryBatch {
        f_rel: client.query(QUERY_DECK_REL),
        f_word: client.query(QUERY_DECK_WORD),
        f_sm2: client.query(QUERY_DECK_SM2),
        f_tags: client.query(QUERY_ALL_TAGS),
    }
}

/// 非同步等待並組裝單字本 HashMap（完全不持有 &App）
pub async fn await_deck_vocab_book(batch: DeckQueryBatch) -> HashMap<String, VocabItem> {
    let (res_rel, res_word, res_sm2, res_tags) = (
        batch.f_rel.await,
        batch.f_word.await,
        batch.f_sm2.await,
        batch.f_tags.await,
    );

    let mut tag_eid_to_name: HashMap<String, String> = HashMap::new();
    if let Ok(json) = res_tags
        && let Some(rows) = extract_rows(&json)
    {
        for row in rows {
            if let (Some(eid), Some(name)) = (
                row.first().and_then(|v| v.as_str()),
                row.get(1).and_then(|v| v.as_str()),
            ) {
                tag_eid_to_name.insert(eid.to_string(), name.to_string());
            }
        }
    }

    let mut vocab_book: HashMap<String, VocabItem> = HashMap::new();

    for json in [res_rel, res_word, res_sm2].into_iter().flatten() {
        let Some(rows) = extract_rows(&json) else {
            continue;
        };
        for row in rows {
            let Some(word) = row.first().and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(attr_raw) = row.get(1).and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(val) = row.get(2) else { continue };
            let attr = attr_raw.trim_start_matches(':');

            let entry = vocab_book
                .entry(word.to_string())
                .or_insert_with(|| VocabItem {
                    word: word.to_string(),
                    phonetic: String::new(),
                    pos_senses: Vec::new(),
                    custom_meaning: None,
                    note: None,
                    tags: Vec::new(),
                    added_day: 0,
                    next_review_day: 0,
                    interval_days: 0,
                    ease_percent: 250,
                    review_count: 0,
                    lapse_count: 0,
                });

            match attr {
                "tagged" => {
                    if let Some(tag_eid) = val.as_str()
                        && let Some(tag_name) = tag_eid_to_name.get(tag_eid)
                        && !entry.tags.contains(tag_name)
                    {
                        entry.tags.push(tag_name.clone());
                    }
                }
                "word/phonetic" => entry.phonetic = val.as_str().unwrap_or_default().to_string(),
                "word/pos-sense" => {
                    if let Some(s) = val.as_str()
                        && let Some((pos, gloss)) = s.split_once(' ')
                    {
                        let pair = (pos.to_string(), gloss.to_string());
                        if !entry.pos_senses.contains(&pair) {
                            entry.pos_senses.push(pair);
                        }
                    }
                }
                "rel/custom-meaning" => {
                    let s = val.as_str().unwrap_or_default();
                    entry.custom_meaning = (!s.is_empty()).then(|| s.to_string());
                }
                "rel/note" => {
                    let s = val.as_str().unwrap_or_default();
                    entry.note = (!s.is_empty()).then(|| s.to_string());
                }
                "sm2/added-day" => entry.added_day = val.as_u64().unwrap_or(0) as u32,
                "sm2/next-day" => entry.next_review_day = val.as_u64().unwrap_or(0) as u32,
                "sm2/interval" => entry.interval_days = val.as_u64().unwrap_or(0) as u32,
                "sm2/ease" => entry.ease_percent = val.as_u64().unwrap_or(250) as u16,
                "sm2/reviews" => entry.review_count = val.as_u64().unwrap_or(0) as u32,
                "sm2/lapses" => entry.lapse_count = val.as_u64().unwrap_or(0) as u32,
                _ => {}
            }
        }
    }

    vocab_book
}

pub(super) fn sync_snapshots(db: &mut LocalGraphDb, vocab_book: &HashMap<String, VocabItem>) {
    db.prev_vocab_snapshots = vocab_book.clone();
}

fn extract_rows(json_str: &str) -> Option<Vec<Vec<Value>>> {
    let parsed: Value = serde_json::from_str(json_str).ok()?;
    let arr = parsed.get("results")?.as_array()?;
    Some(arr.iter().filter_map(|r| r.as_array().cloned()).collect())
}
