use crate::models::VocabItem;
#[cfg(not(target_arch = "wasm32"))]
use minigraf::Minigraf;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 序列化後透過 OPFS 儲存的雙時間軸學習事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MemoryEvent {
    /// 查詢了某個單字
    LookedUp { word: String, timestamp_ms: u64 },
    /// 在例句或詞義圖譜中遇見單字
    Encountered {
        word: String,
        source_id: i64,
        is_sense: bool,
        timestamp_ms: u64,
    },
    /// 新增或更新單字本項目（包含標籤與 SM-2 複習排程）
    UpsertVocab { item: VocabItem, timestamp_ms: u64 },
    /// 從單字本移除單字
    RemoveVocab { word: String, timestamp_ms: u64 },
}

/// 基於 Postcard 事件流（及原生環境 Minigraf 圖譜）的個人學習記憶庫
pub struct UserMemoryDb {
    #[cfg(not(target_arch = "wasm32"))]
    pub graph: Minigraf,
    pub events: Vec<MemoryEvent>,
    /// 單字累計查詢次數快取（小寫單字 -> 次數）
    pub lookup_counts: HashMap<String, u32>,
    /// 單字在語境中遇見的次數快取（小寫單字 -> 次數）
    pub encounter_counts: HashMap<String, u32>,
}

impl UserMemoryDb {
    /// 建立全新的空白記憶庫
    pub fn new() -> Result<Self, String> {
        #[cfg(not(target_arch = "wasm32"))]
        let graph = Minigraf::in_memory().map_err(|e| format!("初始化 Minigraf 失敗: {:?}", e))?;

        Ok(Self {
            #[cfg(not(target_arch = "wasm32"))]
            graph,
            events: Vec::new(),
            lookup_counts: HashMap::new(),
            encounter_counts: HashMap::new(),
        })
    }

    /// 網頁啟動時，從 OPFS 讀出的 Postcard 位元組還原整個記憶庫、vocab_book 與查詢歷史
    pub fn from_opfs_bytes(
        bytes: &[u8],
    ) -> Result<(Self, HashMap<String, VocabItem>, Vec<String>), String> {
        let events: Vec<MemoryEvent> =
            postcard::from_bytes(bytes).map_err(|e| format!("解析 OPFS 記憶檔失敗: {:?}", e))?;

        let mut instance = Self::new()?;
        let mut vocab_book = HashMap::new();
        let mut history = Vec::new();

        for ev in events {
            match &ev {
                MemoryEvent::LookedUp { word, .. } => {
                    if !history.contains(word) {
                        history.push(word.clone());
                    }
                }
                MemoryEvent::UpsertVocab { item, .. } => {
                    vocab_book.insert(item.word.clone(), item.clone());
                }
                MemoryEvent::RemoveVocab { word, .. } => {
                    vocab_book.remove(word);
                }
                _ => {}
            }
            instance.ingest_event(ev)?;
        }

        Ok((instance, vocab_book, history))
    }

    /// 序列化為 Postcard 位元組，供 opfs::save_bytes 寫入本地檔案
    pub fn to_opfs_bytes(&self) -> Result<Vec<u8>, String> {
        postcard::to_allocvec(&self.events).map_err(|e| format!("序列化記憶庫失敗: {:?}", e))
    }

    /// 記錄一次單字查詢
    pub fn record_lookup(&mut self, word: &str) -> Result<(), String> {
        let clean = word.trim().to_lowercase();
        if clean.is_empty() {
            return Ok(());
        }
        let ev = MemoryEvent::LookedUp {
            word: clean,
            timestamp_ms: Self::now_ms(),
        };
        self.ingest_event(ev)
    }

    /// 記錄在句子或詞義中遇見該單字
    pub fn record_encounter(
        &mut self,
        word: &str,
        source_id: i64,
        is_sense: bool,
    ) -> Result<(), String> {
        let clean = word.trim().to_lowercase();
        if clean.is_empty() {
            return Ok(());
        }
        let ev = MemoryEvent::Encountered {
            word: clean,
            source_id,
            is_sense,
            timestamp_ms: Self::now_ms(),
        };
        self.ingest_event(ev)
    }

    /// 記錄單字本項目的新增或更新（標籤、複習進度等）
    pub fn record_vocab_upsert(&mut self, item: &VocabItem) -> Result<(), String> {
        let ev = MemoryEvent::UpsertVocab {
            item: item.clone(),
            timestamp_ms: Self::now_ms(),
        };
        self.ingest_event(ev)
    }

    /// 記錄從單字本移除單字
    pub fn record_vocab_remove(&mut self, word: &str) -> Result<(), String> {
        let ev = MemoryEvent::RemoveVocab {
            word: word.trim().to_lowercase(),
            timestamp_ms: Self::now_ms(),
        };
        self.ingest_event(ev)
    }

    /// 將單一事件寫入圖譜（非 WASM 環境）並更新記憶體快取
    fn ingest_event(&mut self, ev: MemoryEvent) -> Result<(), String> {
        match &ev {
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
        }

        self.events.push(ev);
        Ok(())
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
