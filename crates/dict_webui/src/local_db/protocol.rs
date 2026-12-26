use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WorkerCommand {
    /// 支援單筆或多筆獨立的頂層 S-expression（避免 PRS-077 錯誤）
    Transact {
        commands: Vec<String>,
    },
    Query {
        request_id: u64,
        datalog: String,
    },
    Reset,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WorkerResponse {
    Ready,
    DataChanged,
    ResetDone,
    OpenError {
        message: String,
    },
    QueryResult {
        request_id: u64,
        json: String,
    },
    ExecError {
        request_id: Option<u64>,
        message: String,
    },
}
