use anyhow::Result;
use dict_core::{DictGraph, SenseNode, SentenceNode, WordNode, WordRelation};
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
    file_path: &str,
    def_lang: &str,
    sense_id_counter: &mut i64,
    sent_id_counter: &mut i64,
    stop_words: &HashSet<&str>,
    max_entries: Option<usize>,
) -> Result<()> {
    if !Path::new(file_path).exists() {
        println!("⚠️ 找不到檔案 {}，跳過匯入。", file_path);
        return Ok(());
    }

    let start = Instant::now();
    println!("🚀 開始匯入 [{}] (語言標記: {})...", file_path, def_lang);

    let file = File::open(file_path)?;
    let reader = BufReader::new(file);
    let mut batch = graph.batch();
    let mut count = 0;

    for line in reader.lines() {
        let line = line?;
        let Ok(entry) = serde_json::from_str::<KaikkiEntry>(&line) else {
            continue;
        };

        if let Some(ref lc) = entry.lang_code {
            if lc != "en" {
                continue;
            }
        }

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
            let sid = *sense_id_counter;
            let gloss_text = sense.clean_gloss();
            *sense_id_counter += 1;

            batch.create_sense_node(SenseNode {
                id: sid,
                def_lang: def_lang.to_string(),
                pos: pos.clone(),
                gloss: sense.clean_gloss(),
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
                    let ex_id = *sent_id_counter;
                    *sent_id_counter += 1;
                    let ex_type = ex.example_type.clone().unwrap_or_else(|| "example".into());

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
            let sid = *sense_id_counter;
            *sense_id_counter += 1;

            let combined_zh = zh_words.join("、");
            batch.create_sense_node(SenseNode {
                id: sid,
                def_lang: "zh".to_string(),
                pos: pos.clone(),
                gloss: combined_zh,
                source: "wiktionary-zh-trans".to_string(),
            });
            batch.connect_word_sense(&entry.word, "zh", sid);
        }

        count += 1;
        if count % 5000 == 0 {
            batch.flush()?;
            println!(
                "[{}] 已處理 {} 筆... 耗時: {:?}",
                def_lang,
                count,
                start.elapsed()
            );
        }

        if let Some(limit) = max_entries
            && count >= limit
        {
            println!("🛑 已達設定上限 ({} 筆)，提早結束匯入！", limit);
            break;
        }
    }

    batch.flush()?;
    println!(
        "✅ [{}] 匯入完成！共 {} 筆，耗時: {:?}",
        def_lang,
        count,
        start.elapsed()
    );
    Ok(())
}

fn main() -> Result<()> {
    let max_entries: Option<usize> = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse::<usize>().ok());

    println!(
        "🚀 啟動匯入（上限: {:?} 筆）➔ dictionary_graph.db",
        max_entries
    );

    let graph = DictGraph::open_sqlite("dictionary_graph.db")?;

    let stop_words: HashSet<&str> = STOP_WORDS.iter().copied().collect();
    let mut sense_id: i64 = 1;
    let mut sent_id: i64 = 1;

    import_kaikki_file(
        &graph,
        "kaikki.org-dictionary-English.jsonl",
        "en",
        &mut sense_id,
        &mut sent_id,
        &stop_words,
        max_entries,
    )?;

    Ok(())
}
