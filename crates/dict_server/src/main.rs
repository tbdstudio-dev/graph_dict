use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::post,
};
use dict_core::{DictGraph, models::WordCard}; // 若 WordCard 直接在 dict_core 根模組則寫 dict_core::WordCard
use dict_server::{ApiRequest, ApiResponse};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};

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
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any)
        .max_age(std::time::Duration::from_secs(86400));
    let app = Router::new()
        .route("/api/rpc", post(handle_rpc))
        .layer(CorsLayer::permissive())
        .layer(cors)
        .with_state(graph);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8000").await?;
    println!("🚀 Dict Server 啟動於 http://127.0.0.1:8000");
    axum::serve(listener, app).await?;
    Ok(())
}
async fn handle_rpc(State(graph): State<Arc<DictGraph>>, body: Bytes) -> impl IntoResponse {
    // 1. 解碼
    let Ok(req) = postcard::from_bytes::<ApiRequest>(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            postcard::to_allocvec(&ApiResponse::Error("Bad Request".into())).unwrap(),
        );
    };

    // 2. 交給純處理函式（在背景執行緒執行）
    let resp = tokio::task::spawn_blocking(move || dispatch_rpc(&graph, req))
        .await
        .unwrap_or_else(|e| ApiResponse::Error(e.to_string()));

    // 3. 編碼回傳
    (
        StatusCode::OK,
        postcard::to_allocvec(&resp).unwrap_or_default(),
    )
}

// 👇 你說的就是這個純函式：丟進 request，match 回覆 response！
fn dispatch_rpc(graph: &DictGraph, req: ApiRequest) -> ApiResponse {
    match req {
        ApiRequest::GetWordCard {
            word,
            include_thesaurus,
        } => match graph.get_word_card(word.trim(), include_thesaurus) {
            Ok(card) => ApiResponse::WordCard(card),
            Err(e) => ApiResponse::Error(e.to_string()),
        },
        ApiRequest::ExpandSentence { sent_id } => match graph.expand_sentence_words(sent_id) {
            Ok(tokens) => ApiResponse::Tokens(tokens),
            Err(e) => ApiResponse::Error(e.to_string()),
        },
        ApiRequest::ExpandSense { sense_id } => match graph.expand_sense_words(sense_id) {
            Ok(tokens) => ApiResponse::Tokens(tokens),
            Err(e) => ApiResponse::Error(e.to_string()),
        },
        ApiRequest::FindShortestPath { from, to } => {
            match graph.find_shortest_path(from.trim(), to.trim()) {
                Ok(path) => ApiResponse::ShortestPath { from, to, path },
                Err(e) => ApiResponse::Error(e.to_string()),
            }
        }
    }
}
