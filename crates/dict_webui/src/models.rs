use gpui::SharedString;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExampleDetail {
    pub text: String,
    #[serde(default)]
    pub word_glosses: Vec<(i64, String, Vec<String>)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SenseDetail {
    pub lang_code: String,
    pub pos: String,
    pub gloss: String,
    #[serde(default)]
    pub examples: Vec<ExampleDetail>,
    #[serde(default)]
    pub relations: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordCardData {
    pub word: String,
    pub ipa_us: Option<String>,
    pub kk_us: Option<String>,
    pub ipa_uk: Option<String>,
    pub senses: Vec<SenseDetail>,
    #[serde(default)]
    pub co_occurring_words: Vec<(String, i64)>,
}

#[derive(Clone)]
pub enum PeekState {
    Loading(String),
    Loaded(WordCardData),
    NotFound(String),
}

/// 頂部主導航分頁
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppTab {
    #[default]
    Dictionary, // 🔍 詞典探索
    Decks, // 📚 我的單字本
}

/// 單字本分頁下的右側子畫面
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DeckSubMode {
    #[default]
    List, // 單字進度列表
    Practice, // 拼寫與發音練習
}

/// 統一 UI 事件通道（依功能域分組）
#[derive(Debug, Clone)]
pub enum UiAction {
    SwitchTab(AppTab),
    InspectWordInDict(String), // 跨模組跳轉：從單字本跳回詞典看圖譜
    Dict(DictAction),
    Deck(DeckAction),
}

#[derive(Debug, Clone)]
pub enum DictAction {
    SearchWord(String),
    HoverWord(Option<String>),
}

#[derive(Debug, Clone)]
pub enum DeckAction {
    SelectDeck(String),
    StartCreate,
    CancelCreate,
    ToggleHistory(SharedString),
    PackSelected,
    StartPractice,
    BackToList,
    RemoveWord(String),
}

/// 一本單字本的結構
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VocabDeck {
    pub id: String,
    pub name: String,
    pub words: Vec<String>,
}

/// 單一單字的長期記憶進度
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VocabProgress {
    pub word: String,
    pub interval_days: u64,
    pub ease_percent: u64,
    pub last_reviewed_ts: u64,
    pub next_review_ts: u64,
}
