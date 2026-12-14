pub mod client;
mod codec;
pub mod protocol;
mod restore;

use crate::models::VocabItem;
pub use client::{DbEvent, LocalDbClient};
pub use protocol::{WorkerCommand, WorkerResponse};
pub use restore::{await_deck_vocab_book, start_deck_queries};
use std::collections::{HashMap, HashSet};

pub const INIT_QUERY_ID: u64 = 1;

fn now_secs() -> u64 {
    (js_sys::Date::now() / 1000.0) as u64
}

/// 個人圖譜記憶庫狀態追蹤器（OPFS Minigraf 前端代理）
pub struct LocalGraphDb {
    pub(super) lookup_counts: HashMap<String, u32>,
    pub(super) prev_last_lookup: HashMap<String, u64>,
    pub(super) in_history: HashSet<String>,
    pub(super) encounter_counts: HashMap<String, u32>,
    pub(super) prev_vocab_snapshots: HashMap<String, VocabItem>,
}

impl LocalGraphDb {
    pub fn new() -> Self {
        Self {
            lookup_counts: HashMap::new(),
            prev_last_lookup: HashMap::new(),
            in_history: HashSet::new(),
            encounter_counts: HashMap::new(),
            prev_vocab_snapshots: HashMap::new(),
        }
    }

    pub fn get_lookup_count(&self, word: &str) -> u32 {
        self.lookup_counts
            .get(&word.trim().to_lowercase())
            .copied()
            .unwrap_or(0)
    }

    pub fn get_encounter_count(&self, word: &str) -> u32 {
        self.encounter_counts
            .get(&word.trim().to_lowercase())
            .copied()
            .unwrap_or(0)
    }

    pub fn record_lookup(&mut self, word: &str) -> Option<WorkerCommand> {
        let clean = word.trim().to_lowercase();
        if clean.is_empty() {
            return None;
        }
        let timestamp_secs = now_secs();
        let prev_count = self.lookup_counts.get(&clean).copied().unwrap_or(0);
        let new_count = prev_count + 1;
        let prev_ts = self.prev_last_lookup.get(&clean).copied();

        self.lookup_counts.insert(clean.clone(), new_count);
        self.prev_last_lookup.insert(clean.clone(), timestamp_secs);
        self.in_history.insert(clean.clone());

        let commands = codec::encode_lookup(&clean, prev_count, new_count, prev_ts, timestamp_secs);
        Some(WorkerCommand::Transact { commands })
    }

    pub fn record_history_remove(&mut self, word: &str) -> Option<WorkerCommand> {
        let clean = word.trim().to_lowercase();
        if clean.is_empty() || !self.in_history.remove(&clean) {
            return None;
        }
        let commands = codec::encode_hide_history(&[clean]);
        (!commands.is_empty()).then_some(WorkerCommand::Transact { commands })
    }

    pub fn record_history_clear(&mut self) -> Option<WorkerCommand> {
        let removed: Vec<String> = self.in_history.drain().collect();
        let commands = codec::encode_hide_history(&removed);
        (!commands.is_empty()).then_some(WorkerCommand::Transact { commands })
    }

    pub fn record_encounter(
        &mut self,
        word: &str,
        target_id: i64,
        is_sense: bool,
    ) -> Option<WorkerCommand> {
        let clean = word.trim().to_lowercase();
        if clean.is_empty() {
            return None;
        }
        *self.encounter_counts.entry(clean.clone()).or_insert(0) += 1;
        let commands = codec::encode_encounter(&clean, target_id, is_sense);
        Some(WorkerCommand::Transact { commands })
    }

    pub fn record_vocab_upsert(&mut self, item: &VocabItem) -> Option<WorkerCommand> {
        let clean = item.word.trim().to_lowercase();
        if clean.is_empty() {
            return None;
        }
        let prev = self.prev_vocab_snapshots.get(&clean).cloned();
        let commands = codec::encode_vocab_upsert(&clean, prev.as_ref(), item);

        let mut normalized = item.clone();
        normalized.word = clean.clone();
        self.prev_vocab_snapshots.insert(clean, normalized);

        (!commands.is_empty()).then_some(WorkerCommand::Transact { commands })
    }

    pub fn record_vocab_remove(&mut self, word: &str) -> Option<WorkerCommand> {
        let clean = word.trim().to_lowercase();
        if clean.is_empty() {
            return None;
        }
        self.prev_vocab_snapshots.remove(&clean);
        let commands = codec::encode_vocab_remove(&clean);
        Some(WorkerCommand::Transact { commands })
    }

    pub fn sync_vocab_snapshots(&mut self, vocab_book: &HashMap<String, VocabItem>) {
        restore::sync_snapshots(self, vocab_book);
    }

    pub fn sync_history_snapshots(&mut self, history_ts: &HashMap<String, u64>) {
        self.in_history.clear();
        for (word, ts) in history_ts {
            self.in_history.insert(word.clone());
            self.prev_last_lookup.insert(word.clone(), *ts);
        }
    }
}
