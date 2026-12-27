use anyhow::{Result, anyhow};
use cozo::{DbInstance, ScriptMutability};

pub struct DictGraph {
    pub(crate) db: DbInstance,
}

impl DictGraph {
    /// 開啟或建立基於 SQLite 的單一檔案圖形資料庫（桌面版 GPUI 與後端使用）
    pub fn open_sqlite(path: &str) -> Result<Self> {
        let fresh = !std::path::Path::new(path).try_exists()?;
        let db = DbInstance::new("sqlite", path, Default::default())
            .map_err(|e| anyhow!("無法開啟 SQLite 圖形資料庫: {:?}", e))?;
        let graph = Self { db };
        graph.init_schema(fresh)?;
        Ok(graph)
    }

    /// 開啟純記憶體圖形資料庫（高速建庫與 WASM 前端子圖分片使用）
    pub fn open_memory() -> Result<Self> {
        let db = DbInstance::new("mem", "", Default::default())
            .map_err(|e| anyhow!("無法建立記憶體圖形資料庫: {:?}", e))?;
        let graph = Self { db };
        graph.init_schema(true)?;
        Ok(graph)
    }

    /// 初始化 100% 純粹的 Nodes + Edges Schema
    fn init_schema(&self, fresh: bool) -> Result<()> {
        let schema = r#"
            :create node_word { text: String => ipa_us: String?, ipa_uk: String? }
            :create node_sense { id: Int => def_lang: String, pos: String, gloss: String, source: String }
            :create node_sentence { id: Int => text: String, translation: String?, ex_type: String }

            :create edge_has_sense { word: String, lang_code: String, sense_id: Int }
            :create edge_has_example { sense_id: Int, sent_id: Int }
            :create edge_sense_rel { sense_id: Int, rel_type: String, target_word: String, source: String }
            :create edge_sent_word { sent_id: Int, word: String, index: Int }
            :create edge_sense_word { sense_id: Int, word: String, index: Int }

            ::index create edge_sent_word:by_word { word, sent_id }
            ::index create edge_sense_word:by_word { word, sense_id }
        "#;

        for line in schema.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let result = self
                .db
                .run_script(line, Default::default(), ScriptMutability::Mutable);
            // 新庫不應有既存表或索引，任何建表失敗都必須中止匯入。
            if fresh {
                result.map_err(|e| anyhow!("初始化失敗 {line}: {e:?}"))?;
            }
        }
        Ok(())
    }

    /// 將目前資料庫（特別是 mem 模式）快照匯出為單一 SQLite 檔案
    pub fn backup_to_file(&self, target_path: &str) -> Result<()> {
        self.db
            .backup_db(target_path)
            .map_err(|e| anyhow!("資料庫快照匯出失敗: {:?}", e))
    }

    /// 取得底層 CozoDB 實例參考
    pub fn inner_db(&self) -> &DbInstance {
        &self.db
    }
}
