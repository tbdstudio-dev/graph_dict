use crate::engine::DictGraph;
use crate::models::{SenseNode, SentenceNode, WordNode, WordRelation};
use anyhow::{Result, anyhow};
use cozo::{DataValue, DbInstance, ScriptMutability};
use std::collections::BTreeMap;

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

impl DictGraph {
    /// 建立批次寫入工作階段
    pub fn batch(&self) -> GraphBatch<'_> {
        GraphBatch::new(&self.db)
    }
}

pub struct GraphBatch<'a> {
    db: &'a DbInstance,
    words: Vec<DataValue>,
    senses: Vec<DataValue>,
    sentences: Vec<DataValue>,
    has_sense_edges: Vec<DataValue>,
    has_example_edges: Vec<DataValue>,
    sense_rel_edges: Vec<DataValue>,
    sent_word_edges: Vec<DataValue>,
    sense_word_edges: Vec<DataValue>,
}

impl<'a> GraphBatch<'a> {
    pub(crate) fn new(db: &'a DbInstance) -> Self {
        Self {
            db,
            words: Vec::with_capacity(5000),
            senses: Vec::with_capacity(5000),
            sentences: Vec::with_capacity(5000),
            has_sense_edges: Vec::with_capacity(5000),
            has_example_edges: Vec::with_capacity(5000),
            sense_rel_edges: Vec::with_capacity(5000),
            sent_word_edges: Vec::with_capacity(5000),
            sense_word_edges: Vec::with_capacity(5000),
        }
    }

    pub fn create_word_node(&mut self, node: WordNode) {
        self.words
            .push(cozo_row!(node.text, node.ipa_us, node.ipa_uk));
    }

    pub fn create_sense_node(&mut self, node: SenseNode) {
        self.senses.push(cozo_row!(
            node.id,
            node.def_lang,
            node.pos,
            node.gloss,
            node.source
        ));
    }

    pub fn create_sentence_node(&mut self, node: SentenceNode) {
        self.sentences.push(cozo_row!(
            node.id,
            node.text,
            node.translation,
            node.ex_type
        ));
    }

    /// 建立加速前綴邊：(Word, lang_code) -[:HAS_SENSE]-> (Sense)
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
    pub fn connect_sentence_word(&mut self, sent_id: i64, word: &str, index: i64) {
        self.sent_word_edges.push(cozo_row!(sent_id, word, index));
    }

    /// 建立邊：(Sense) -[:CONTAINS_WORD]-> (Word)（供英文詞義解釋展開與反向定義圖譜使用）
    pub fn connect_sense_word(&mut self, sense_id: i64, word: &str, index: i64) {
        self.sense_word_edges.push(cozo_row!(sense_id, word, index));
    }

    /// 零拷貝刷入資料庫（使用拆分借用，完全無需 clone）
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
            "?[sent_id, word, index] <- $rows :put edge_sent_word { sent_id, word, index }",
        )?;
        Self::flush_simple(
            self.db,
            &mut self.sense_word_edges,
            "?[sense_id, word, index] <- $rows :put edge_sense_word { sense_id, word, index }",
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
