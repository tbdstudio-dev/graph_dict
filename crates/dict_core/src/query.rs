use crate::engine::DictGraph;
use crate::models::{ExampleDetail, SenseDetail, WordCard};
use crate::phonetics::ipa_to_kk;
use anyhow::{Result, anyhow};
use cozo::{DataValue, ScriptMutability};
use std::collections::{BTreeMap, HashMap};

impl DictGraph {
    /// 極速查詢單字的完整圖譜卡片（毫秒級秒開，無損回傳造句逐詞完整釋義清單）
    pub fn get_word_card(
        &self,
        target_word: &str,
        include_thesaurus: bool,
    ) -> Result<Option<WordCard>> {
        let mut params = BTreeMap::new();
        params.insert("w".into(), DataValue::from(target_word));
        params.insert("inc_thes".into(), DataValue::Bool(include_thesaurus));

        // 1. 查詢單字節點基本資訊（音標與 KK 轉換）
        let word_res = self
            .db
            .run_script(
                "?[ipa_us, ipa_uk] := *node_word[$w, ipa_us, ipa_uk]",
                params.clone(),
                ScriptMutability::Immutable,
            )
            .map_err(|e| anyhow!("查詢 word 失敗: {:?}", e))?;

        let Some(first_row) = word_res.rows.first() else {
            return Ok(None);
        };

        let ipa_us = first_row[0].get_str().map(String::from);
        let kk_us = ipa_us.as_deref().map(ipa_to_kk);
        let ipa_uk = first_row[1].get_str().map(String::from);

        // 2. 一次性撈出所有詞義 (Word -> Sense)
        let sense_res = self
            .db
            .run_script(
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
            .map_err(|e| anyhow!("查詢 sense 失敗: {:?}", e))?;

        // 3a. 一次性撈出所有詞義的造句 (Sense -> Sentence)
        let ex_res = self
            .db
            .run_script(
                r#"
                ?[sid, sent_id, text] :=
                    *edge_has_sense[$w, _, sid],
                    *edge_has_example[sid, sent_id],
                    *node_sentence[sent_id, text, _, "example"]
                "#,
                params.clone(),
                ScriptMutability::Immutable,
            )
            .map_err(|e| anyhow!("批次查詢 example 失敗: {:?}", e))?;

        // 3a-2. 一次性批次撈出造句裡每個位置單字的「所有解釋（含語言代碼 lang）」
        let ex_words_res = self
            .db
            .run_script(
                r#"
                target_sents[sent_id] :=
                    *edge_has_sense[$w, _, sid],
                    *edge_has_example[sid, sent_id]

                ?[sent_id, idx, ew, lang, t_sid, t_gloss] :=
                    target_sents[sent_id],
                    *edge_sent_word[sent_id, ew, idx],
                    *edge_has_sense[ew, lang, t_sid],
                    *node_sense[t_sid, _, _, t_gloss, _]
                :order sent_id, idx, t_sid
                "#,
                params.clone(),
                ScriptMutability::Immutable,
            )
            .map_err(|e| anyhow!("批次查詢造句單字解釋失敗: {:?}", e))?;

        // 按 (sent_id, idx, word) 分組收集所有解釋，並把中文翻譯優先插在 [0]
        let mut temp_gloss_map: BTreeMap<(i64, i64, String), Vec<String>> = BTreeMap::new();
        for r in ex_words_res.rows {
            if let (Some(sent_id), Some(idx), Some(ew), Some(lang), Some(t_gloss)) = (
                r[0].get_int(),
                r[1].get_int(),
                r[2].get_str(),
                r[3].get_str(),
                r[5].get_str(),
            ) {
                let list = temp_gloss_map
                    .entry((sent_id, idx, ew.to_string()))
                    .or_default();
                let gloss_str = t_gloss.trim().to_string();
                if !gloss_str.is_empty() && !list.contains(&gloss_str) {
                    // 判斷是否為中文翻譯（lang 為 zh 家族，或解釋內含中文字元）
                    let is_zh = lang.starts_with("zh")
                        || gloss_str
                            .chars()
                            .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));

                    if is_zh {
                        list.insert(0, gloss_str); // 👈 中文翻譯直接插到 glosses[0]
                    } else {
                        list.push(gloss_str);
                    }
                }
            }
        }

        let mut sent_gloss_map: HashMap<i64, Vec<(i64, String, Vec<String>)>> = HashMap::new();
        for ((sent_id, idx, ew), glosses) in temp_gloss_map {
            sent_gloss_map
                .entry(sent_id)
                .or_default()
                .push((idx, ew, glosses));
        }

        let mut examples_map: HashMap<i64, Vec<ExampleDetail>> = HashMap::new();
        for r in ex_res.rows {
            if let (Some(sid), Some(sent_id), Some(text)) =
                (r[0].get_int(), r[1].get_int(), r[2].get_str())
            {
                let entry = examples_map.entry(sid).or_default();
                if entry.len() < 3 {
                    entry.push(ExampleDetail {
                        text: text.to_string(),
                        word_glosses: sent_gloss_map.remove(&sent_id).unwrap_or_default(),
                    });
                }
            }
        }

        // 3b. 一次性批次撈出所有詞義的關聯詞 (Sense -> TargetWord)
        // 3b. 雙向撈出同義詞 (synonyms) 與反義詞 (antonyms)
        let rel_res = self
            .db
            .run_script(
                r#"
                # 1. 正向關聯：本單字的某個詞義直接連向 dst
                out_rels[sid, rel, dst] :=
                    *edge_has_sense[$w, _, sid],
                    *edge_sense_rel[sid, rel, dst, _],
                    rel == "synonyms" or rel == "antonyms",
                    *node_word[dst, _, _]

                # 2. 反向關聯：別的單字把本單字 $w 設為同義/反義詞
                in_rels[first_sid, rel, src_word] :=
                    *edge_sense_rel[other_sid, rel, $w, _],
                    rel == "synonyms" or rel == "antonyms",
                    *edge_has_sense[src_word, _, other_sid],
                    src_word != $w,
                    first_sid = min(sid : *edge_has_sense[$w, _, sid])

                ?[sid, rel, target] := out_rels[sid, rel, target]
                ?[sid, rel, target] := in_rels[sid, rel, target]
                "#,
                params,
                ScriptMutability::Immutable,
            )
            .map_err(|e| anyhow!("批次查詢同義/反義關聯失敗: {:?}", e))?;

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

        // 組裝所有詞義卡片
        let mut senses = Vec::with_capacity(sense_res.rows.len());
        for row in sense_res.rows {
            let sid = row[0].get_int().unwrap_or(0);
            senses.push(SenseDetail {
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

    /// 按需即時計算單字的「造句共現鄰居」（已過濾常見虛詞雜訊，供 GPUI 圖譜畫布按需呼叫）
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

    /// 圖論演算法：找出兩個單字之間透過語意關聯或造句共現的最短路徑
    pub fn find_shortest_path(&self, start_word: &str, goal_word: &str) -> Result<Vec<String>> {
        let mut params = BTreeMap::new();
        params.insert("start".into(), DataValue::from(start_word));
        params.insert("goal".into(), DataValue::from(goal_word));

        let script = r#"
            graph_edge[a, b] := *edge_sense_rel[sid, _, b, _], *edge_has_sense[a, _, sid]
            graph_edge[a, b] := *edge_sent_word[sid, a, _], *edge_sent_word[sid, b, _], a != b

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
