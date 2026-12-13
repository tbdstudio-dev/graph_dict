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

/// 造句詳情（主查詢只回傳 sent_id 與純文本，不再預先解析逐詞解釋）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExampleDetail {
    pub sent_id: i64,
    pub text: String,
}

/// 畫布點擊句子節點後，按需展開的單字節點詳情
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentenceTokenNode {
    pub index: i64,
    pub word: String,
    pub glosses: Vec<String>, // 中文翻譯優先排在 [0]
}

/// 查詢結果：完整單字圖譜卡片（供 CLI 與 GPUI 秒開渲染）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordCard {
    pub word: String,
    pub ipa_us: Option<String>,
    pub kk_us: Option<String>,
    pub ipa_uk: Option<String>,
    pub senses: Vec<SenseDetail>,
    pub co_occurring_words: Vec<(String, i64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SenseDetail {
    pub sense_id: i64, // 👈 順便帶出 sense_id，方便畫布直接建立 (Word)->(Sense)->(Sentence) 拓撲
    pub pos: String,
    pub lang_code: String,
    pub gloss: String,
    pub examples: Vec<ExampleDetail>,
    pub relations: Vec<(String, String)>,
}
