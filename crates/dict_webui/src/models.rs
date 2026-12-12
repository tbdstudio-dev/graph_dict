use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, Default)]
pub struct WordCardData {
    pub word: String,
    pub ipa_us: Option<String>,
    pub kk_us: Option<String>,
    pub ipa_uk: Option<String>,
    #[serde(default)]
    pub senses: Vec<SenseData>,
    #[serde(default)]
    pub co_occurring_words: Vec<(String, i64)>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SenseData {
    pub pos: String,
    #[serde(default)]
    pub lang_code: String,
    pub gloss: String,
    #[serde(default)]
    pub examples: Vec<ExampleData>,
    #[serde(default)]
    pub relations: Vec<(String, String)>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ExampleData {
    pub text: String,
    #[serde(default)]
    pub translation: Option<String>,
    #[serde(default)]
    pub word_glosses: Vec<(usize, String, Vec<String>)>,
}

#[derive(Clone)]
pub enum PeekState {
    Loading(String),      // 300ms 到期先顯示「查詢中...」
    Loaded(WordCardData), // 查到資料
    NotFound(String),     // 資料庫無此詞條（也顯示提示卡）
}
