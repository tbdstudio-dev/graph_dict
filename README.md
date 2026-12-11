# Dictionary Engine (Rust Workspace)

這是一個使用 Rust 開發的離線英文字典資料匯入與查詢引擎專案，透過解析結構化的 Wiktionary JSONL 資料，提供高效的詞彙建庫與檢索功能。

## 專案架構

本專案採用 Rust Workspace 架構，包含以下兩個主要 Crate：

* **`crates/dict_importer`**：負責讀取與解析外部字典資料（JSONL 格式），並將詞彙、詞性、釋義、音標（IPA）、詞源等欄位轉換並寫入本地資料庫或索引檔。
* **`crates/dict_core`**：核心查詢與批次處理引擎（包含 `engine`、`query`、`batch`、`models` 與 `phonetics` 等模組），並附帶 CLI 範例程式（`examples/cli.rs`）供測試單字查詢。

## 資料來源

本專案支援匯入由 [Kaikki.org](https://kaikki.org/dictionary/English/index.html) 透過 `wiktextract` 從英文維基詞典（English Wiktionary）提取的機器可讀結構化資料：

* **English Dictionary JSONL**：[kaikki.org-dictionary-English.jsonl](https://kaikki.org/dictionary/English/kaikki.org-dictionary-English.jsonl)（約 3.2 GB，包含詞性、釋義、音標、詞源、同義詞與多語言翻譯等完整 JSON 欄位）

### 下載資料

你可以使用 `curl` 或 `wget` 直接將資料集下載至本地資料夾：

```bash
curl -L -o kaikki.org-dictionary-English.jsonl https://kaikki.org/dictionary/English/kaikki.org-dictionary-English.jsonl
```

> **提示**：由於完整檔案體積較大，開發或測試階段可先使用 `head -n 1000 data/kaikki.org-dictionary-English.jsonl > data/sample.jsonl` 擷取部分詞條進行測試。

## 快速開始

### 1. 編譯專案

在專案根目錄執行以下命令編譯整個 Workspace：

```bash
cargo build --release
```

### 2. 匯入字典資料 (`dict_importer`)

使用 `dict_importer` 將下載的 JSONL 檔案匯入至本地儲存：

```bash
cargo run --release -p dict_importer -- --input data/kaikki.org-dictionary-English.jsonl
```

### 3. 執行查詢範例 (`dict_core`)

透過 `dict_core` 內建的 CLI 範例程式測試查詢功能：

```bash
cargo run --release -p dict_core --example cli
```

## 授權與資料版權

* 字典語料資料源自 [Wiktionary](https://wiktionary.org) 並由 [Kaikki.org](https://kaikki.org/) 整理釋出，遵循 [CC BY-SA](https://creativecommons.org) 授權條款。
