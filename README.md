# Lexical Graph & Dictionary Engine

這是一個使用 Rust 開發的高效能英文字典與詞彙關聯圖譜引擎。專案採用 **Client-Server 架構**，後端負責解析龐大的 Wiktionary 語料並建立詞彙關聯網絡（同義詞、反義詞、詞源演變、上下位詞等），為前端 **GUI 與互動式圖譜（Graph）視覺化**提供低延遲的 API 服務。

## 專案架構

本專案採用 Rust Workspace 模組化設計，目前包含以下核心 Crates（未來將擴充 API Server 與 GUI Client）：

* **`crates/dict_importer`**：資料匯入與前處理工具。負責解析 Kaikki.org 的 JSONL 語料，提取詞彙定義、音標（IPA）、詞源樹（Etymology）以及語義關聯（Synonyms, Antonyms, Hypernyms 等）並寫入儲存層。
* **`crates/dict_core`**：核心檢索與圖譜查詢引擎。提供單字查詢、批次處理與詞彙節點關聯走訪（Graph Traversal）等底層邏輯，內附 `examples/cli.rs` 供開發階段快速驗證引擎輸出。
* **`server` / `client` *(規劃中)***：提供 REST / GraphQL / WebSocket API 服務端，以及支援互動式節點探索的 GUI 圖譜客戶端。

## 資料來源

本專案支援匯入由 [Kaikki.org](https://kaikki.org) 透過 `wiktextract` 從英文維基詞典（English Wiktionary）提取的結構化資料：

* **English Dictionary JSONL**：[kaikki.org-dictionary-English.jsonl](https://kaikki.org)（約 3.2 GB，包含完整的詞源樹與語義關聯欄位，非常適合建構詞彙圖譜）

### 下載資料

```bash
curl -L -o kaikki.org-dictionary-English.jsonl https://kaikki.org
```

> **提示**：開發或測試圖譜結構時，建議先擷取部分資料進行快速驗證：
> ```bash
> head -n 1000 kaikki.org-dictionary-English.jsonl > sample.jsonl
> ```

## 快速開始

### 1. 編譯專案

```bash
cargo build --release
```

### 2. 匯入字典與關聯資料 (`dict_importer`)

```bash
cargo run --release -p dict_importer -- --input kaikki.org-dictionary-English.jsonl
```

### 3. 驗證核心引擎查詢 (`dict_core`)

```bash
cargo run --release -p dict_core --example cli
```

## 授權與資料版權

* 字典與詞源關聯資料源自 [Wiktionary](https://wiktionary.org) 並由 [Kaikki.org](https://kaikki.org) 整理釋出，遵循 [CC BY-SA](https://creativecommons.org) 授權條款。
