# Lexical Graph & Dictionary Engine

這是一個使用 Rust 開發的高效能英文字典與詞彙關聯圖譜引擎。專案採用 **Client-Server 架構**，後端負責解析龐大的 Wiktionary 語料並建立詞彙關聯網絡（同義詞、反義詞、詞源演變、上下位詞等），為前端 **GUI 與互動式圖譜（Graph）視覺化**提供低延遲的 API 服務。

## 專案架構

本專案採用 Rust Workspace 模組化設計，目前包含以下五個 Crates：

* **`crates/dict_importer`**：資料匯入與前處理工具。負責解析 Kaikki.org 的 JSONL 語料，提取詞彙定義、音標（IPA）、詞源樹（Etymology）以及語義關聯（Synonyms, Antonyms, Hypernyms 等）並寫入儲存層。
* **`crates/dict_core`**：核心檢索與圖譜查詢引擎。提供單字查詢、批次處理與詞彙節點關聯走訪（Graph Traversal）等底層邏輯，內附 `examples/cli.rs` 供開發階段快速驗證引擎輸出。
* **`crates/dict_protocol`**：共用 RPC 請求、回應、字典資料型別與 Postcard 編解碼。欄位和列舉順序會影響二進位格式。
* **`crates/dict_server`**：透過 Axum 提供 `POST /api/rpc`，將請求交給 `dict_core`。
* **`crates/dict_webui`**：使用 GPUI 和 WebAssembly 呈現字典、圖譜與單字卡，透過 `dict_protocol` 與後端通訊。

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
cargo run --release -p dict_importer
```

第一次匯入會建立 `dictionary_graph.db`。如果檔案已存在，上述指令會停止，避免覆寫。

更新時先停止 Server 和其他使用字典的程式，將**完整新版英文語料**放在專案根目錄的 `kaikki.org-dictionary-English.jsonl`，再執行一次以下指令。請勿同時執行多個匯入程序。

```bash
cargo run --release -p dict_importer -- --rebuild
```

重建會使用同一磁碟上的暫存目錄，請預留一份舊庫和一份新庫的空間。成功後，上一版留在 `dictionary_graph.db.bak`，下次重建會覆寫這份備份。重新啟動 Server 即可使用新庫。

- 新庫只包含這次語料的內容。只提供新增資料會移除其他詞條。
- 單字、語言、詞性、釋義和來源相同時沿用詞義 ID。同一詞義下，例句文字與類型相同時沿用例句 ID。修改釋義或刪除後再加回會取得新 ID。
- JSONL 解析失敗或沒有英文資料時會中止。若檔案在完整行之間截斷，程式無法自動辨識，請先確認語料完整。
- 限筆測試可用 `cargo run --release -p dict_importer -- 1000`，只寫入 `dictionary_graph_sample.db`。要重建樣本可在筆數後加上 `--rebuild`。

### 3. 驗證核心引擎查詢 (`dict_core`)

```bash
cargo run --release -p dict_core --example cli
```

## 授權與資料版權

* 字典與詞源關聯資料源自 [Wiktionary](https://wiktionary.org) 並由 [Kaikki.org](https://kaikki.org) 整理釋出，遵循 [CC BY-SA](https://creativecommons.org) 授權條款。
