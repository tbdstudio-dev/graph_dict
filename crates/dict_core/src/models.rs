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

pub use dict_protocol::{ExampleDetail, SenseDetail, SentenceTokenNode, WordCard};
