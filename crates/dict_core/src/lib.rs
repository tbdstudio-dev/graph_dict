pub mod batch;
pub mod engine;
pub mod models;
pub mod phonetics;
pub mod query;

pub use batch::GraphBatch;
pub use engine::DictGraph;
pub use models::*;
pub use phonetics::ipa_to_kk;

/*


use anyhow::{Result, anyhow};
use cozo::{DataValue, DbInstance, ScriptMutability};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// ==========================================
// 1. 內部輔助工具：統一轉換與零拷貝建列巨集
// ==========================================

trait IntoCozoVal {
    fn into_cozo(self) -> DataValue;
}

impl IntoCozoVal for String {
    fn into_cozo(self) -> DataValue {
        DataValue::from(self)
    }
}

impl IntoCozoVal for &str {
    fn into_cozo(self) -> DataValue {
        DataValue::from(self)
    }
}

impl IntoCozoVal for i64 {
    fn into_cozo(self) -> DataValue {
        DataValue::from(self)
    }
}

impl<T: IntoCozoVal> IntoCozoVal for Option<T> {
    fn into_cozo(self) -> DataValue {
        match self {
            Some(v) => v.into_cozo(),
            None => DataValue::Null,
        }
    }
}

macro_rules! cozo_row {
    ($($val:expr),* $(,)?) => {
        DataValue::List(vec![$($val.into_cozo()),*])
    };
}

// ==========================================
// 2. 純粹的領域模型 (Domain Models)
// ==========================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordNode {
    pub text: String,
    pub ipa_us: Option<String>,
    pub ipa_uk: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SenseNode {
    pub id: i64,
    pub def_lang: String, // "en" 或 "zh"
    pub pos: String,
    pub gloss: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentenceNode {
    pub id: i64,
    pub text: String,
    pub translation: Option<String>,
    pub ex_type: String, // "example" 或 "quotation"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WordRelation {
    Synonym,
    Antonym,
    Hypernym,
    Meronym,
    Related,
}

impl WordRelation {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Synonym => "synonym",
            Self::Antonym => "antonym",
            Self::Hypernym => "hypernym",
            Self::Meronym => "meronym",
            Self::Related => "related",
        }
    }
}

// ==========================================
// 3. 純 Graph 資料庫引擎 (DictGraph)
// ==========================================

pub struct DictGraph {
    db: DbInstance,
}

impl DictGraph {
    /// 開啟或建立基於 SQLite 的單一檔案圖形資料庫（適合桌面版 GPUI 與後端）
    pub fn open_sqlite(path: &str) -> Result<Self> {
        let db = DbInstance::new("sqlite", path, Default::default())
            .map_err(|e| anyhow!("無法開啟 SQLite 圖形資料庫: {:?}", e))?;
        let graph = Self { db };
        graph.init_schema()?;
        Ok(graph)
    }

    /// 開啟純記憶體圖形資料庫（適合 WASM 前端載入子圖分片）
    pub fn open_memory() -> Result<Self> {
        let db = DbInstance::new("mem", "", Default::default())
            .map_err(|e| anyhow!("無法建立記憶體圖形資料庫: {:?}", e))?;
        let graph = Self { db };
        graph.init_schema()?;
        Ok(graph)
    }

    /// 初始化 100% 純粹的 Nodes + Edges Schema（節點完全不含外鍵 ID）
    fn init_schema(&self) -> Result<()> {
        let schema = r#"
            :create node_word { text: String => ipa_us: String?, ipa_uk: String? }
            :create node_sense { id: Int => def_lang: String, pos: String, gloss: String, source: String }
            :create node_sentence { id: Int => text: String, translation: String?, ex_type: String }

            :create edge_has_sense { word: String, lang_code: String, sense_id: Int }
            :create edge_has_example { sense_id: Int, sent_id: Int }
            :create edge_sense_rel { sense_id: Int, rel_type: String, target_word: String, source: String }
            :create edge_sent_word { sent_id: Int, word: String }
        "#;

        for line in schema.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let _ = self
                .db
                .run_script(line, Default::default(), ScriptMutability::Mutable);
        }
        Ok(())
    }

    /// 取得底層 CozoDB 實例參考（供進階自訂 Datalog 查詢使用）
    pub fn inner_db(&self) -> &DbInstance {
        &self.db
    }

    /// 建立批次寫入工作階段
    pub fn batch(&self) -> GraphBatch<'_> {
        GraphBatch::new(&self.db)
    }
}

// ==========================================
// 4. 零拷貝強型別批次建構器 (GraphBatch)
// ==========================================

pub struct GraphBatch<'a> {
    db: &'a DbInstance,
    words: Vec<DataValue>,
    senses: Vec<DataValue>,
    sentences: Vec<DataValue>,
    has_sense_edges: Vec<DataValue>,
    has_example_edges: Vec<DataValue>,
    sense_rel_edges: Vec<DataValue>,
    sent_word_edges: Vec<DataValue>,
}

impl<'a> GraphBatch<'a> {
    fn new(db: &'a DbInstance) -> Self {
        Self {
            db,
            words: Vec::with_capacity(5000),
            senses: Vec::with_capacity(5000),
            sentences: Vec::with_capacity(5000),
            has_sense_edges: Vec::with_capacity(5000),
            has_example_edges: Vec::with_capacity(5000),
            sense_rel_edges: Vec::with_capacity(5000),
            sent_word_edges: Vec::with_capacity(5000),
        }
    }

    /// 建立單字節點
    pub fn create_word_node(&mut self, node: WordNode) {
        self.words
            .push(cozo_row!(node.text, node.ipa_us, node.ipa_uk));
    }

    /// 建立詞義節點
    pub fn create_sense_node(&mut self, node: SenseNode) {
        self.senses.push(cozo_row!(
            node.id,
            node.def_lang,
            node.pos,
            node.gloss,
            node.source
        ));
    }

    /// 建立造句節點
    pub fn create_sentence_node(&mut self, node: SentenceNode) {
        self.sentences.push(cozo_row!(
            node.id,
            node.text,
            node.translation,
            node.ex_type
        ));
    }

    /// 建立邊：(Word) -[:HAS_SENSE]-> (Sense)
    pub fn connect_word_sense(&mut self, word: &str, lang_code: &str, sense_id: i64) {
        self.has_sense_edges
            .push(cozo_row!(word, lang_code, sense_id));
    }

    /// 建立邊：(Sense) -[:HAS_EXAMPLE]-> (Sentence)
    pub fn connect_sense_sentence(&mut self, sense_id: i64, sent_id: i64) {
        self.has_example_edges.push(cozo_row!(sense_id, sent_id));
    }

    /// 建立邊：(Sense) -[:SYNONYM | :HYPERNYM | ...]-> (TargetWord)
    pub fn connect_sense_relation(
        &mut self,
        sense_id: i64,
        rel: WordRelation,
        target_word: &str,
        source: &str,
    ) {
        self.sense_rel_edges
            .push(cozo_row!(sense_id, rel.as_str(), target_word, source));
    }

    /// 建立邊：(Sentence) -[:CONTAINS_WORD]-> (Word)
    pub fn connect_sentence_word(&mut self, sent_id: i64, word: &str) {
        self.sent_word_edges.push(cozo_row!(sent_id, word));
    }

    /// 將累積的節點與邊一次性刷入資料庫並清空緩衝區
    pub fn flush(&mut self) -> Result<()> {
        if !self.words.is_empty() {
            let mut params = BTreeMap::new();
            params.insert(
                "rows".into(),
                DataValue::List(std::mem::take(&mut self.words)),
            );
            self.db
                .run_script(
                    r#"
                    incoming[text, us, uk] <- $rows
                    all_records[text, us, uk] := incoming[text, us, uk]
                    all_records[text, us, uk] := incoming[text, _, _], *node_word[text, us, uk]

                    agg[text, choice(us), choice(uk)] := all_records[text, us, uk]
                    ?[text, ipa_us, ipa_uk] := agg[text, ipa_us, ipa_uk]
                    :put node_word { text => ipa_us, ipa_uk }
                    "#,
                    params,
                    ScriptMutability::Mutable,
                )
                .map_err(|e| anyhow!("Flush node_word error: {:?}", e))?;
        }

        Self::flush_simple(
            self.db,
            &mut self.senses,
            "?[id, def_lang, pos, gloss, source] <- $rows :put node_sense { id => def_lang, pos, gloss, source }",
        )?;
        Self::flush_simple(
            self.db,
            &mut self.sentences,
            "?[id, text, translation, ex_type] <- $rows :put node_sentence { id => text, translation, ex_type }",
        )?;
        Self::flush_simple(
            self.db,
            &mut self.has_sense_edges,
            "?[word, lang_code, sense_id] <- $rows :put edge_has_sense { word, lang_code, sense_id }",
        )?;
        Self::flush_simple(
            self.db,
            &mut self.has_example_edges,
            "?[sense_id, sent_id] <- $rows :put edge_has_example { sense_id, sent_id }",
        )?;
        Self::flush_simple(
            self.db,
            &mut self.sense_rel_edges,
            "?[sense_id, rel_type, target_word, source] <- $rows :put edge_sense_rel { sense_id, rel_type, target_word, source }",
        )?;
        Self::flush_simple(
            self.db,
            &mut self.sent_word_edges,
            "?[sent_id, word] <- $rows :put edge_sent_word { sent_id, word }",
        )?;

        Ok(())
    }

    fn flush_simple(db: &DbInstance, buf: &mut Vec<DataValue>, script: &str) -> Result<()> {
        if buf.is_empty() {
            return Ok(());
        }
        let mut params = BTreeMap::new();
        params.insert("rows".into(), DataValue::List(std::mem::take(buf)));
        db.run_script(script, params, ScriptMutability::Mutable)
            .map_err(|e| anyhow!("Flush error: {:?}", e))?;
        Ok(())
    }
}
*/
