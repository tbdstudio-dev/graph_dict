use serde::{Deserialize, Serialize};

/// 單字節點（Node）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordNode {
    pub text: String,
    pub ipa_us: Option<String>,
    pub ipa_uk: Option<String>,
}

/// 詞義節點（Node）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SenseNode {
    pub id: i64,
    pub def_lang: String,
    pub pos: String,
    pub gloss: String,
    pub source: String,
}

/// 造句節點（Node）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentenceNode {
    pub id: i64,
    pub text: String,
    pub translation: Option<String>,
    pub ex_type: String, // "example" 或 "quotation"
}

/// 語意關聯邊類型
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

/// 造句詳情（底層無損保留句中每個實詞的所有解釋清單，由 UI 決定折疊或展開）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExampleDetail {
    pub text: String,
    /// 句子中各實詞的順序對照：(index, 單字, 該單字的所有解釋清單)
    pub word_glosses: Vec<(i64, String, Vec<String>)>,
}

/// 查詢結果：完整單字圖譜卡片（供 CLI 與 GPUI 直接渲染）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordCard {
    pub word: String,
    pub ipa_us: Option<String>,
    pub kk_us: Option<String>,
    pub ipa_uk: Option<String>,
    pub senses: Vec<SenseDetail>,
    pub co_occurring_words: Vec<(String, i64)>, // (共現單字, 共享造句次數)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SenseDetail {
    pub pos: String,
    pub lang_code: String,
    pub gloss: String,
    pub examples: Vec<ExampleDetail>,
    pub relations: Vec<(String, String)>, // (關係類型如 synonym, 目標單字)
}
