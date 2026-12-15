/*
===============================================================================
  Lexical Graph — Minigraf 個人圖譜 Schema (Pure Hub Node & Lazy Query Model)
===============================================================================

1. 核心實體與集合樞紐節點 (Nodes)
-------------------------------------------------------------------------------
  :profile/self           使用者根節點
  :rel/<word>             使用者與單字的關係中介節點 (Reified Relation)
  :word/<word>            單字本體節點（快取字典音標與唯讀詞性邊）
  :sense/<sense_id>       單條核心解釋節點（保存使用者編輯後的詞性邊與釋義）
  :pos/<slug>             詞性無屬性樞紐節點（Pure Hub Node，全庫共用）
  :sm2/<word>             SM-2 間隔重複排程狀態節點
  :deck                   單字本集合無屬性樞紐節點
  :history                查詢歷史集合無屬性樞紐節點
  :tag/<slug>             自訂標籤節點（多對多分類樞紐）

2. 關係邊 (Edges) — 建立 = transact / 切斷 = retract
-------------------------------------------------------------------------------
  [:profile/self :own            :rel/<word>]        擁有該單字互動關係
  [:rel/<word>   :rel/word       :word/<word>]       指向單字本體
  [:rel/<word>   :rel/sense      :sense/<sense_id>]  掛載使用者核心解釋
  [:word/<word>  :has-pos        :pos/<slug>]        字典唯讀詞性總覽（可多筆）
  [:sense/<id>   :has-pos        :pos/<slug>]        該條釋義目前選定的詞性
  [:word/<word>  :remember       :sm2/<word>]        指向 SM-2 記憶狀態
  [:rel/<word>   :in             :deck]              加入單字本（retract 即移出）
  [:rel/<word>   :displayed      :history]           顯示於歷史側邊欄（retract 即隱藏）
  [:rel/<word>   :tagged         :tag/<slug>]        貼上標籤（retract 即移除標籤）

3. 節點屬性 (Attributes)
-------------------------------------------------------------------------------
  [標籤顯示名稱 :tag/<slug>]
    [:tag/<slug>       :tag/text             "<原始標籤名稱>"]

  [單字本體 :word/<word>]
    [:word/<word>      :word/text            "<lowercase_word>"]
    [:word/<word>      :word/phonetic        "<ipa_phonetic>"]

  [核心解釋 :sense/<sense_id>]
    [:sense/<sense_id> :sense/id             "<sense_id>"]
    [:sense/<sense_id> :sense/gloss          "<gloss>"]
    [:sense/<sense_id> :sense/added-at       <unix_timestamp_ms>]

  [關係與統計 :rel/<word>]
    [:rel/<word>       :rel/text             "<lowercase_word>"]
    [:rel/<word>       :rel/lookup-count     <u32>]
    [:rel/<word>       :rel/last-lookup      <unix_timestamp_secs>]
    [:rel/<word>       :rel/note             "<string>"]            (Option)
    [:rel/<word>       :rel/encountered-sense    <sense_id: i64>]   (可多筆)
    [:rel/<word>       :rel/encountered-sentence <sent_id: i64>]    (可多筆)

  [SM-2 記憶排程 :sm2/<word>]
    [:sm2/<word>       :sm2/text             "<lowercase_word>"]
    [:sm2/<word>       :sm2/added-day        <u32>]
    [:sm2/<word>       :sm2/next-day         <u32>]
    [:sm2/<word>       :sm2/interval         <u32>]
    [:sm2/<word>       :sm2/ease             <u16>]                 (預設 250 = 2.50)
    [:sm2/<word>       :sm2/reviews          <u32>]
    [:sm2/<word>       :sm2/lapses           <u32>]

4. 寫入與按需查詢規則 (Minigraf & Lazy Query Constraints)
-------------------------------------------------------------------------------
  - 單次 db.execute() 僅接受單一頂層 S-expression（避免 PRS-077 錯誤）。
  - 修改既有單值屬性或集合成員時，必須先發送 (retract [...]) 再發送 (transact [...])。
  - 可選屬性與集合歸屬採用 Rust Option<T> 思維：不存在即為 None / false，不寫入空字串或 false。
  - 刪除釋義或切換詞性時，僅斷開 :has-pos 邊，無屬性樞紐 :pos/<slug> 不需額外維護。
  - 禁止全庫掃描：各視圖透過 Datalog Pattern Match（如 [?rel :displayed :history]、
    [?rel :in :deck]）按需向 LocalDbClient 查詢所需切片。
===============================================================================
*/

