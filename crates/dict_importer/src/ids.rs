use anyhow::{Context, Result, anyhow};
use cozo::{DataValue, DbInstance, ScriptMutability};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Ids {
    last: i64,
    candidates: HashMap<Vec<DataValue>, Vec<i64>>,
    used: HashSet<i64>,
}

fn query(db: &DbInstance, script: &str, words: DataValue) -> Result<Vec<Vec<DataValue>>> {
    db.run_script(
        script,
        [("words".into(), words)].into(),
        ScriptMutability::Immutable,
    )
    .map(|r| r.rows)
    .map_err(|e| anyhow!("{e:?}"))
}

impl Ids {
    pub fn take(&mut self, key: Vec<DataValue>) -> Result<i64> {
        if let Some(ids) = self.candidates.get_mut(&key) {
            while let Some(id) = ids.pop() {
                if self.used.insert(id) {
                    return Ok(id);
                }
            }
        }
        self.last = self.last.checked_add(1).context("ID 超出範圍")?;
        Ok(self.last)
    }

    fn load(&mut self, rows: Vec<Vec<DataValue>>) -> Result<()> {
        self.candidates.clear();
        // Cozo returns keys ordered by fields, with the ID last.
        for mut row in rows.into_iter().rev() {
            let id = row
                .pop()
                .and_then(|v| v.get_int())
                .context("舊資料 ID 無效")?;
            self.candidates.entry(row).or_default().push(id);
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Registry {
    pub senses: Ids,
    pub sentences: Ids,
}

impl Registry {
    pub fn open(old: Option<&DbInstance>) -> Result<Self> {
        let Some(db) = old else {
            return Ok(Self::default());
        };
        let mut ids = Self::default();
        let tables = query(db, "::relations", DataValue::Null)?;
        if tables
            .iter()
            .any(|r| r[0].get_str() == Some("import_counters"))
        {
            let rows = query(db, "?[s,t] := *import_counters[s,t]", DataValue::Null)?;
            let row = rows.first().context("舊資料缺少 ID 計數器")?;
            ids.senses.last = row[0].get_int().context("詞義計數器無效")?;
            ids.sentences.last = row[1].get_int().context("例句計數器無效")?;
        } else {
            // Legacy databases predate the persistent high-water marks.
            for (counter, script) in [
                (&mut ids.senses, "?[max(i)] := *node_sense[i,_,_,_,_]"),
                (&mut ids.sentences, "?[max(i)] := *node_sentence[i,_,_,_]"),
            ] {
                counter.last = query(db, script, DataValue::Null)?
                    .first()
                    .and_then(|r| r[0].get_int())
                    .unwrap_or(0);
            }
        }
        Ok(ids)
    }

    pub fn preload(&mut self, db: &DbInstance, words: DataValue) -> Result<()> {
        self.senses.load(query(
            db,
            r#"
            wanted[w] <- $words
            ?[w,l,p,g,src,i] := wanted[w], *edge_has_sense[w,l,i], *node_sense[i,l,p,g,src]
        "#,
            words.clone(),
        )?)?;
        self.sentences.load(query(db, r#"
            wanted[w] <- $words
            ?[i,t,k,j] := wanted[w], *edge_has_sense[w,_,i], *edge_has_example[i,j], *node_sentence[j,t,_,k]
        "#, words)?)
    }

    pub fn save(&self, db: &DbInstance) -> Result<()> {
        let script = format!(
            "?[s,t] <- [[{},{}]] :create import_counters {{ s: Int, t: Int }}",
            self.senses.last, self.sentences.last
        );
        db.run_script(&script, Default::default(), ScriptMutability::Mutable)
            .map_err(|e| anyhow!("{e:?}"))?;
        Ok(())
    }
}
