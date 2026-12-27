# Lexical Graph & Dictionary Engine

這是一個使用 Rust 開發的高效能英文字典與詞彙關聯圖譜引擎。專案採用 **Client-Server 架構**，後端負責解析龐大的 Wiktionary 語料並建立詞彙關聯網絡（同義詞、反義詞、詞源演變、上下位詞等），為前端 **GUI 與互動式圖譜（Graph）視覺化**提供低延遲的 API 服務。

## 專案架構

本專案採用 Rust Workspace 模組化設計，目前包含以下六個 Crates：

* **`crates/dict_importer`**：資料匯入與前處理工具。負責解析 Kaikki.org 的 JSONL 語料，提取詞彙定義、音標（IPA）、詞源樹（Etymology）以及語義關聯（Synonyms, Antonyms, Hypernyms 等）並寫入儲存層。
* **`crates/dict_core`**：核心檢索與圖譜查詢引擎。提供單字查詢、批次處理與詞彙節點關聯走訪（Graph Traversal）等底層邏輯，內附 `examples/cli.rs` 供開發階段快速驗證引擎輸出。
* **`crates/dict_learning`**：在前端產生縱橫填句盤，管理答案清單與計分。
* **`crates/dict_protocol`**：共用 RPC 請求、回應、字典資料型別與 Postcard 編解碼。欄位和列舉順序會影響二進位格式。
* **`crates/dict_server`**：透過 Axum 提供 `POST /api/rpc`，將請求交給 `dict_core`。
* **`crates/dict_webui`**：使用 GPUI 和 WebAssembly 呈現字典、圖譜與單字卡，透過 `dict_protocol` 與後端通訊。

在 `crates/dict_webui` 目錄執行 Trunk。前端會在編譯時依建置模式選擇 API 設定檔。

| 指令 | 設定檔 |
|---|---|
| `trunk serve`、`trunk build` | `config.example.toml`，預設連到本機 `http://127.0.0.1:8000` |
| `trunk serve --release`、`trunk build --release` | `config.toml`，不隨 Git 同步，修改後請重新建置或重啟 Trunk |

兩份檔案都使用 `api_base_url`。編譯時若有設定環境變數 `DICT_API_BASE_URL`，會優先使用該值。選定的檔案不存在或網址為空時，前端使用同源的 `/api/rpc`，不會改讀另一份檔案。

## 縱橫填句

選擇「縱橫填句」分頁即可開始，不需要先收藏單字。每題用兩個不同的字典例句，橫向和直向共用一個空格。答案可在句首、句中或句尾，原句標點會保留。每局最多 10 題，配對不足時減少題數。前端抽取常用字，換局時也會從上一局例句抽取候選字，再透過 `GetSentenceContexts` 讀取例句。請同步更新前後端，既有字典不需重新匯入。

用左右箭頭選題，點答案清單填入單字。已用的答案會標示題號，點擊可交換。滑鼠移到單字可查看翻譯、音標和發音。點例句中的字或提示卡的「查詞典」可探索詞彙圖譜與收藏，切回遊戲保留這一局的進度。成績不影響複習排程。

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

## 在 Flatcar 上用 Docker Compose 部署

以下指令都在開發主機的專案根目錄執行。先依上節建立 x86-64 的 `dict_server:latest` 映像。開發主機使用 [Docker over SSH](https://docs.docker.com/engine/security/protect-access/) 管理 Flatcar 上的 Docker，Flatcar 端只需啟用 Docker 並允許 SSH 帳號操作 Docker，無須安裝 Rust 或 Compose。

### 首次部署

將下方主機名稱換成你的 Flatcar 主機。先停止本機對資料庫的寫入，確認 SQLite 已正常關閉，再複製字典。遠端目錄由容器的 UID/GID 10001 管理。

```bash
FLATCAR=core@flatcar.example.com
docker context create dict-flatcar --docker "host=ssh://$FLATCAR"
docker --context dict-flatcar info

# 僅在首次部署時初始化，避免覆蓋既有字典
test -s dictionary_graph.db &&
  scp dictionary_graph.db "$FLATCAR:dictionary_graph.db.upload" &&
  ssh "$FLATCAR" 'sudo install -d -m 0750 -o 10001 -g 10001 /var/lib/dict_server &&
    sudo test ! -e /var/lib/dict_server/dictionary_graph.db &&
    sudo install -m 0640 -o 10001 -g 10001 dictionary_graph.db.upload /var/lib/dict_server/dictionary_graph.db &&
    rm dictionary_graph.db.upload'
```

### 啟動或更新服務

確認上一步成功後再執行。更新時，先在開發主機重新編譯並打包，再重跑下列指令。Compose 使用已載入的映像，無須 registry。

```bash
docker image save dict_server:latest | docker --context dict-flatcar image load
docker --context dict-flatcar compose up -d
docker --context dict-flatcar compose ps
docker --context dict-flatcar compose logs --tail 50 dict_server
```

預設只在 Flatcar 本機開放 `127.0.0.1:8080`。開發主機可執行 `ssh -N -L 8080:127.0.0.1:8080 "$FLATCAR"`，再透過本機的 `http://127.0.0.1:8080/api/rpc` 存取。容器會在 Docker 重啟後自動恢復，手動停止的容器則維持停止。

可在 `compose.yaml` 旁建立 `.env` 調整下列設定，修改後重新執行 `docker --context dict-flatcar compose up -d`。

| 變數 | 預設值 | 用途 |
| --- | --- | --- |
| `DICT_IMAGE` | `dict_server:latest` | 已載入遠端 Docker 的映像名稱與標籤 |
| `DICT_BIND` | `127.0.0.1` | 如需區網存取，指定 Flatcar 的區網 IP，並限制來源。API 未提供驗證 |
| `DICT_PORT` | `8080` | Flatcar 對外映射的連接埠 |
| `DICT_DATA_DIR` | `/var/lib/dict_server` | Flatcar 上的絕對路徑，須事先建立並放入可讀寫的 `dictionary_graph.db` |

使用 `docker --context dict-flatcar compose down` 移除服務。掛載的資料庫會保留在 Flatcar 上。

## 授權與資料版權

* 字典與詞源關聯資料源自 [Wiktionary](https://wiktionary.org) 並由 [Kaikki.org](https://kaikki.org) 整理釋出，遵循 [CC BY-SA](https://creativecommons.org) 授權條款。
