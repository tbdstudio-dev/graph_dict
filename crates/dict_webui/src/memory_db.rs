/*
# Minigraf 個人學習記憶圖譜 Schema（三節點拓撲設計）
## 1. 節點拓撲與關聯邊（Graph Topology）
```text
  :profile/self (起點：使用者)
        │
        ├── :own ──► :rel/<word> (中介關係節點：個人互動紀錄)
        │                 │
        │                 └── :rel/word ──► :word/<word> (單字本體節點)
        │                                         │
        │                                         └── :remember ──► :sm2/<word> (記憶演算法節點)
```
## 2. 各節點屬性定義（Attributes）
### [A] 關係中介節點 `:rel/<word>`（記錄查詢足跡、收藏狀態與個人筆記）
- `:rel/word`                 -> `:word/<word>` (Ref: 指向目標單字節點)
- `:rel/lookup-count`         -> `u32`          (Single: 累計查詢次數，每次查詢遞增並 retract 舊值)
- `:rel/last-lookup`          -> `u64`          (Single: 最後查詢時間戳 ms，用於排序左側歷史)
- `:rel/history-hidden`       -> `bool`         (Single: 是否在左側歷史欄隱藏)
- `:rel/in-deck`              -> `bool`         (Single: 是否已收入單字本)
- `:rel/custom-meaning`       -> `String`       (Single: 使用者自訂核心釋義)
- `:rel/note`                 -> `String`       (Single: 助記法或個人筆記)
- `:rel/tag`                  -> `String`       (Multi : 分類標籤，如 "多益"、"核心詞彙")
- `:rel/encountered-sense`    -> `i64`          (Multi : 展開詞義節點時遇見的 sense_id)
- `:rel/encountered-sentence` -> `i64`          (Multi : 展開例句節點時遇見的 sent_id)
### [B] 單字本體節點 `:word/<word>`（純粹語言學客觀屬性）
- `:word/text`                -> `String`       (Single: 單字原始拼字，用於反查內部 UUID)
- `:word/phonetic`            -> `String`       (Single: 音標，如 "/əˈbændən/")
- `:word/pos-sense`           -> `String`       (Multi : 各詞性精選釋義，格式 "<pos> <gloss>")
### [C] 記憶排程節點 `:sm2/<word>`（間隔重複演算法狀態）
- `:sm2/added-day`            -> `u32`          (Single: 加入單字本的基準天數)
- `:sm2/next-day`             -> `u32`          (Single: 下次到期複習日)
- `:sm2/interval`             -> `u32`          (Single: 當前複習間隔天數)
- `:sm2/ease`                 -> `u16`          (Single: 難易度係數百分比，預設 250 = 2.5x)
- `:sm2/reviews`              -> `u32`          (Single: 累計複習次數)
- `:sm2/lapses`               -> `u32`          (Single: 累計遺忘次數)
 */

