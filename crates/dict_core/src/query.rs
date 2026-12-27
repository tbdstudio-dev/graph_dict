use crate::engine::DictGraph;
use crate::models::{ExampleDetail, SenseDetail, SentenceTokenNode, WordCard};
use crate::phonetics::ipa_to_kk;
use anyhow::{Result, anyhow};
use cozo::{DataValue, ScriptMutability};
use std::collections::{BTreeMap, HashMap};
use tracing::{info_span, instrument};

impl DictGraph {
    /// 極速查詢單字的基礎圖譜卡片（移除昂貴的造句逐詞 JOIN，毫秒級秒開）
    #[instrument(skip(self))]
    pub fn get_word_card(
        &self,
        target_word: &str,
        include_thesaurus: bool,
    ) -> Result<Option<WordCard>> {
        let mut params = BTreeMap::new();
        params.insert("w".into(), DataValue::from(target_word));
        params.insert("inc_thes".into(), DataValue::Bool(include_thesaurus));

        // 1. 查詢單字節點基本資訊（音標與 KK 轉換）
        let word_res = info_span!("1_query_word")
            .in_scope(|| {
                self.db.run_script(
                    "?[ipa_us, ipa_uk] := *node_word[$w, ipa_us, ipa_uk]",
                    params.clone(),
                    ScriptMutability::Immutable,
                )
            })
            .map_err(|e| anyhow!("查詢 word 失敗: {:?}", e))?;

        let Some(first_row) = word_res.rows.first() else {
            return Ok(None);
        };

        let ipa_us = first_row[0].get_str().map(String::from);
        let kk_us = ipa_us.as_deref().map(ipa_to_kk);
        let ipa_uk = first_row[1].get_str().map(String::from);

        // 2. 一次性撈出所有詞義 (Word -> Sense)
        let sense_res = info_span!("2_query_sense")
            .in_scope(|| {
                self.db.run_script(
                    r#"
                    ?[sid, lang, pos, gloss] :=
                        *edge_has_sense[$w, lang, sid],
                        *node_sense[sid, _, pos, gloss, source],
                        $inc_thes or source != "thesaurus"
                    :order sid
                    "#,
                    params.clone(),
                    ScriptMutability::Immutable,
                )
            })
            .map_err(|e| anyhow!("查詢 sense 失敗: {:?}", e))?;

        // 3. 僅撈出造句純文本與 sent_id（徹底跳過 edge_sent_word 爆炸性 JOIN）
        let ex_res = info_span!("3_query_example")
            .in_scope(|| {
                self.db.run_script(
                    r#"
                    valid_sid[sid] :=
                        *edge_has_sense[$w, _, sid],
                        *node_sense[sid, _, _, _, source],
                        $inc_thes or source != "thesaurus"

                    ?[sid, sent_id, text] :=
                        valid_sid[sid],
                        *edge_has_example[sid, sent_id],
                        *node_sentence[sent_id, text, _, ex_type],
                        ex_type == "example"
                    :order sid, sent_id
                    "#,
                    params.clone(),
                    ScriptMutability::Immutable,
                )
            })
            .map_err(|e| anyhow!("批次查詢 example 失敗: {:?}", e))?;

        let mut examples_map: HashMap<i64, Vec<ExampleDetail>> = HashMap::new();
        for r in ex_res.rows {
            if let (Some(sid), Some(sent_id), Some(text)) =
                (r[0].get_int(), r[1].get_int(), r[2].get_str())
            {
                let entry = examples_map.entry(sid).or_default();
                if entry.len() < 3 {
                    entry.push(ExampleDetail {
                        sent_id,
                        text: text.to_string(),
                    });
                }
            }
        }

        // 4. 一次性批次撈出所有詞義的語意關聯詞 (Sense -> TargetWord)
        let rel_res = info_span!("4_query_relations")
            .in_scope(|| {
                self.db.run_script(
                    r#"
                    ?[sid, rel, dst] :=
                        *edge_has_sense[$w, _, sid],
                        *edge_sense_rel[sid, rel, dst, _]
                    "#,
                    params,
                    ScriptMutability::Immutable,
                )
            })
            .map_err(|e| anyhow!("批次查詢語意關聯失敗: {:?}", e))?;

        let mut relations_map: HashMap<i64, Vec<(String, String)>> = HashMap::new();
        for r in rel_res.rows {
            if let (Some(sid), Some(rel), Some(dst)) =
                (r[0].get_int(), r[1].get_str(), r[2].get_str())
            {
                relations_map
                    .entry(sid)
                    .or_default()
                    .push((rel.to_string(), dst.to_string()));
            }
        }

        // 組裝詞義卡片
        let mut senses = Vec::with_capacity(sense_res.rows.len());
        for row in sense_res.rows {
            let sid = row[0].get_int().unwrap_or(0);
            senses.push(SenseDetail {
                sense_id: sid,
                lang_code: row[1].get_str().unwrap_or("").to_string(),
                pos: row[2].get_str().unwrap_or("").to_string(),
                gloss: row[3].get_str().unwrap_or("").to_string(),
                examples: examples_map.remove(&sid).unwrap_or_default(),
                relations: relations_map.remove(&sid).unwrap_or_default(),
            });
        }

        Ok(Some(WordCard {
            word: target_word.to_string(),
            ipa_us,
            kk_us,
            ipa_uk,
            senses,
            co_occurring_words: Vec::new(),
        }))
    }

