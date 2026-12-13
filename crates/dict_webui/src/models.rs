use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExampleDetail {
    pub sent_id: i64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentenceTokenNode {
    pub index: i64,
    pub word: String,
    #[serde(default)]
    pub glosses: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SenseDetail {
    #[serde(default)]
    pub sense_id: i64,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppTab {
    #[default]
    Dictionary,
    Decks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DeckSubMode {
    #[default]
    List,
    Practice,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VocabItem {
    pub word: String,
    pub tags: Vec<String>,
    pub added_day: u32,
    pub next_review_day: u32,
    pub interval_days: u32,
    pub ease_percent: u16,
    pub review_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum DeckFilter {
    #[default]
    DueToday,
    All,
    Untagged,
    Tag(String),
}

#[derive(Debug, Clone)]
pub enum UiAction {
    SwitchTab(AppTab),
    InspectWordInDict(String),
    Dict(DictAction),
    Deck(DeckAction),
    ExpandSentence { sent_id: i64, text: String },
    ExpandSense { sense_id: i64, text: String },
    SetGraphViewMode(GraphViewMode),
    CloseSentenceGraph,
}

#[derive(Debug, Clone)]
pub enum DictAction {
    SearchWord(String),
    HoverWord(Option<String>),
    RemoveHistory(String),
    ClearHistory,
}
#[derive(Debug, Clone)]
pub enum DeckAction {
    ToggleWord(String),
    QuickAddFromHistory(String), // 從歷史一鍵加入並彈出 QuickTag
    RequestRemoveWord(String),   // 請求移除（跳出 ConfirmRemove 彈窗）
    ConfirmRemoveWord(String),   // 確認移除
    ClosePopup,                  // 關閉任何彈窗
    StartTagging(String),
    CancelTagging,
    AddTag { word: String, tag: String },
    RemoveTag { word: String, tag: String },
    SetFilter(DeckFilter),
    StartPractice,
    BackToList,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VocabPopup {
    QuickTag(String),      // 剛加入單字本，浮出快速貼標籤小卡
    ConfirmRemove(String), // 點擊已加入的星號，跳出確認移出視窗
}

/// 目前正在上方畫布展開的句子星系資料
#[derive(Debug, Clone)]
pub struct ActiveSentenceGraph {
    pub sent_id: i64,
    pub text: String,
    pub tokens: Vec<SentenceTokenNode>,
    pub is_loading: bool,
    pub is_sense: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GraphViewMode {
    #[default]
    WordGraph,
    SentenceGraph,
}
