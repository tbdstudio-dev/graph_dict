use dict_server::{ApiRequest, ApiResponse};
use dict_server::{ExampleDetail, SenseDetail, SentenceTokenNode, WordCard};
use gloo_net::http::Request;

const RPC_URL: &str = "http://127.0.0.1:8000/api/rpc";

/// 統一透過 Postcard 二進位通道呼叫單一 RPC 端點
async fn call_rpc(req: ApiRequest) -> Result<ApiResponse, String> {
    let bytes = postcard::to_allocvec(&req).map_err(|e| format!("Postcard 序列化失敗：{}", e))?;

    let resp = Request::post(RPC_URL)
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

    postcard::from_bytes::<ApiResponse>(&resp_bytes)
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
