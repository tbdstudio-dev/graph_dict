//! Shared RPC wire types. Postcard encodes field and variant order positionally.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentenceContext {
    pub word: String,
    pub text: String,
    pub is_sense: bool,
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
    GetSentenceContexts {
        words: Vec<String>,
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
    Contexts(Vec<SentenceContext>),
}

pub fn encode(message: &impl Serialize) -> postcard::Result<Vec<u8>> {
    postcard::to_allocvec(message)
}

pub fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> postcard::Result<T> {
    postcard::from_bytes(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_wire_format() {
        use ApiRequest::*;
        let cases: &[(ApiRequest, &[u8])] = &[
            (
                GetWordCard {
                    word: "a".into(),
                    include_thesaurus: true,
                },
                &[0, 1, b'a', 1],
            ),
            (ExpandSentence { sent_id: 42 }, &[1, 84]),
            (ExpandSense { sense_id: 3 }, &[2, 6]),
            (
                FindShortestPath {
                    from: "a".into(),
                    to: "b".into(),
                },
                &[3, 1, b'a', 1, b'b'],
            ),
        ];
        for (req, bytes) in cases {
            assert_eq!(encode(req).unwrap(), *bytes);
            decode::<ApiRequest>(bytes).unwrap();
        }
    }

    #[test]
    fn response_wire_format() {
        let cases: &[(ApiResponse, &[u8])] = &[
            (ApiResponse::WordCard(None), &[0, 0]),
            (ApiResponse::Tokens(vec![]), &[1, 0]),
            (
                ApiResponse::ShortestPath {
                    from: "a".into(),
                    to: "b".into(),
                    path: vec![],
                },
                &[2, 1, b'a', 1, b'b', 0],
            ),
            (ApiResponse::Error("x".into()), &[3, 1, b'x']),
        ];
        for (resp, bytes) in cases {
            assert_eq!(encode(resp).unwrap(), *bytes);
            decode::<ApiResponse>(bytes).unwrap();
        }
    }
}
