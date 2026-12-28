use dict_protocol::{SentenceTokenNode, WordCard};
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
    Crossword,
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
    #[serde(default)]
    pub dict_pos: Vec<String>,
    #[serde(default)]
    pub senses: Vec<SavedSense>,
    #[serde(default)]
    pub note: Option<String>,
    pub tags: Vec<String>,
    pub added_day: u32,
    pub next_review_day: u32,
    pub interval_days: u32,
    // None identifies an existing SM-2 schedule. Stage zero means unpractised.
    #[serde(default)]
    pub fib_stage: Option<u32>,
    pub ease_percent: u16,
    #[serde(default)]
    pub review_days: std::collections::BTreeSet<u32>,
    pub review_count: u32,
    #[serde(default)]
    pub lapse_count: u32,
}

// Index zero is due immediately. Keep the two one-day stages distinct.
pub const FIB_DAYS: [u32; 16] = [0, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55, 89, 144, 233, 377, 610];
const MAX_STAGE: u32 = FIB_DAYS.len() as u32 - 1;

impl VocabItem {
    pub fn stage(&self) -> u32 {
        self.fib_stage
            .unwrap_or_else(|| {
                if self.interval_days == 0 {
                    0
                } else if self.interval_days == 1 {
                    1
                } else {
                    self.review_count
                }
            })
            .min(MAX_STAGE)
    }

    // Shorten long legacy waits without treating the earlier deadline as a missed review.
    pub fn due_day(&self) -> u32 {
        if self.fib_stage.is_none()
            && self.interval_days > 0
            && self.stage() > 0
            && let Some(last) = self.last_review_day()
        {
            return self
                .next_review_day
                .min(last.saturating_add(FIB_DAYS[self.stage() as usize]));
        }
        self.next_review_day
    }

    fn promoted_stage(&self) -> u32 {
        (self.stage() + 1).min(MAX_STAGE)
    }

    // Inclusive deadline. Only whole days count toward the grace period.
    pub fn grace_until(&self) -> u32 {
        let grace_days = FIB_DAYS[self.promoted_stage() as usize] / 3;
        self.next_review_day.saturating_add(grace_days)
    }

    pub fn next_step(&self, today: u32) -> (u32, u32) {
        let stage = if today <= self.grace_until() {
            self.promoted_stage()
        } else {
            self.stage().saturating_sub(1).max(1)
        };
        (stage, FIB_DAYS[stage as usize])
    }

    pub fn last_review_day(&self) -> Option<u32> {
        if self.review_count > 0 && self.interval_days > 0 {
            self.next_review_day.checked_sub(self.interval_days)
        } else {
            self.review_days.last().copied()
        }
    }

    // Older decks stored only the next due day and interval.
    fn remember_last_review(&mut self) {
        if let Some(day) = self.last_review_day() {
            self.review_days.insert(day);
        }
    }

    pub fn complete_review(&mut self, today: u32) -> bool {
        if self.due_day() > today {
            return false;
        }
        self.remember_last_review();
        self.review_days.insert(today);
        let (stage, next_interval) = self.next_step(today);
        self.fib_stage = Some(stage);
        self.review_count = self.review_count.saturating_add(1);
        self.interval_days = next_interval;
        self.next_review_day = today.saturating_add(next_interval);
        true
    }

    pub fn reset_schedule(&mut self, today: u32) {
        self.remember_last_review();
        self.next_review_day = today;
        self.fib_stage = Some(0);
        self.interval_days = 0;
        self.ease_percent = 250;
        self.lapse_count = 0;
    }
}

pub fn review_date(day: u32) -> String {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(day as f64 * 86_400_000.0));
    format!(
        "{:04}-{:02}-{:02}",
        date.get_utc_full_year(),
        date.get_utc_month() + 1,
        date.get_utc_date()
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum DeckFilter {
    #[default]
    DueToday,
    Reviewed,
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
    OpenQuickTag(String),
    DismissToast,
    ShowReviews(String),
    ResetSchedule(String),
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
pub struct VocabToast {
    pub id: u64,
    pub word: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VocabPopup {
    QuickTag(String),
    Reviews(String),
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

/// 將 :pos/<slug>（或舊格式詞性字串）轉成精簡顯示縮寫
pub fn format_pos_label(raw: &str) -> String {
    let key = raw
        .trim()
        .trim_start_matches(':')
        .trim_start_matches("pos/")
        .trim_end_matches('.')
        .to_lowercase();
    match key.as_str() {
        "" | "-" => "-".to_string(),
        "noun" | "n" => "n.".to_string(),
        "verb" | "v" => "v.".to_string(),
        "adjective" | "adj" => "adj.".to_string(),
        "adverb" | "adv" => "adv.".to_string(),
        "preposition" | "prep" => "prep.".to_string(),
        "conjunction" | "conj" => "conj.".to_string(),
        "pronoun" | "pron" => "pron.".to_string(),
        "interjection" | "int" | "interj" => "interj.".to_string(),
        other => other.replace('-', " "),
    }
}
