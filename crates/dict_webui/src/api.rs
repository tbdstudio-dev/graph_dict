use crate::models::WordCardData;
use gloo_net::http::Request;

const API_BASE: &str = "http://127.0.0.1:8000";

pub async fn fetch_word(word: &str) -> Result<WordCardData, String> {
    let url = format!("{}/api/word/{}", API_BASE, word);

    let resp = Request::get(&url)
        .send()
        .await
        .map_err(|e| format!("連線失敗：{}", e))?;

    if resp.status() == 404 {
        return Err(format!("資料庫中找不到單字「{}」", word));
    }

    if !resp.ok() {
        return Err(format!("伺服器錯誤（狀態碼 {}）", resp.status()));
    }

    resp.json::<WordCardData>()
        .await
        .map_err(|e| format!("資料解析失敗：{}", e))
}
