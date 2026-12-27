use super::{LocalDbClient, LocalGraphDb, client::QueryFuture};
use crate::models::{SavedSense, VocabItem};
use serde_json::Value;
use std::collections::HashMap;

const QUERY_DECK_REL: &str = r#"(query [:find ?word ?a ?v
    :where [?rel :in :deck] [?rel :rel/text ?word] [?rel ?a ?v]])"#;

const QUERY_DECK_WORD: &str = r#"(query [:find ?word ?a ?v
    :where [?rel :in :deck] [?rel :rel/text ?word] [?rel :rel/word ?w] [?w ?a ?v]])"#;

const QUERY_DECK_SENSES: &str = r#"(query [:find ?word ?s ?a ?v
    :where [?rel :in :deck] [?rel :rel/text ?word] [?rel :rel/sense ?s] [?s ?a ?v]])"#;

const QUERY_DECK_SM2: &str = r#"(query [:find ?word ?a ?v
    :where [?rel :in :deck] [?rel :rel/text ?word] [?rel :rel/word ?w] [?w :remember ?sm2] [?sm2 ?a ?v]])"#;

const QUERY_ALL_TAGS: &str = r#"(query [:find ?tag ?text
    :where [_ :tagged ?tag] [?tag :tag/text ?text]])"#;

pub struct DeckQueryBatch {
    f_rel: QueryFuture,
    f_word: QueryFuture,
    f_senses: QueryFuture,
    f_sm2: QueryFuture,
    f_tags: QueryFuture,
}

pub fn start_deck_queries(client: &LocalDbClient) -> DeckQueryBatch {
    DeckQueryBatch {
        f_rel: client.query(QUERY_DECK_REL),
        f_word: client.query(QUERY_DECK_WORD),
        f_senses: client.query(QUERY_DECK_SENSES),
        f_sm2: client.query(QUERY_DECK_SM2),
        f_tags: client.query(QUERY_ALL_TAGS),
    }
}

pub async fn await_deck_vocab_book(batch: DeckQueryBatch) -> HashMap<String, VocabItem> {
    let (res_rel, res_word, res_senses, res_sm2, res_tags) = (
        batch.f_rel.await,
        batch.f_word.await,
        batch.f_senses.await,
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
                    dict_pos: Vec::new(),
                    senses: Vec::new(),
                    note: None,
                    tags: Vec::new(),
                    added_day: 0,
                    next_review_day: 0,
                    interval_days: 0,
                    fib_stage: None,
                    ease_percent: 250,
                    review_count: 0,
                    review_days: Default::default(),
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
                "has-pos" => {
                    if let Some(raw_pos) = val.as_str() {
                        let slug = strip_pos_prefix(raw_pos);
                        if !slug.is_empty() && !entry.dict_pos.contains(&slug) {
                            entry.dict_pos.push(slug);
                        }
                    }
                }
                "rel/note" => {
                    let s = val.as_str().unwrap_or_default();
                    entry.note = (!s.is_empty()).then(|| s.to_string());
                }
                "sm2/added-day" => entry.added_day = val.as_u64().unwrap_or(0) as u32,
                "sm2/next-day" => entry.next_review_day = val.as_u64().unwrap_or(0) as u32,
                "sm2/interval" => entry.interval_days = val.as_u64().unwrap_or(0) as u32,
                "sm2/fib-stage" => {
                    entry.fib_stage = val.as_u64().and_then(|n| u32::try_from(n).ok())
                }
                "sm2/ease" => entry.ease_percent = val.as_u64().unwrap_or(250) as u16,
                "sm2/review-day" => {
                    if let Some(day) = val.as_u64().and_then(|n| u32::try_from(n).ok()) {
                        entry.review_days.insert(day);
                    }
                }
                "sm2/reviews" => entry.review_count = val.as_u64().unwrap_or(0) as u32,
                "sm2/lapses" => entry.lapse_count = val.as_u64().unwrap_or(0) as u32,
                _ => {}
            }
        }
    }

    if let Ok(json) = res_senses
        && let Some(rows) = extract_rows(&json)
    {
        let mut sense_map: HashMap<(String, String), SavedSense> = HashMap::new();
        for row in rows {
            let Some(word) = row.first().and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(s_eid) = row.get(1).and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(attr_raw) = row.get(2).and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(val) = row.get(3) else { continue };
            let attr = attr_raw.trim_start_matches(':');

            let s = sense_map
                .entry((word.to_string(), s_eid.to_string()))
                .or_insert_with(|| SavedSense {
                    id: String::new(),
                    pos: String::new(),
                    gloss: String::new(),
                    added_at: 0,
                });

            match attr {
                "sense/id" => s.id = val.as_str().unwrap_or_default().to_string(),
                "has-pos" => {
                    if let Some(raw_pos) = val.as_str() {
                        s.pos = strip_pos_prefix(raw_pos);
                    }
                }
                "sense/gloss" => s.gloss = val.as_str().unwrap_or_default().to_string(),
                "sense/added-at" => {
                    let ts = val.as_u64().unwrap_or(0);
                    s.added_at = ts;
                    if s.id.is_empty() {
                        s.id = format!("{}-{}", word.trim(), ts);
                    }
                }
                _ => {}
            }
        }

        for ((word, _), sense) in sense_map {
            if let Some(entry) = vocab_book.get_mut(&word)
                && !sense.gloss.is_empty()
            {
                entry.senses.push(sense);
            }
        }

        for entry in vocab_book.values_mut() {
            entry.senses.sort_by_key(|s| s.added_at);
        }
    }

    vocab_book
}

fn strip_pos_prefix(raw: &str) -> String {
    raw.trim_start_matches(':')
        .trim_start_matches("pos/")
        .to_string()
}

pub(super) fn sync_snapshots(db: &mut LocalGraphDb, vocab_book: &HashMap<String, VocabItem>) {
    db.prev_vocab_snapshots = vocab_book.clone();
}

fn extract_rows(json_str: &str) -> Option<Vec<Vec<Value>>> {
    let parsed: Value = serde_json::from_str(json_str).ok()?;
    let arr = parsed.get("results")?.as_array()?;
    Some(arr.iter().filter_map(|r| r.as_array().cloned()).collect())
}
