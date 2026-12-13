pub use dict_core::{ExampleDetail, SenseDetail, SentenceTokenNode, WordCard};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ApiRequest {
    GetWordCard {
        word: String,
        include_thesaurus: bool,
    },
    ExpandSentence {
        sent_id: i64,
    },
    ExpandSense {
        sense_id: i64,
    },
    FindShortestPath {
        from: String,
        to: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ApiResponse {
    WordCard(Option<WordCard>),
    Tokens(Vec<SentenceTokenNode>),
    ShortestPath {
        from: String,
        to: String,
        path: Vec<String>,
    },
    Error(String),
}
