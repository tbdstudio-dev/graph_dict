use crate::models::VocabItem;
#[cfg(not(target_arch = "wasm32"))]
use minigraf::Minigraf;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MemoryEvent {
    LookedUp {
        word: String,
        timestamp_ms: u64,
    },
    Encountered {
        word: String,
        source_id: i64,
        is_sense: bool,
        timestamp_ms: u64,
    },
    UpsertVocab {
        item: VocabItem,
        timestamp_ms: u64,
    },
    RemoveVocab {
        word: String,
        timestamp_ms: u64,
    },
    RemoveHistory {
        word: String,
        timestamp_ms: u64,
    },
    ClearHistory {
        timestamp_ms: u64,
    },
}

pub struct UserMemoryDb {
    #[cfg(not(target_arch = "wasm32"))]
    pub graph: Minigraf,
    /// 單字累計查詢次數快取（小寫單字 -> 次數）
    pub lookup_counts: HashMap<String, u32>,
    /// 單字在語境中遇見的次數快取（小寫單字 -> 次數）
    pub encounter_counts: HashMap<String, u32>,
}

impl UserMemoryDb {
    pub fn new() -> Result<Self, String> {
        #[cfg(not(target_arch = "wasm32"))]
        let graph = Minigraf::in_memory().map_err(|e| format!("初始化 Minigraf 失敗: {:?}", e))?;

        Ok(Self {
            #[cfg(not(target_arch = "wasm32"))]
            graph,
            lookup_counts: HashMap::new(),
            encounter_counts: HashMap::new(),
        })
    }

    /// 啟動時從 Storage Worker 回傳的 WAL 串流逐幀還原狀態（具抗崩潰保護）
    pub fn from_wal_bytes(
        wal: &[u8],
    ) -> Result<(Self, HashMap<String, VocabItem>, Vec<String>), String> {
        let mut instance = Self::new()?;
        let mut vocab_book = HashMap::new();
        let mut history = Vec::new();

        let mut cursor = 0;
        while cursor + 4 <= wal.len() {
            let len = u32::from_le_bytes(wal[cursor..cursor + 4].try_into().unwrap()) as usize;
            cursor += 4;
            if cursor + len > wal.len() {
                break; // 安全忽略最後一筆可能未寫完的殘缺幀
            }
            let ev: MemoryEvent = postcard::from_bytes(&wal[cursor..cursor + len])
                .map_err(|e| format!("解析 WAL 事件失敗: {:?}", e))?;
            cursor += len;

            match &ev {
                MemoryEvent::LookedUp { word, .. } => {
                    if !history.contains(word) {
                        history.push(word.clone());
                    }
                }
                MemoryEvent::RemoveHistory { word, .. } => {
                    history.retain(|w| w != word);
                }
                MemoryEvent::ClearHistory { .. } => {
                    history.clear();
                }
                MemoryEvent::UpsertVocab { item, .. } => {
                    vocab_book.insert(item.word.clone(), item.clone());
                }
                MemoryEvent::RemoveVocab { word, .. } => {
                    vocab_book.remove(word);
                }
                _ => {}
            }
            instance.apply_event(&ev);
        }

        Ok((instance, vocab_book, history))
    }

    /// 記錄並回傳該筆事件的 Postcard 位元組（直接送交 Worker 增量追加）
    pub fn record_lookup(&mut self, word: &str) -> Option<Vec<u8>> {
        let clean = word.trim().to_lowercase();
        if clean.is_empty() {
            return None;
        }
        self.commit_event(MemoryEvent::LookedUp {
            word: clean,
            timestamp_ms: Self::now_ms(),
        })
    }

    pub fn record_encounter(
        &mut self,
        word: &str,
        source_id: i64,
        is_sense: bool,
    ) -> Option<Vec<u8>> {
        let clean = word.trim().to_lowercase();
        if clean.is_empty() {
            return None;
        }
        self.commit_event(MemoryEvent::Encountered {
            word: clean,
            source_id,
            is_sense,
            timestamp_ms: Self::now_ms(),
        })
    }

    pub fn record_vocab_upsert(&mut self, item: &VocabItem) -> Option<Vec<u8>> {
        self.commit_event(MemoryEvent::UpsertVocab {
            item: item.clone(),
            timestamp_ms: Self::now_ms(),
        })
    }

    pub fn record_vocab_remove(&mut self, word: &str) -> Option<Vec<u8>> {
        self.commit_event(MemoryEvent::RemoveVocab {
            word: word.trim().to_lowercase(),
            timestamp_ms: Self::now_ms(),
        })
    }

    pub fn record_history_remove(&mut self, word: &str) -> Option<Vec<u8>> {
        self.commit_event(MemoryEvent::RemoveHistory {
            word: word.trim().to_lowercase(),
            timestamp_ms: Self::now_ms(),
        })
    }

    pub fn record_history_clear(&mut self) -> Option<Vec<u8>> {
        self.commit_event(MemoryEvent::ClearHistory {
            timestamp_ms: Self::now_ms(),
        })
    }

    fn commit_event(&mut self, ev: MemoryEvent) -> Option<Vec<u8>> {
        self.apply_event(&ev);
        postcard::to_allocvec(&ev).ok()
    }

    pub fn apply_event(&mut self, ev: &MemoryEvent) {
        match ev {
            MemoryEvent::LookedUp { word, timestamp_ms } => {
                *self.lookup_counts.entry(word.clone()).or_insert(0) += 1;
                let stmt = format!(
                    "(transact [[:word/{w} :user/looked-up {ts}]])",
                    w = Self::escape_ident(word),
                    ts = timestamp_ms
                );
                self.exec_graph(&stmt);
            }
            MemoryEvent::Encountered {
                word,
                source_id,
                is_sense,
                timestamp_ms,
            } => {
                *self.encounter_counts.entry(word.clone()).or_insert(0) += 1;
                let kind = if *is_sense { "sense" } else { "sentence" };
                let stmt = format!(
                    "(transact [[:word/{w} :user/encountered-{k} {sid}] [:word/{w} :user/last-seen {ts}]])",
                    w = Self::escape_ident(word),
                    k = kind,
                    sid = source_id,
                    ts = timestamp_ms
                );
                self.exec_graph(&stmt);
            }
            MemoryEvent::UpsertVocab { item, timestamp_ms } => {
                let w = Self::escape_ident(&item.word);
                let mut facts = vec![
                    format!("[:word/{} :vocab/in-deck true]", w),
                    format!("[:word/{} :vocab/next-review {}]", w, item.next_review_day),
                    format!("[:word/{} :vocab/updated-at {}]", w, timestamp_ms),
                ];
                for tag in &item.tags {
                    facts.push(format!(
                        "[:word/{} :vocab/tag \"{}\"]",
                        w,
                        Self::escape_str(tag)
                    ));
                }
                let stmt = format!("(transact [{}])", facts.join(" "));
                self.exec_graph(&stmt);
            }
            MemoryEvent::RemoveVocab { word, timestamp_ms } => {
                let w = Self::escape_ident(word);
                let stmt = format!(
                    "(transact [[:word/{} :vocab/in-deck false] [:word/{} :vocab/removed-at {}]])",
                    w, w, timestamp_ms
                );
                self.exec_graph(&stmt);
            }
            MemoryEvent::RemoveHistory { .. } | MemoryEvent::ClearHistory { .. } => {}
        }
    }

    fn exec_graph(&mut self, _stmt: &str) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = self.graph.execute(_stmt);
        }
    }

    fn now_ms() -> u64 {
        js_sys::Date::now() as u64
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