    /// 【畫布專用】按需展開單一句子的星狀單字節點（保證完整保留句中所有單字）
    #[instrument(skip(self))]
    pub fn expand_sentence_words(&self, sent_id: i64) -> Result<Vec<SentenceTokenNode>> {
        let mut params = BTreeMap::new();
        params.insert("sid".into(), DataValue::from(sent_id));

        // 1. 先無條件抓出該句子的所有單字與順序（避免沒有詞義的字被過濾掉）
        let tokens_res = self
            .db
            .run_script(
                r#"
                ?[idx, ew] := *edge_sent_word[$sid, ew, idx]
                :order idx
                "#,
                params.clone(),
                ScriptMutability::Immutable,
            )
            .map_err(|e| anyhow!("展開句子單字失敗: {:?}", e))?;

        // 2. 再批次抓出這些單字的詞義翻譯
        let gloss_res = self
            .db
            .run_script(
                r#"
                ?[ew, lang, t_sid, t_gloss] :=
                    *edge_sent_word[$sid, ew, _],
                    *edge_has_sense[ew, lang, t_sid],
                    *node_sense[t_sid, _, _, t_gloss, _]
                :order t_sid
                "#,
                params,
                ScriptMutability::Immutable,
            )
            .map_err(|e| anyhow!("查詢句子單字釋義失敗: {:?}", e))?;

        let mut gloss_map: HashMap<String, Vec<String>> = HashMap::new();
        for r in gloss_res.rows {
            if let (Some(ew), Some(lang), Some(t_gloss)) =
                (r[0].get_str(), r[1].get_str(), r[3].get_str())
            {
                let list = gloss_map.entry(ew.to_string()).or_default();
                let gloss_str = t_gloss.trim().to_string();
                if !gloss_str.is_empty() && !list.contains(&gloss_str) {
                    let is_zh = lang.starts_with("zh")
                        || gloss_str
                            .chars()
                            .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
                    if is_zh {
                        list.insert(0, gloss_str);
                    } else {
                        list.push(gloss_str);
                    }
                }
            }
        }

        let mut result = Vec::with_capacity(tokens_res.rows.len());
        for r in tokens_res.rows {
            if let (Some(index), Some(word)) = (r[0].get_int(), r[1].get_str()) {
                let glosses = gloss_map.get(word).cloned().unwrap_or_default();
                result.push(SentenceTokenNode {
                    index,
                    word: word.to_string(),
                    glosses,
                });
            }
        }

        Ok(result)
    }

