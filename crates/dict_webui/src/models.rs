use dict_server::{SentenceTokenNode, WordCard};
use serde::{Deserialize, Serialize};

#[derive(Clone)]
pub enum PeekState {
    Loading(String),
    Loaded(WordCard),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DeckSortColumn {
    #[default]
    NextReview,
    Word,
    Pos,
    AddedDay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckEditField {
    Tag,
    CustomMeaning,
    Note,
}

#[derive(Debug, Clone)]
pub struct DeckState {
    pub sub_mode: DeckSubMode,
    pub filter: DeckFilter,
    pub sort_col: DeckSortColumn,
    pub sort_asc: bool,
    pub tagging_word: Option<String>,
    pub editing_field: Option<DeckEditField>,
}

impl Default for DeckState {
    fn default() -> Self {
        Self {
            sub_mode: DeckSubMode::List,
            filter: DeckFilter::DueToday,
            sort_col: DeckSortColumn::NextReview,
            sort_asc: true,
            tagging_word: None,
            editing_field: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VocabItem {
    pub word: String,
    #[serde(default)]
    pub phonetic: String,
    /// 按不同詞性各保留一筆代表釋義，格式為 `(詞性, 釋義)`，例如 `[("v.", "放棄"), ("n.", "放任")]`
    #[serde(default)]
    pub pos_senses: Vec<(String, String)>,
    #[serde(default)]
    pub custom_meaning: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    pub tags: Vec<String>,
    pub added_day: u32,
    pub next_review_day: u32,
    pub interval_days: u32,
    pub ease_percent: u16,
    pub review_count: u32,
    #[serde(default)]
    pub lapse_count: u32,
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
    ResetGraphDb,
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
    QuickAddFromHistory(String),
    RequestRemoveWord(String),
    ConfirmRemoveWord(String),
    ClosePopup,
    StartTagging(String),
    StartEditField {
        word: String,
        field: DeckEditField,
    },
    CancelTagging,
    AddTag {
        word: String,
        tag: String,
    },
    RemoveTag {
        word: String,
        tag: String,
    },
    SetFilter(DeckFilter),
    ToggleSort(DeckSortColumn),
    OpenSensePicker {
        word: String,
        pos: String,
    },
    SelectPosSense {
        word: String,
        pos: String,
        gloss: String,
    },
    LoadMockDemo,
    StartPractice,
    BackToList,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VocabPopup {
    QuickTag(String),
    ConfirmRemove(String),
    SensePicker {
        word: String,
        pos: String,
        candidates: Vec<(String, String)>,
        is_loading: bool,
    },
}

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