use crate::models::VocabItem;

/// 單字、標籤或詞性字串轉安全 Datalog Keyword 識別字
pub(super) fn sanitize_ident(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch == ' ' {
            out.push('-');
        } else if !ch.is_ascii() {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        "unknown".to_string()
    } else {
        out
    }
}

pub(super) fn escape_datalog_str(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "")
}

/// 詞性轉 :pos/<slug>（先去掉尾端句點，避免 "v." 與 "verb" 裂成不同格式）
pub(super) fn pos_slug(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('.').to_lowercase();
    if trimmed.is_empty() || trimmed == "-" {
        return None;
    }
    let normalized = match trimmed.as_str() {
        "n" => "noun",
        "v" | "vt" | "vi" => "verb",
        "adj" | "a" => "adjective",
        "adv" => "adverb",
        "prep" => "preposition",
        "conj" => "conjunction",
        "pron" => "pronoun",
        "int" | "interj" => "interjection",
        other => other,
    };
    Some(sanitize_ident(normalized))
}

pub(super) fn encode_lookup(
    clean: &str,
    prev_count: u32,
    new_count: u32,
    prev_ts: Option<u64>,
    timestamp_secs: u64,
) -> Vec<String> {
    let id = sanitize_ident(clean);
    let esc = escape_datalog_str(clean);

    let mut commands = Vec::new();
    if prev_count > 0 {
        commands.push(format!(
            "(retract [[:rel/{id} :rel/lookup-count {prev_count}]])"
        ));
    }
    if let Some(old_ts) = prev_ts {
        commands.push(format!("(retract [[:rel/{id} :rel/last-lookup {old_ts}]])"));
    }

    let adds = [
        format!("[:profile/self :own :rel/{id}]"),
        format!(r#"[:rel/{id} :rel/text "{esc}"]"#),
        format!("[:rel/{id} :rel/word :word/{id}]"),
        format!(r#"[:word/{id} :word/text "{esc}"]"#),
        format!("[:rel/{id} :rel/lookup-count {new_count}]"),
        format!("[:rel/{id} :rel/last-lookup {timestamp_secs}]"),
        format!("[:rel/{id} :displayed :history]"),
    ];
    commands.push(format!("(transact [{}])", adds.join(" ")));
    commands
}

pub(super) fn encode_hide_history(clean_words: &[String]) -> Vec<String> {
    let retracts: Vec<String> = clean_words
        .iter()
        .map(|w| {
            let id = sanitize_ident(w);
            format!("[:rel/{id} :displayed :history]")
        })
        .collect();
    if retracts.is_empty() {
        Vec::new()
    } else {
        vec![format!("(retract [{}])", retracts.join(" "))]
    }
}

pub(super) fn encode_encounter(clean: &str, target_id: i64, is_sense: bool) -> Vec<String> {
    let id = sanitize_ident(clean);
    let esc = escape_datalog_str(clean);
    let attr = if is_sense {
        ":rel/encountered-sense"
    } else {
        ":rel/encountered-sentence"
    };

    vec![format!(
        r#"(transact [[:profile/self :own :rel/{id}] [:rel/{id} :rel/text "{esc}"] [:rel/{id} :rel/word :word/{id}] [:word/{id} :word/text "{esc}"] [:rel/{id} {attr} {target_id}]])"#
    )]
}

pub(super) fn encode_vocab_upsert(
    clean: &str,
    prev: Option<&VocabItem>,
    item: &VocabItem,
) -> Vec<String> {
    let id = sanitize_ident(clean);
    let esc_word = escape_datalog_str(clean);

    let mut retracts: Vec<String> = Vec::new();
    let mut adds: Vec<String> = vec![
        format!("[:profile/self :own :rel/{id}]"),
        format!(r#"[:rel/{id} :rel/text "{esc_word}"]"#),
        format!("[:rel/{id} :rel/word :word/{id}]"),
        format!(r#"[:word/{id} :word/text "{esc_word}"]"#),
        format!("[:word/{id} :remember :sm2/{id}]"),
        format!(r#"[:sm2/{id} :sm2/text "{esc_word}"]"#),
        format!("[:rel/{id} :in :deck]"),
    ];

    // 1. 音標
    if prev.map(|p| &p.phonetic) != Some(&item.phonetic) {
        if let Some(p) = prev
            && !p.phonetic.is_empty()
        {
            retracts.push(format!(
                r#"[:word/{id} :word/phonetic "{}"]"#,
                escape_datalog_str(&p.phonetic)
            ));
        }
        if !item.phonetic.is_empty() {
            adds.push(format!(
                r#"[:word/{id} :word/phonetic "{}"]"#,
                escape_datalog_str(&item.phonetic)
            ));
        }
    }

    // 1b. 字典唯讀詞性邊：[:word/<id> :has-pos :pos/<slug>]
    for pos in &item.dict_pos {
        if let Some(slug) = pos_slug(pos) {
            let already = prev.is_some_and(|pv| {
                pv.dict_pos
                    .iter()
                    .any(|old| pos_slug(old).as_deref() == Some(slug.as_str()))
            });
            if !already {
                let edge = format!("[:word/{id} :has-pos :pos/{slug}]");
                if !adds.contains(&edge) {
                    adds.push(edge);
                }
            }
        }
    }

    // 2. 有序核心解釋節點差集：[:rel/<id> :rel/sense :sense/<sense_id>]
    if let Some(p) = prev {
        for old_s in &p.senses {
            match item.senses.iter().find(|s| s.id == old_s.id) {
                None => {
                    let sid = sanitize_ident(&old_s.id);
                    retracts.push(format!("[:rel/{id} :rel/sense :sense/{sid}]"));
                    retracts.push(format!(
                        r#"[:sense/{sid} :sense/id "{}"]"#,
                        escape_datalog_str(&old_s.id)
                    ));
                    if let Some(old_slug) = pos_slug(&old_s.pos) {
                        retracts.push(format!("[:sense/{sid} :has-pos :pos/{old_slug}]"));
                    }
                    retracts.push(format!(
                        r#"[:sense/{sid} :sense/gloss "{}"]"#,
                        escape_datalog_str(&old_s.gloss)
                    ));
                    retracts.push(format!("[:sense/{sid} :sense/added-at {}]", old_s.added_at));
                }
                Some(new_s) if new_s != old_s => {
                    let sid = sanitize_ident(&old_s.id);
                    let old_slug = pos_slug(&old_s.pos);
                    let new_slug = pos_slug(&new_s.pos);
                    if old_slug != new_slug {
                        if let Some(s) = old_slug {
                            retracts.push(format!("[:sense/{sid} :has-pos :pos/{s}]"));
                        }
                        if let Some(s) = new_slug {
                            adds.push(format!("[:sense/{sid} :has-pos :pos/{s}]"));
                        }
                    }
                    if old_s.gloss != new_s.gloss {
                        retracts.push(format!(
                            r#"[:sense/{sid} :sense/gloss "{}"]"#,
                            escape_datalog_str(&old_s.gloss)
                        ));
                        adds.push(format!(
                            r#"[:sense/{sid} :sense/gloss "{}"]"#,
                            escape_datalog_str(&new_s.gloss)
                        ));
                    }
                }
                _ => {}
            }
        }
    }

    for new_s in &item.senses {
        let is_new = prev.is_none_or(|p| !p.senses.iter().any(|s| s.id == new_s.id));
        if is_new {
            let sid = sanitize_ident(&new_s.id);
            adds.push(format!("[:rel/{id} :rel/sense :sense/{sid}]"));
            adds.push(format!(
                r#"[:sense/{sid} :sense/id "{}"]"#,
                escape_datalog_str(&new_s.id)
            ));
            if let Some(slug) = pos_slug(&new_s.pos) {
                adds.push(format!("[:sense/{sid} :has-pos :pos/{slug}]"));
            }
            adds.push(format!(
                r#"[:sense/{sid} :sense/gloss "{}"]"#,
                escape_datalog_str(&new_s.gloss)
            ));
            adds.push(format!("[:sense/{sid} :sense/added-at {}]", new_s.added_at));
        }
    }

    // 3. 個人助記筆記
    if prev.and_then(|p| p.note.as_ref()) != item.note.as_ref() {
        if let Some(old_n) = prev.and_then(|p| p.note.as_ref())
            && !old_n.is_empty()
        {
            retracts.push(format!(
                r#"[:rel/{id} :rel/note "{}"]"#,
                escape_datalog_str(old_n)
            ));
        }
        if let Some(new_n) = &item.note
            && !new_n.is_empty()
        {
            adds.push(format!(
                r#"[:rel/{id} :rel/note "{}"]"#,
                escape_datalog_str(new_n)
            ));
        }
    }

    // 4. 標籤差集（以 :tag/<id> 節點建邊／斷邊）
    if let Some(p) = prev {
        for old_tag in &p.tags {
            if !item.tags.contains(old_tag) && !old_tag.is_empty() {
                let tag_id = sanitize_ident(old_tag);
                retracts.push(format!("[:rel/{id} :tagged :tag/{tag_id}]"));
            }
        }
    }
    for new_tag in &item.tags {
        let already_has = prev.is_some_and(|p| p.tags.contains(new_tag));
        if !already_has && !new_tag.is_empty() {
            let tag_id = sanitize_ident(new_tag);
            let esc_tag = escape_datalog_str(new_tag);
            adds.push(format!(r#"[:tag/{tag_id} :tag/text "{esc_tag}"]"#));
            adds.push(format!("[:rel/{id} :tagged :tag/{tag_id}]"));
        }
    }

    // 5. SM-2 間隔重複排程屬性
    macro_rules! sync_sm2_field {
        ($field:ident, $attr:literal) => {
            if prev.map(|p| p.$field) != Some(item.$field) {
                if let Some(p) = prev {
                    retracts.push(format!("[:sm2/{id} {} {}]", $attr, p.$field));
                }
                adds.push(format!("[:sm2/{id} {} {}]", $attr, item.$field));
            }
        };
    }
    sync_sm2_field!(added_day, ":sm2/added-day");
    sync_sm2_field!(next_review_day, ":sm2/next-day");
    sync_sm2_field!(interval_days, ":sm2/interval");
    sync_sm2_field!(ease_percent, ":sm2/ease");
    sync_sm2_field!(review_count, ":sm2/reviews");
    sync_sm2_field!(lapse_count, ":sm2/lapses");
    let mut commands = Vec::new();
    if !retracts.is_empty() {
        commands.push(format!("(retract [{}])", retracts.join(" ")));
    }
    if !adds.is_empty() {
        commands.push(format!("(transact [{}])", adds.join(" ")));
    }
    commands
}
pub(super) fn encode_vocab_remove(clean: &str) -> Vec<String> {
    let id = sanitize_ident(clean);
    vec![format!("(retract [[:rel/{id} :in :deck]])")]
}