    /// 【畫布專用】按需展開單一英文詞義解釋（Sense Gloss）的星狀單字節點
    #[instrument(skip(self))]
    pub fn expand_sense_words(&self, sense_id: i64) -> Result<Vec<SentenceTokenNode>> {
        let mut params = BTreeMap::new();
        params.insert("sid".into(), DataValue::from(sense_id));

        let tokens_res = self
            .db
            .run_script(
                r#"
                ?[idx, ew] := *edge_sense_word[$sid, ew, idx]
                :order idx
                "#,
                params.clone(),
                ScriptMutability::Immutable,
            )
            .map_err(|e| anyhow!("展開詞義單字失敗: {:?}", e))?;

        let gloss_res = self
            .db
            .run_script(
                r#"
                ?[ew, lang, t_sid, t_gloss] :=
                    *edge_sense_word[$sid, ew, _],
                    *edge_has_sense[ew, lang, t_sid],
                    *node_sense[t_sid, _, _, t_gloss, _]
                :order t_sid
                "#,
                params,
                ScriptMutability::Immutable,
            )
            .map_err(|e| anyhow!("查詢詞義單字釋義失敗: {:?}", e))?;

        let mut gloss_map: HashMap<String, Vec<String>> = HashMap::new();
        for r in gloss_res.rows {
            if let (Some(ew), Some(lang), Some(t_gloss)) =
                (r[0].get_str(), r[1].get_str(), r[3].get_str())
            {
                let list = gloss_map.entry(ew.to_string()).or_default();
                let gloss_str = t_gloss.trim().to_string();
                if !gloss_str.is_empty() && !list.contains(&gloss_str) {
                    let is_zh = lang.starts_with("zh")
                        || gloss_str
                            .chars()
                            .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
                    if is_zh {
                        list.insert(0, gloss_str);
                    } else {
                        list.push(gloss_str);
                    }
                }
            }
        }

        let mut result = Vec::with_capacity(tokens_res.rows.len());
        for r in tokens_res.rows {
            if let (Some(index), Some(word)) = (r[0].get_int(), r[1].get_str()) {
                let glosses = gloss_map.get(word).cloned().unwrap_or_default();
                result.push(SentenceTokenNode {
                    index,
                    word: word.to_string(),
                    glosses,
                });
            }
        }

        Ok(result)
    }

    /// 按需即時計算單字的「造句共現鄰居」（已過濾常見虛詞雜訊，供 GPUI 圖譜畫布按需呼叫）
    #[instrument(skip(self))]
    pub fn get_cooccurrence_neighbors(
        &self,
        target_word: &str,
        limit: usize,
    ) -> Result<Vec<(String, i64)>> {
        let mut params = BTreeMap::new();
        params.insert("w".into(), DataValue::from(target_word));
        params.insert("lim".into(), DataValue::from(limit as i64));

        let res = self
            .db
            .run_script(
                r#"
                stop[w] <- [
                    ["the"], ["of"], ["and"], ["to"], ["is"], ["in"], ["a"], ["an"],
                    ["that"], ["was"], ["it"], ["for"], ["on"], ["with"], ["as"],
                    ["by"], ["at"], ["be"], ["this"], ["are"], ["from"], ["or"], ["have"]
                ]

                co[other, count(sent_id)] :=
                    *edge_sent_word[sent_id, $w, _],
                    *edge_sent_word[sent_id, other, _],
                    other != $w,
                    not stop[other]

                ?[other, freq] := co[other, freq], *node_word[other, _, _]
                :order -freq
                :limit $lim
                "#,
                params,
                ScriptMutability::Immutable,
            )
            .map_err(|e| anyhow!("Realtime 共現查詢失敗: {:?}", e))?;

        Ok(res
            .rows
            .into_iter()
            .filter_map(|r| Some((r[0].get_str()?.to_string(), r[1].get_int()?)))
            .collect())
    }

