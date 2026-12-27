mod ids;
use anyhow::{Context, Result, ensure};
use cozo::{DataValue, DbInstance};
use dict_core::{DictGraph, SenseNode, SentenceNode, WordNode, WordRelation};
use ids::Registry;
use serde::Deserialize;
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::time::Instant;
use zhconv::{Variant, zhconv};

const STOP_WORDS: &[&str] = &[];

#[derive(Debug, Deserialize)]
struct Translation {
    code: Option<String>,
    lang: Option<String>,
    word: Option<String>,
}

#[derive(Debug, Deserialize)]
struct KaikkiEntry {
    word: String,
    lang_code: Option<String>,
    pos: Option<String>,
    source: Option<String>,
    #[serde(default)]
    sounds: Vec<Sound>,
    #[serde(default)]
    senses: Vec<Sense>,
    #[serde(default)]
    translations: Vec<Translation>,
}

#[derive(Debug, Deserialize)]
struct Sound {
    ipa: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Sense {
    #[serde(default)]
    raw_glosses: Vec<String>,
    #[serde(default)]
    glosses: Vec<String>,
    #[serde(default)]
    examples: Vec<Example>,
    #[serde(default)]
    synonyms: Vec<RelWord>,
    #[serde(default)]
    antonyms: Vec<RelWord>,
    #[serde(default)]
    hypernyms: Vec<RelWord>,
    #[serde(default)]
    meronyms: Vec<RelWord>,
    #[serde(default)]
    related: Vec<RelWord>,
    #[serde(default)]
    translations: Vec<Translation>,
}

impl Sense {
    /// 萃取保留括號語氣提示、且無冗長重複前綴的乾淨定義
    pub fn clean_gloss(&self) -> String {
        let list = if !self.raw_glosses.is_empty() {
            &self.raw_glosses
        } else {
            &self.glosses
        };

        if list.len() <= 1 {
            return list.first().cloned().unwrap_or_default();
        }

        let mut parts: Vec<&str> = list[..list.len() - 1]
            .iter()
            .map(String::as_str)
            .filter(|s| s.starts_with('(') && s.ends_with(')'))
            .collect();

        if let Some(last) = list.last() {
            parts.push(last.as_str());
        }

        parts.join(" ")
    }
}

#[derive(Debug, Deserialize)]
struct Example {
    text: Option<String>,
    #[serde(rename = "type")]
    example_type: Option<String>,
    translation: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RelWord {
    word: String,
}

/// 共用輔助函式：將英文句子或英文詞義解釋斷詞並建立星狀邊（支援 Sentence 與 Sense）
fn connect_text_tokens(
    text: &str,
    stop_words: &HashSet<&str>,
    mut on_connect: impl FnMut(&str, i64),
) {
    let mut seen_tokens = HashSet::new();
    for (idx, raw_tok) in text
        .split(|c: char| !c.is_alphabetic() && c != '-' && c != '\'' && c != '’')
        .enumerate()
    {
        let cleaned = raw_tok
            .replace('’', "'")
            .trim_matches(|c| c == '-' || c == '\'')
            .to_string();

        let lower = cleaned.to_lowercase();

        // 放寬為 len >= 1，讓 "a"、"I" 等單字母核心詞彙也能完整進入圖譜
        if !cleaned.is_empty() && !stop_words.contains(lower.as_str()) {
            if cleaned == "I" || cleaned.starts_with("I'") {
                if seen_tokens.insert(cleaned.clone()) {
                    on_connect(&cleaned, idx as i64);
                }
            } else {
                if seen_tokens.insert(lower.clone()) {
                    on_connect(&lower, idx as i64);
                }
                if cleaned != lower && seen_tokens.insert(cleaned.clone()) {
                    on_connect(&cleaned, idx as i64);
                }
            }
        }
    }
}

fn import_kaikki_file(
    graph: &DictGraph,
    file_path: &Path,
    def_lang: &str,
    old: Option<&DbInstance>,
    stop_words: &HashSet<&str>,
    max_entries: Option<usize>,
) -> Result<()> {
    let mut ids = Registry::open(old)?;
    let start = Instant::now();
    let mut lines = BufReader::new(File::open(file_path)?).lines().enumerate();
    let mut batch = graph.batch();
    let mut count = 0;
    loop {
        let mut entries = Vec::new();
        let remaining = max_entries.unwrap_or(usize::MAX) - count;
        while entries.len() < remaining.min(5000) {
            let Some((i, line)) = lines.next() else { break };
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let entry: KaikkiEntry = serde_json::from_str(&line)
                .with_context(|| format!("JSONL 第 {} 行解析失敗", i + 1))?;
            if entry.lang_code.as_deref().is_none_or(|lc| lc == "en") {
                entries.push(entry);
            }
        }
        if entries.is_empty() {
            break;
        }
        if let Some(db) = old {
            let words = DataValue::List(
                entries
                    .iter()
                    .map(|e| DataValue::List(vec![e.word.as_str().into()]))
                    .collect(),
            );
            ids.preload(db, words)?;
        }
        count += entries.len();
        append_entries(entries, &mut batch, &mut ids, def_lang, stop_words)?;
        batch.flush()?;
        println!("已處理 {count} 筆，耗時 {:?}", start.elapsed());
    }
    ensure!(count > 0, "找不到可匯入的英文資料");
    ids.save(graph.inner_db())?;
    Ok(())
}

fn append_entries(
    entries: Vec<KaikkiEntry>,
    batch: &mut dict_core::GraphBatch<'_>,
    ids: &mut Registry,
    def_lang: &str,
    stop_words: &HashSet<&str>,
) -> Result<()> {
    for entry in entries {
        // 1. 抽取美式與英式 IPA
        let mut ipa_us = None;
        let mut ipa_uk = None;
        for s in &entry.sounds {
            if let Some(ref ipa) = s.ipa {
                if s.tags.iter().any(|t| t == "US" || t == "General-American") && ipa_us.is_none() {
                    ipa_us = Some(ipa.clone());
                } else if s
                    .tags
                    .iter()
                    .any(|t| t == "UK" || t == "Received-Pronunciation")
                    && ipa_uk.is_none()
                {
                    ipa_uk = Some(ipa.clone());
                }
            }
        }

        // 2. 建立單字節點
        batch.create_word_node(WordNode {
            text: entry.word.clone(),
            ipa_us,
            ipa_uk,
        });

        let pos = entry.pos.unwrap_or_else(|| "unknown".into());
        let source = entry.source.unwrap_or_else(|| "wiktionary".into());

        // 3. 建立英文詞義節點與連線（使用 &entry.senses 保留所有權給後續翻譯萃取）
        for sense in &entry.senses {
            let gloss_text = sense.clean_gloss();
            let sid = ids.senses.take(vec![
                entry.word.as_str().into(),
                def_lang.into(),
                pos.as_str().into(),
                gloss_text.as_str().into(),
                source.as_str().into(),
            ])?;

            batch.create_sense_node(SenseNode {
                id: sid,
                def_lang: def_lang.to_string(),
                pos: pos.clone(),
                gloss: gloss_text.clone(),
                source: source.clone(),
            });
            batch.connect_word_sense(&entry.word, def_lang, sid);

            // 👇 新增：為英文詞義解釋建立星狀單字邊 (Sense) -[:CONTAINS_WORD]-> (Word)
            if def_lang == "en" && !gloss_text.is_empty() {
                connect_text_tokens(&gloss_text, stop_words, |tok, idx| {
                    batch.connect_sense_word(sid, tok, idx);
                });
            }

            // 4. 建立造句節點與雙向橋樑邊
            for ex in &sense.examples {
                if let Some(ref text) = ex.text {
                    let ex_type = ex.example_type.clone().unwrap_or_else(|| "example".into());

                    let ex_id = ids.sentences.take(vec![
                        sid.into(),
                        text.as_str().into(),
                        ex_type.as_str().into(),
                    ])?;
                    batch.create_sentence_node(SentenceNode {
                        id: ex_id,
                        text: text.clone(),
                        translation: ex.translation.clone(),
                        ex_type: ex_type.clone(),
                    });
                    batch.connect_sense_sentence(sid, ex_id);

                    if ex_type == "example" {
                        let mut seen_tokens = HashSet::new();
                        for (idx, raw_tok) in text
                            .split(|c: char| {
                                !c.is_alphabetic() && c != '-' && c != '\'' && c != '’'
                            })
                            .enumerate()
                        {
                            let cleaned = raw_tok
                                .replace('’', "'")
                                .trim_matches(|c| c == '-' || c == '\'')
                                .to_string();

                            let lower = cleaned.to_lowercase();

                            if (cleaned.len() >= 2 || cleaned == "I")
                                && !stop_words.contains(lower.as_str())
                            {
                                // 👇 如果是 "I" 或 "I'" 開頭的縮寫（如 I'm, I'll），只連大寫原形，直接 pass 小寫！
                                if cleaned == "I" || cleaned.starts_with("I'") {
                                    if seen_tokens.insert(cleaned.clone()) {
                                        batch.connect_sentence_word(ex_id, &cleaned, idx as i64);
                                    }
                                } else {
                                    // 一般單字：優先連小寫；若本身含大寫（如專有名詞 English），也額外連原大小寫
                                    if seen_tokens.insert(lower.clone()) {
                                        batch.connect_sentence_word(ex_id, &lower, idx as i64);
                                    }
                                    if cleaned != lower && seen_tokens.insert(cleaned.clone()) {
                                        batch.connect_sentence_word(ex_id, &cleaned, idx as i64);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 5. 建立詞義關聯邊（同義、反義、上位、組成、相關詞）
            let relations = [
                (WordRelation::Synonym, &sense.synonyms),
                (WordRelation::Antonym, &sense.antonyms),
                (WordRelation::Hypernym, &sense.hypernyms),
                (WordRelation::Meronym, &sense.meronyms),
                (WordRelation::Related, &sense.related),
            ];
            for (rel_type, list) in relations {
                for target in list {
                    for clean_target in target
                        .word
                        .split('/')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        batch.connect_sense_relation(sid, rel_type, clean_target, &source);
                    }
                }
            }
        }

        // 6. 萃取 Chinese Mandarin / cmn / zh 中文翻譯並建立 "zh" 詞義節點
        let mut zh_words: Vec<String> = Vec::new();
        let all_translations = entry
            .translations
            .iter()
            .chain(entry.senses.iter().flat_map(|s| s.translations.iter()));

        for tr in all_translations {
            let is_zh_code = tr
                .code
                .as_deref()
                .map(|c| matches!(c, "zh" | "cmn" | "zh-tw" | "zh-hant" | "zh-cn"))
                .unwrap_or(false);

            let is_zh_lang = tr
                .lang
                .as_deref()
                .map(|l| l.contains("Chinese") || l.contains("Mandarin"))
                .unwrap_or(false);

            if is_zh_code || is_zh_lang {
                if let Some(ref w) = tr.word {
                    let trimmed = w.trim();
                    if !trimmed.is_empty() {
                        let clean_w = zhconv(trimmed, Variant::ZhTW);
                        if !zh_words.contains(&clean_w) {
                            zh_words.push(clean_w);
                        }
                    }
                }
            }
        }

        if !zh_words.is_empty() {
            let combined_zh = zh_words.join("、");
            let sid = ids.senses.take(vec![
                entry.word.as_str().into(),
                "zh".into(),
                pos.as_str().into(),
                combined_zh.as_str().into(),
                "wiktionary-zh-trans".into(),
            ])?;
            batch.create_sense_node(SenseNode {
                id: sid,
                def_lang: "zh".to_string(),
                pos: pos.clone(),
                gloss: combined_zh,
                source: "wiktionary-zh-trans".to_string(),
            });
            batch.connect_word_sense(&entry.word, "zh", sid);
        }
    }
    Ok(())
}

fn build(input: &Path, output: &Path, limit: Option<usize>, rebuild: bool) -> Result<()> {
    let dir = output.parent().context("缺少輸出目錄")?;
    let exists = output.try_exists()?;
    ensure!(
        !exists || rebuild,
        "{} 已存在，請停用 Server 後加 --rebuild 重建",
        output.display()
    );
    let staging = tempfile::tempdir_in(dir)?;
    let next = staging.path().join("next.db");
    let previous = staging.path().join("previous.db");
    let old = if exists {
        for suffix in ["-wal", "-journal", "-shm"] {
            ensure!(
                !Path::new(&format!("{}{suffix}", output.display())).try_exists()?,
                "請先關閉資料庫並完成 SQLite 復原"
            );
        }
        std::fs::copy(output, &previous)?;
        Some(
            DbInstance::new(
                "sqlite",
                previous.to_str().context("路徑無效")?,
                Default::default(),
            )
            .map_err(|e| anyhow::anyhow!("{e:?}"))?,
        )
    } else {
        None
    };
    let graph = DictGraph::open_sqlite(next.to_str().context("路徑無效")?)?;
    import_kaikki_file(
        &graph,
        input,
        "en",
        old.as_ref(),
        &STOP_WORDS.iter().copied().collect(),
        limit,
    )?;
    drop(graph);
    drop(old);
    if exists {
        std::fs::rename(previous, output.with_extension("db.bak"))?;
    }
    std::fs::rename(next, output)?;
    println!("已建立 {}", output.display());
    Ok(())
}

fn main() -> Result<()> {
    let mut limit = None;
    let mut rebuild = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--rebuild" => rebuild = true,
            _ => {
                ensure!(limit.is_none(), "只能指定一次筆數");
                limit = Some(
                    arg.parse::<usize>()
                        .context("用法：dict_importer [筆數] [--rebuild]")?,
                );
            }
        }
    }
    let output = if limit.is_some() {
        "dictionary_graph_sample.db"
    } else {
        "dictionary_graph.db"
    };
    build(
        Path::new("kaikki.org-dictionary-English.jsonl"),
        Path::new(output),
        limit,
        rebuild,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str =
        r#"{"word":"apple","senses":[{"glosses":["fruit"],"examples":[{"text":"An apple."}]}]}"#;
    const B: &str =
        r#"{"word":"bee","senses":[{"glosses":["insect"],"examples":[{"text":"A bee."}]}]}"#;

    #[test]
    fn rebuild_legacy_and_reordered_data() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("data");
        let db = dir.path().join("dict.db");
        let open = || DictGraph::open_sqlite(db.to_str().unwrap());
        std::fs::write(&input, A)?;
        build(&input, &db, None, false)?;
        open()?
            .inner_db()
            .run_script(
                "::remove import_counters",
                Default::default(),
                cozo::ScriptMutability::Mutable,
            )
            .unwrap();
        std::fs::write(&input, format!("{B}\n{A}"))?;
        build(&input, &db, None, true)?;
        let ids = |word| -> Result<_> {
            let card = open()?.get_word_card(word, true)?.unwrap();
            Ok((card.senses[0].sense_id, card.senses[0].examples[0].sent_id))
        };
        assert_eq!(ids("apple")?, (1, 1));
        assert_eq!(ids("bee")?, (2, 2));
        std::fs::write(&input, A)?;
        build(&input, &db, None, true)?;
        assert!(open()?.get_word_card("bee", true)?.is_none());
        std::fs::write(&input, B)?;
        build(&input, &db, None, true)?;
        assert_eq!(ids("bee")?, (3, 3));
        Ok(())
    }

    #[test]
    fn failed_rebuild_preserves_original() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("data");
        let db = dir.path().join("dict.db");
        std::fs::write(&input, A)?;
        build(&input, &db, None, false)?;
        let before = std::fs::read(&db)?;
        assert!(build(&input, &db, None, false).is_err());
        for data in ["", "{bad"] {
            std::fs::write(&input, data)?;
            assert!(build(&input, &db, None, true).is_err());
            assert_eq!(before, std::fs::read(&db)?);
        }
        Ok(())
    }
}