use crate::models::VocabItem;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WorkerCommand {
    Transact { datalog: String },
    Query { request_id: u64, datalog: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WorkerResponse {
    Ready,
    OpenError { message: String },
    QueryResult { request_id: u64, json: String },
    ExecError { message: String },
}

pub const INIT_QUERY_ID: u64 = 1;

pub struct UserMemoryDb {
    pub lookup_counts: HashMap<String, u32>,
    pub encounter_counts: HashMap<String, u32>,
    /// 記錄每個單字上一次寫入的快照，用於在更新時自動 retract 舊值，保持圖譜乾淨
    prev_vocab_snapshots: HashMap<String, VocabItem>,
    prev_last_lookup: HashMap<String, u64>,
}

impl UserMemoryDb {
    pub fn new() -> Self {
        Self {
            lookup_counts: HashMap::new(),
            encounter_counts: HashMap::new(),
            prev_vocab_snapshots: HashMap::new(),
            prev_last_lookup: HashMap::new(),
        }
    }

    pub fn build_init_query() -> String {
        r#"(query [:find ?e ?a ?v :where [?e ?a ?v]])"#.to_string()
    }

    /// 還原三節點圖譜：:profile/self -[:own]-> :rel/<word> -> :word/<word> -[:remember]-> :sm2/<word>
    pub fn restore_from_query_json(
        &mut self,
        json_str: &str,
    ) -> (HashMap<String, VocabItem>, Vec<String>) {
        let mut word_uuid_to_text: HashMap<String, String> = HashMap::new();
        let mut rel_uuid_to_word_uuid: HashMap<String, String> = HashMap::new();
        let mut sm2_uuid_to_word_uuid: HashMap<String, String> = HashMap::new();
        let mut triples: Vec<(String, String, Value)> = Vec::new();

        let Ok(parsed) = serde_json::from_str::<Value>(json_str) else {
            return (HashMap::new(), Vec::new());
        };
        let Some(rows) = parsed.get("results").and_then(|r| r.as_array()) else {
            return (HashMap::new(), Vec::new());
        };

        // 第一輪：先建立三種 Node 的 UUID 關聯指標（:rel/word、:remember 與 :word/text）
        for row in rows {
            let Some(cols) = row.as_array() else { continue };
            if cols.len() != 3 {
                continue;
            }
            let eid = cols[0].as_str().unwrap_or_default().to_string();
            let attr = cols[1]
                .as_str()
                .unwrap_or_default()
                .trim_start_matches(':')
                .to_string();
            let val = cols[2].clone();

            if matches!(attr.as_str(), "word/text" | "rel/text" | "sm2/text")
                && let Some(w) = val.as_str()
            {
                word_uuid_to_text.insert(eid.clone(), w.to_string());
            }
            triples.push((eid, attr, val));
        }

        let mut vocab_book: HashMap<String, VocabItem> = HashMap::new();
        let mut in_deck_map: HashMap<String, bool> = HashMap::new();
        let mut hidden_map: HashMap<String, bool> = HashMap::new();

        // 第二輪：依各三元組所屬節點類型還原屬性
        for (eid, attr, val) in triples {
            let word = if let Some(w) = word_uuid_to_text.get(&eid) {
                w.clone()
            } else if let Some(w_uuid) = rel_uuid_to_word_uuid.get(&eid)
                && let Some(w) = word_uuid_to_text.get(w_uuid)
            {
                w.clone()
            } else if let Some(w_uuid) = sm2_uuid_to_word_uuid.get(&eid)
                && let Some(w) = word_uuid_to_text.get(w_uuid)
            {
                w.clone()
            } else {
                continue;
            };

            match attr.as_str() {
                "word/text" | "rel/word" | "remember" => {}
                "rel/lookup-count" => {
                    let count = val.as_u64().unwrap_or(1) as u32;
                    let c = self.lookup_counts.entry(word.clone()).or_insert(0);
                    *c = (*c).max(count);
                    self.prev_last_lookup.entry(word).or_insert(0);
                }
                "rel/last-lookup" => {
                    let ts = val.as_u64().unwrap_or(0);
                    let t = self.prev_last_lookup.entry(word).or_insert(0);
                    *t = (*t).max(ts);
                }
                "rel/history-hidden" => {
                    hidden_map.insert(word, val.as_bool().unwrap_or(false));
                }
                "rel/encountered-sense" | "rel/encountered-sentence" => {
                    *self.encounter_counts.entry(word).or_insert(0) += 1;
                }
                "rel/in-deck" => {
                    in_deck_map.insert(word, val.as_bool().unwrap_or(false));
                }
                _ => {
                    let entry = vocab_book.entry(word.clone()).or_insert_with(|| VocabItem {
                        word,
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

                    match attr.as_str() {
                        "word/phonetic" => {
                            entry.phonetic = val.as_str().unwrap_or_default().to_string()
                        }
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
                        "rel/tag" => {
                            let tag = val.as_str().unwrap_or_default().to_string();
                            if !tag.is_empty() && !entry.tags.contains(&tag) {
                                entry.tags.push(tag);
                            }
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
        }

        let mut hist_pairs: Vec<(String, u64)> = self
            .prev_last_lookup
            .iter()
            .filter(|(w, _)| !hidden_map.get(*w).copied().unwrap_or(false))
            .map(|(w, ts)| (w.clone(), *ts))
            .collect();
        hist_pairs.sort_by_key(|(_, ts)| *ts);
        let history: Vec<String> = hist_pairs.into_iter().map(|(w, _)| w).collect();

        vocab_book.retain(|w, _| in_deck_map.get(w).copied().unwrap_or(false));
        self.prev_vocab_snapshots = vocab_book.clone();
        (vocab_book, history)
    }
    pub fn record_lookup(&mut self, word: &str) -> Option<WorkerCommand> {
        let clean = word.trim().to_lowercase();
        let id = Self::escape_ident(&clean);
        if id.is_empty() {
            return None;
        }
        let prev_count = self.lookup_counts.get(&clean).copied().unwrap_or(0);
        let new_count = prev_count + 1;
        self.lookup_counts.insert(clean.clone(), new_count);

        let prev_ts = self.prev_last_lookup.get(&clean).copied().unwrap_or(0);
        let new_ts = js_sys::Date::now() as u64;
        self.prev_last_lookup.insert(clean.clone(), new_ts);

        let w_str = Self::escape_str(&clean);
        let mut stmts = String::new();
        if prev_count > 0 {
            stmts.push_str(&format!(
                "(retract [[:rel/{id} :rel/lookup-count {prev_count}] [:rel/{id} :rel/last-lookup {prev_ts}] [:rel/{id} :rel/history-hidden true]]) "
            ));
        }
        stmts.push_str(&format!(
            "(transact [[:profile/self :own :rel/{id}] [:rel/{id} :rel/word :word/{id}] [:rel/{id} :rel/text \"{w_str}\"] [:word/{id} :word/text \"{w_str}\"] [:rel/{id} :rel/lookup-count {new_count}] [:rel/{id} :rel/history-hidden false] [:rel/{id} :rel/last-lookup {new_ts}]])"
        ));
        Some(WorkerCommand::Transact { datalog: stmts })
    }

    pub fn record_encounter(
        &mut self,
        word: &str,
        source_id: i64,
        is_sense: bool,
    ) -> Option<WorkerCommand> {
        let clean = word.trim().to_lowercase();
        let id = Self::escape_ident(&clean);
        if id.is_empty() {
            return None;
        }
        *self.encounter_counts.entry(clean.clone()).or_insert(0) += 1;
        let attr = if is_sense {
            ":rel/encountered-sense"
        } else {
            ":rel/encountered-sentence"
        };
        let w_str = Self::escape_str(&clean);
        Some(WorkerCommand::Transact {
            datalog: format!(
                "(transact [[:profile/self :own :rel/{id}] [:rel/{id} :rel/word :word/{id}] [:rel/{id} :rel/text \"{w_str}\"] [:word/{id} :word/text \"{w_str}\"] [:rel/{id} {attr} {source_id}]])"
            ),
        })
    }

    pub fn record_vocab_upsert(&mut self, item: &VocabItem) -> Option<WorkerCommand> {
        let clean = item.word.trim().to_lowercase();
        let id = Self::escape_ident(&clean);
        let w_str = Self::escape_str(&clean);

        let mut stmts = String::new();
        if let Some(old) = self.prev_vocab_snapshots.get(&clean) {
            let mut retracts = vec![
                format!("[:rel/{id} :rel/in-deck true]"),
                format!("[:sm2/{id} :sm2/next-day {}]", old.next_review_day),
                format!("[:sm2/{id} :sm2/interval {}]", old.interval_days),
                format!("[:sm2/{id} :sm2/ease {}]", old.ease_percent),
                format!("[:sm2/{id} :sm2/reviews {}]", old.review_count),
                format!("[:sm2/{id} :sm2/lapses {}]", old.lapse_count),
                format!(
                    "[:rel/{id} :rel/custom-meaning \"{}\"]",
                    Self::escape_str(old.custom_meaning.as_deref().unwrap_or(""))
                ),
                format!(
                    "[:rel/{id} :rel/note \"{}\"]",
                    Self::escape_str(old.note.as_deref().unwrap_or(""))
                ),
            ];
            for (pos, gloss) in &old.pos_senses {
                retracts.push(format!(
                    "[:word/{id} :word/pos-sense \"{} {}\"]",
                    Self::escape_str(pos),
                    Self::escape_str(gloss)
                ));
            }
            for tag in &old.tags {
                retracts.push(format!(
                    "[:rel/{id} :rel/tag \"{}\"]",
                    Self::escape_str(tag)
                ));
            }
            stmts.push_str(&format!("(retract [{}]) ", retracts.join(" ")));
        }

        let mut facts = vec![
            format!("[:profile/self :own :rel/{id}]"),
            format!("[:rel/{id} :rel/word :word/{id}]"),
            format!("[:rel/{id} :rel/text \"{w_str}\"]"),
            format!("[:word/{id} :word/text \"{w_str}\"]"),
            format!("[:word/{id} :remember :sm2/{id}]"),
            format!("[:sm2/{id} :sm2/text \"{w_str}\"]"),
            format!("[:rel/{id} :rel/in-deck true]"),
            format!("[:sm2/{id} :sm2/added-day {}]", item.added_day),
            format!("[:sm2/{id} :sm2/next-day {}]", item.next_review_day),
            format!("[:sm2/{id} :sm2/interval {}]", item.interval_days),
            format!("[:sm2/{id} :sm2/ease {}]", item.ease_percent),
            format!("[:sm2/{id} :sm2/reviews {}]", item.review_count),
            format!("[:sm2/{id} :sm2/lapses {}]", item.lapse_count),
        ];
        if !item.phonetic.is_empty() {
            facts.push(format!(
                "[:word/{id} :word/phonetic \"{}\"]",
                Self::escape_str(&item.phonetic)
            ));
        }
        for (pos, gloss) in &item.pos_senses {
            facts.push(format!(
                "[:word/{id} :word/pos-sense \"{} {}\"]",
                Self::escape_str(pos),
                Self::escape_str(gloss)
            ));
        }
        facts.push(format!(
            "[:rel/{id} :rel/custom-meaning \"{}\"]",
            Self::escape_str(item.custom_meaning.as_deref().unwrap_or(""))
        ));
        facts.push(format!(
            "[:rel/{id} :rel/note \"{}\"]",
            Self::escape_str(item.note.as_deref().unwrap_or(""))
        ));
        for tag in &item.tags {
            facts.push(format!(
                "[:rel/{id} :rel/tag \"{}\"]",
                Self::escape_str(tag)
            ));
        }

        stmts.push_str(&format!("(transact [{}])", facts.join(" ")));
        self.prev_vocab_snapshots.insert(clean, item.clone());
        Some(WorkerCommand::Transact { datalog: stmts })
    }

    pub fn record_vocab_remove(&mut self, word: &str) -> Option<WorkerCommand> {
        let clean = word.trim().to_lowercase();
        let id = Self::escape_ident(&clean);
        self.prev_vocab_snapshots.remove(&clean);
        Some(WorkerCommand::Transact {
            datalog: format!(
                "(retract [[:rel/{id} :rel/in-deck true]]) (transact [[:rel/{id} :rel/in-deck false]])"
            ),
        })
    }

    pub fn record_history_remove(&mut self, word: &str) -> Option<WorkerCommand> {
        let id = Self::escape_ident(word);
        Some(WorkerCommand::Transact {
            datalog: format!(
                "(retract [[:rel/{id} :rel/history-hidden false]]) (transact [[:rel/{id} :rel/history-hidden true]])"
            ),
        })
    }

    pub fn record_history_clear(&mut self) -> Option<WorkerCommand> {
        let words: Vec<String> = self.lookup_counts.keys().cloned().collect();
        if words.is_empty() {
            return None;
        }
        let retracts: Vec<String> = words
            .iter()
            .map(|w| format!("[:rel/{} :rel/history-hidden false]", Self::escape_ident(w)))
            .collect();
        let facts: Vec<String> = words
            .into_iter()
            .map(|w| format!("[:rel/{} :rel/history-hidden true]", Self::escape_ident(&w)))
            .collect();
        Some(WorkerCommand::Transact {
            datalog: format!(
                "(retract [{}]) (transact [{}])",
                retracts.join(" "),
                facts.join(" ")
            ),
        })
    }

    fn escape_ident(raw: &str) -> String {
        raw.trim()
            .to_lowercase()
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    }

    fn escape_str(raw: &str) -> String {
        raw.replace('\\', "\\\\").replace('"', "\\\"")
    }
}
