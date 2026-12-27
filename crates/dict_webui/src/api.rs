use dict_protocol::{ApiRequest, ApiResponse};
use dict_protocol::{SentenceTokenNode, WordCard};
use gloo_net::http::Request;

const DEFAULT_RPC_PATH: &str = "/api/rpc";
const API_BASE_URL: &str = match option_env!("DICT_API_BASE_URL") {
    Some(v) => v,
    None => "",
};

fn build_rpc_url(api_base_url: &str) -> String {
    let trimmed = api_base_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        DEFAULT_RPC_PATH.to_string()
    } else if trimmed.ends_with(DEFAULT_RPC_PATH) {
        trimmed.to_string()
    } else {
        format!("{trimmed}{DEFAULT_RPC_PATH}")
    }
}

/// 統一透過 Postcard 二進位通道呼叫單一 RPC 端點
async fn call_rpc(req: ApiRequest) -> Result<ApiResponse, String> {
    let rpc_url = build_rpc_url(API_BASE_URL);
    let bytes = dict_protocol::encode(&req).map_err(|e| format!("Postcard 序列化失敗：{}", e))?;

    let resp = Request::post(&rpc_url)
        .header("Content-Type", "application/octet-stream")
        .body(bytes)
        .map_err(|e| format!("建立請求失敗：{}", e))?
        .send()
        .await
        .map_err(|e| format!("連線失敗：{}", e))?;

    if !resp.ok() {
        return Err(format!("伺服器錯誤（狀態碼 {}）", resp.status()));
    }

    let resp_bytes = resp
        .binary()
        .await
        .map_err(|e| format!("讀取二進位回應失敗：{}", e))?;

    dict_protocol::decode::<ApiResponse>(&resp_bytes)
        .map_err(|e| format!("Postcard 解析失敗：{}", e))
}

pub async fn fetch_sentence_tokens(sent_id: i64) -> Result<Vec<SentenceTokenNode>, String> {
    match call_rpc(ApiRequest::ExpandSentence { sent_id }).await? {
        ApiResponse::Tokens(tokens) => Ok(tokens),
        ApiResponse::Error(err) => Err(err),
        _ => Err("非預期的 RPC 回應型別".into()),
    }
}

pub async fn fetch_sense_tokens(sense_id: i64) -> Result<Vec<SentenceTokenNode>, String> {
    match call_rpc(ApiRequest::ExpandSense { sense_id }).await? {
        ApiResponse::Tokens(tokens) => Ok(tokens),
        ApiResponse::Error(err) => Err(err),
        _ => Err("非預期的 RPC 回應型別".into()),
    }
}

pub async fn fetch_word(word: &str) -> Result<WordCard, String> {
    match call_rpc(ApiRequest::GetWordCard {
        word: word.to_string(),
        include_thesaurus: false,
    })
    .await?
    {
        ApiResponse::WordCard(Some(card)) => Ok(card),
        ApiResponse::WordCard(None) => Err(format!("資料庫中找不到單字「{}」", word)),
        ApiResponse::Error(err) => Err(err),
        _ => Err("非預期的 RPC 回應型別".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_rpc_url_handles_common_formats() {
        assert_eq!(build_rpc_url(""), "/api/rpc");
        assert_eq!(build_rpc_url("   "), "/api/rpc");
        assert_eq!(
            build_rpc_url("http://127.0.0.1:8000"),
            "http://127.0.0.1:8000/api/rpc"
        );
        assert_eq!(
            build_rpc_url("https://api.example.com/"),
            "https://api.example.com/api/rpc"
        );
        assert_eq!(
            build_rpc_url("https://api.example.com/api/rpc"),
            "https://api.example.com/api/rpc"
        );
        assert_eq!(
            build_rpc_url("https://example.com/dict/"),
            "https://example.com/dict/api/rpc"
        );
    }
}

pub async fn fetch_contexts(
    words: Vec<String>,
) -> Result<Vec<dict_protocol::SentenceContext>, String> {
    match call_rpc(ApiRequest::GetSentenceContexts { words }).await? {
        ApiResponse::Contexts(rows) => Ok(rows),
        ApiResponse::Error(err) => Err(err),
        _ => Err("未取得填句語料，請確認後端已更新".into()),
    }
}
