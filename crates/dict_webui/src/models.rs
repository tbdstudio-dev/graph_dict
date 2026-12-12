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
}

#[derive(Debug, Clone)]
pub enum DictAction {
    SearchWord(String),
    HoverWord(Option<String>),
}

#[derive(Debug, Clone)]
pub enum DeckAction {
    ToggleWord(String),
    StartTagging(String),
    CancelTagging,
    AddTag { word: String, tag: String },
    RemoveTag { word: String, tag: String },
    SetFilter(DeckFilter),
    StartPractice,
    BackToList,
}
