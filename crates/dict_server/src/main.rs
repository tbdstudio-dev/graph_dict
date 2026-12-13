use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::get,
};
use dict_core::{DictGraph, models::WordCard}; // 若 WordCard 直接在 dict_core 根模組則寫 dict_core::WordCard
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tower_http::cors::CorsLayer;

#[derive(Deserialize)]
struct PathQuery {
    from: String,
    to: String,
}

#[derive(Serialize)]
struct PathResponse {
    from: String,
    to: String,
    path: Vec<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    println!("⏳ 正在開啟圖形資料庫 dictionary_graph.db ...");
    let graph = Arc::new(DictGraph::open_sqlite("dictionary_graph.db")?);

    let app = Router::new()
        // 1. 查詢單字完整圖譜卡片（音標、釋義、逐詞造句解析、語義關聯、共現星系）
        .route("/api/word/{word}", get(query_word))
        .route("/api/sentence/{sent_id}/tokens", get(get_sentence_tokens))
        .route("/api/sense/{sense_id}/tokens", get(get_sense_tokens))
        // 2. 計算兩單字間的最短語意路徑（例如 GET /api/path?from=apple&to=pie）
        .route("/api/path", get(query_shortest_path))
        .layer(CorsLayer::permissive())
        .with_state(graph);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8000").await?;
    println!("🚀 Dict Server 啟動於 http://127.0.0.1:8000");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn get_sentence_tokens(
    State(state): State<Arc<DictGraph>>,
    Path(sent_id): Path<i64>,
) -> Result<Json<Vec<dict_core::SentenceTokenNode>>, StatusCode> {
    let tokens = state
        .expand_sentence_words(sent_id)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(tokens))
}

async fn get_sense_tokens(
    State(state): State<Arc<DictGraph>>,
    Path(sense_id): Path<i64>,
) -> Result<Json<Vec<dict_core::SentenceTokenNode>>, StatusCode> {
    let tokens = state
        .expand_sense_words(sense_id)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(tokens))
}

async fn query_word(
    State(graph): State<Arc<DictGraph>>,
    Path(word): Path<String>,
) -> Result<Json<WordCard>, StatusCode> {
    let query_str = word.trim().to_string();

    // 因為 CozoDB + SQLite 查詢屬於阻塞式 I/O，使用 spawn_blocking 避免卡住 Tokio 非同步執行緒
    let result = tokio::task::spawn_blocking(move || graph.get_word_card(&query_str, false))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map_err(|e| {
            eprintln!("❌ 查詢失敗: {:?}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    match result {
        Some(card) => Ok(Json(card)),
        None => Err(StatusCode::NOT_FOUND),
    }
}

async fn query_shortest_path(
    State(graph): State<Arc<DictGraph>>,
    Query(params): Query<PathQuery>,
) -> Result<Json<PathResponse>, StatusCode> {
    let from = params.from.trim().to_string();
    let to = params.to.trim().to_string();
    let from_clone = from.clone();
    let to_clone = to.clone();

    let path =
        tokio::task::spawn_blocking(move || graph.find_shortest_path(&from_clone, &to_clone))
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .map_err(|e| {
                eprintln!("❌ 路徑計算失敗: {:?}", e);
                StatusCode::INTERNAL_SERVER_ERROR
            })?;

    Ok(Json(PathResponse { from, to, path }))
}
