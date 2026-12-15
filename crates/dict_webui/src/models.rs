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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeckEditField {
    Tag,
    Note,
    /// 編輯既有釋義（傳入 sense_id）
    EditSense(String),
    /// 新增手打自訂釋義
    NewSense,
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

/// 單字本中的一筆核心解釋（可來自字典挑選，亦可隨時手打修改或新增）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedSense {
    pub id: String,
    pub pos: String,
    pub gloss: String,
    pub added_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VocabItem {
    pub word: String,
    #[serde(default)]
    pub phonetic: String,
    /// 依 added_at 時間戳排序的核心解釋列表（第 0 筆為預設核心解釋）
    #[serde(default)]
    pub senses: Vec<SavedSense>,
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
    /// 開啟「+ 新增核心解釋」彈窗（顯示所有詞性候選與手打入口）
    OpenAddSensePicker {
        word: String,
    },
    /// 從字典挑選器加入一筆新解釋節點
    AddSense {
        word: String,
        pos: String,
        gloss: String,
    },
    /// 刪除單筆解釋節點
    RemoveSense {
        word: String,
        sense_id: String,
    },
    LoadMockDemo,
    StartPractice,
    BackToList,
    OpenSensePosPicker {
        word: String,
        sense_id: String,
    },
    SetSensePos {
        word: String,
        sense_id: String,
        pos: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VocabPopup {
    QuickTag(String),
    ConfirmRemove(String),
    SensePicker {
        word: String,
        /// `(詞性, 語言代碼, 釋義)`
        candidates: Vec<(String, String, String)>,
        is_loading: bool,
    },
    SensePosPicker {
        word: String,
        sense_id: String,
        dict_pos: Vec<String>,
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