    /// 圖論演算法：找出兩個單字之間透過語意關聯或造句共現的最短路徑（已排除停用詞短路）
    #[instrument(skip(self))]
    pub fn find_shortest_path(&self, start_word: &str, goal_word: &str) -> Result<Vec<String>> {
        let mut params = BTreeMap::new();
        params.insert("start".into(), DataValue::from(start_word));
        params.insert("goal".into(), DataValue::from(goal_word));

        let script = r#"
            stop[w] <- [
                ["the"], ["of"], ["and"], ["to"], ["is"], ["in"], ["a"], ["an"],
                ["that"], ["was"], ["it"], ["for"], ["on"], ["with"], ["as"],
                ["by"], ["at"], ["be"], ["this"], ["are"], ["from"], ["or"], ["have"]
            ]

            graph_edge[a, b] := *edge_sense_rel[sid, _, b, _], *edge_has_sense[a, _, sid]
            graph_edge[a, b] :=
                *edge_sent_word[sid, a, _],
                *edge_sent_word[sid, b, _],
                a != b,
                not stop[a],
                not stop[b]

            ?[start, goal, path] <~ ShortestPathBFS(graph_edge[a, b], [$start], [$goal])
        "#;

        let res = self
            .db
            .run_script(script, params, ScriptMutability::Immutable)
            .map_err(|e| anyhow!("最短路徑演算法執行失敗: {:?}", e))?;

        if let Some(row) = res.rows.first() {
            if let Some(list) = row[2].get_slice() {
                let path = list
                    .iter()
                    .filter_map(|v| v.get_str().map(String::from))
                    .collect();
                return Ok(path);
            }
        }

        Ok(vec![])
    }
}

impl DictGraph {
    /// Look up example sentences by indexed token. Return original text so
    /// repeated words and punctuation survive the importer's edge deduplication.
    pub fn sentence_contexts(
        &self,
        words: &[String],
    ) -> Result<Vec<dict_protocol::SentenceContext>> {
        anyhow::ensure!(
            words.len() <= 32 && words.iter().all(|w| !w.is_empty() && w.len() <= 64),
            "單次最多 32 個單字，每個最多 64 bytes"
        );
        let mut out = Vec::new();
        let lookup = "?[id] := *edge_sent_word:by_word[$w,id,_] :limit 64";
        let mut batch = Vec::new();
        for word in words {
            let key = word.to_ascii_lowercase();
            let params = [("w".into(), DataValue::from(key.as_str()))].into();
            let ids = self
                .db
                .run_script(lookup, params, ScriptMutability::Immutable)
                .map_err(|e| anyhow!("反向查詢失敗: {e:?}"))?;
            for row in ids.rows {
                batch.push(DataValue::List(vec![word.as_str().into(), row[0].clone()]));
            }
        }
        if batch.is_empty() {
            return Ok(out);
        }
        let script = r#"wanted[w,id] <- $rows
                ?[w,t] := wanted[w,id], *node_sentence[id,t,_, "example"], length(t) <= 110"#;
        let params = [("rows".into(), DataValue::List(batch))].into();
        let rows = self
            .db
            .run_script(script, params, ScriptMutability::Immutable)
            .map_err(|e| anyhow!("例句查詢失敗: {e:?}"))?;
        for row in rows.rows {
            if let (Some(word), Some(text)) = (row[0].get_str(), row[1].get_str()) {
                out.push(dict_protocol::SentenceContext {
                    word: word.to_owned(),
                    text: text.to_owned(),
                    is_sense: false,
                });
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod context_tests {
    use super::*;
    use crate::{SenseNode, SentenceNode};

    #[test]
    fn reads_original_english_contexts_by_token() -> Result<()> {
        let graph = DictGraph::open_memory()?;
        let mut b = graph.batch();
        b.create_sentence_node(SentenceNode {
            id: 1,
            text: "A book is a book.".into(),
            translation: None,
            ex_type: "example".into(),
        });
        b.connect_sentence_word(1, "book", 1);
        for (id, lang) in [(2, "en"), (3, "zh")] {
            b.create_sense_node(SenseNode {
                id,
                def_lang: lang.into(),
                pos: "noun".into(),
                gloss: "A book for children".into(),
                source: "test".into(),
            });
            b.connect_sense_word(id, "book", 1);
        }
        b.flush()?;
        let rows = graph.sentence_contexts(&["Book".into(), "missing".into()])?;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].text, "A book is a book.");
        assert!(!rows[0].is_sense);
        assert!(graph.sentence_contexts(&vec!["word".into(); 33]).is_err());
        Ok(())
    }
}
