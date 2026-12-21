# Lexical Graph & Dictionary Engine

這是一個使用 Rust 開發的高效能英文字典與詞彙關聯圖譜引擎。專案採用 **Client-Server 架構**，後端負責解析龐大的 Wiktionary 語料並建立詞彙關聯網絡（同義詞、反義詞、詞源演變、上下位詞等），為前端 **GUI 與互動式圖譜（Graph）視覺化**提供低延遲的 API 服務。

## 專案架構

本專案採用 Rust Workspace 模組化設計，目前包含以下核心 Crates：

* **`crates/dict_importer`**：資料匯入與前處理工具。負責解析 Kaikki.org 的 JSONL 語料，提取詞彙定義、音標（IPA）、詞源樹（Etymology）以及語義關聯（Synonyms, Antonyms, Hypernyms 等）並寫入儲存層。
* **`crates/dict_core`**：核心檢索與圖譜查詢引擎。提供單字查詢、批次處理與詞彙節點關聯走訪（Graph Traversal）等底層邏輯，內附 `examples/cli.rs` 供開發階段快速驗證引擎輸出。
* **`crates/dict_server`**：用 Axum 提供 `POST /api/rpc`，透過 Postcard 二進位格式收送 `ApiRequest` 和 `ApiResponse`。
* **`crates/dict_webui`**：字典的 Web 前端。

## 資料來源

本專案支援匯入由 [Kaikki.org](https://kaikki.org) 透過 `wiktextract` 從英文維基詞典（English Wiktionary）提取的結構化資料：

* **English Dictionary JSONL**：[kaikki.org-dictionary-English.jsonl](https://kaikki.org)（約 3.2 GB，包含完整的詞源樹與語義關聯欄位，非常適合建構詞彙圖譜）

### 下載資料

從 [Kaikki.org](https://kaikki.org) 下載英文字典的 JSONL 資料，解壓縮後將檔案命名為 `kaikki.org-dictionary-English.jsonl`，放在專案根目錄。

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

### 3. 驗證核心引擎查詢 (`dict_core`)

```bash
cargo run --release -p dict_core --example cli
```

### 4. 啟動 API 伺服器 (`dict_server`)

已有 Cozo SQLite 字典資料庫時，可以直接從這一步開始。以下指令都在專案根目錄執行。

```bash
cargo build --release -p dict_server
./target/release/dict_server --help
./target/release/dict_server --host 127.0.0.1 --port 8000 \
  --cozo-sqlite3-db ./dictionary_graph.db
```

| 參數 | 預設值 | 說明 |
| --- | --- | --- |
| `--cozo-sqlite3-db <FILE>` | `dictionary_graph.db` | 相對路徑以啟動時的工作目錄為準 |
| `--host <HOST>` | `0.0.0.0` | 監聽位址。只供本機使用時請指定 `127.0.0.1` |
| `--port <PORT>` | `8000` | 指定 `0` 時由系統分配，實際位址會顯示在啟動訊息中 |
| `-h, --help` | — | 顯示參數說明 |
| `-V, --version` | — | 顯示版本 |

伺服器在啟動時開啟資料庫。要換字典，停止伺服器後指定另一個檔案重新啟動即可。若路徑指向不存在的檔案，Cozo 會在可寫入的目錄建立空資料庫。若啟動成功卻查不到詞條，請先核對檔案路徑。

## 使用 Docker 執行 dict_server

### 在主機編譯並打包

目前的 Dockerfile 適用於 x86-64 Linux。主機需備有 Rust、`musl-gcc` 和 Docker。先在主機靜態編譯，再將執行檔複製到 Alpine 映像。字典資料庫留在主機上。

```bash
rustup target add x86_64-unknown-linux-musl
CC_x86_64_unknown_linux_musl=musl-gcc \
  cargo build --locked --release --target x86_64-unknown-linux-musl -p dict_server
docker build -t dict_server .
docker run --rm dict_server --help
```

### 掛載已匯入的字典

將 `DATA_DIR` 設為存放 `dictionary_graph.db` 的專用目錄。若剛完成上面的匯入，先停止使用該資料庫的程式，再執行以下一次性複製。已有專用目錄時可跳過複製。

```bash
DATA_DIR="$HOME/dict_data"
mkdir -p "$DATA_DIR"
cp -i ./dictionary_graph.db "$DATA_DIR/"
```

掛載整個目錄，讓 SQLite 可以在資料庫旁建立日誌檔。以下指令使用主機目前帳號的 UID 和 GID，該帳號需要能讀寫目錄和資料庫。

```bash
test -s "$DATA_DIR/dictionary_graph.db" && docker run -d --name dict_server \
  --user "$(id -u):$(id -g)" \
  -p 127.0.0.1:8080:8000 \
  -v "$DATA_DIR:/data:Z" \
  dict_server --host 0.0.0.0 --port 8000 --cozo-sqlite3-db /data/dictionary_graph.db
```

容器內監聽 `8000`，主機上的客戶端可向 `http://127.0.0.1:8080/api/rpc` 發送 Postcard 格式的 POST 請求。`:Z` 會為專用目錄設定容器私有的 SELinux 標籤，未使用 SELinux 時可省略。請勿對整個家目錄使用此選項。

```bash
docker logs dict_server
docker stop dict_server
docker rm dict_server
```

移除容器後，字典仍保留在 `$DATA_DIR`。

## 授權與資料版權

* 字典與詞源關聯資料源自 [Wiktionary](https://wiktionary.org) 並由 [Kaikki.org](https://kaikki.org) 整理釋出，遵循 [CC BY-SA](https://creativecommons.org) 授權條款。
