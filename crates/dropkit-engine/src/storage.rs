use crate::{
    Code, Problem, Result,
    model::{Status, Task},
};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

pub struct Store(Connection);
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let mut c = Connection::open(path)?;
        c.busy_timeout(std::time::Duration::from_secs(3))?;
        c.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON;",
        )?;
        let version: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > 1 {
            return Err(Problem::new(Code::InternalError, "newer database schema"));
        }
        if version == 0 {
            let tx = c.transaction()?;
            tx.execute_batch("CREATE TABLE tasks(id TEXT PRIMARY KEY,batch TEXT NOT NULL,created INTEGER NOT NULL,terminal INTEGER NOT NULL,snapshot TEXT NOT NULL);
   CREATE INDEX tasks_by_batch ON tasks(batch);
   CREATE INDEX tasks_by_time ON tasks(created DESC);
   CREATE TABLE config(k TEXT PRIMARY KEY, v TEXT NOT NULL);
   PRAGMA user_version=1;")?;
            tx.commit()?;
        }
        let mut db = Self(c);
        let mut interrupted = db.read("SELECT snapshot FROM tasks WHERE terminal=0")?;
        for task in &mut interrupted {
            if crate::paths::recover_stage(task).is_err() {
                task.outcome.warnings.push("cleanup".into())
            }
            task.transition(Status::Interrupted)?;
            task.error = Some(Problem::new(
                Code::Interrupted,
                "previous session ended before completion",
            ));
        }
        db.save_many(&interrupted)?;
        Ok(db)
    }
    fn read(&self, query: &str) -> Result<Vec<Task>> {
        let mut stmt = self.0.prepare(query)?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        rows.map(|r| Ok(serde_json::from_str(&r?)?)).collect()
    }
    pub fn save_many(&mut self, tasks: &[Task]) -> Result<()> {
        let tx = self.0.transaction()?;
        for t in tasks {
            tx.execute("INSERT INTO tasks VALUES(?1,?2,?3,?4,?5) ON CONFLICT(id) DO UPDATE SET snapshot=excluded.snapshot,terminal=excluded.terminal",params![t.id,t.batch_id,t.created_at as i64,t.status.done(),serde_json::to_string(t)?])?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn get(&self, id: &str) -> Result<Task> {
        let snapshot: Option<String> = self
            .0
            .query_row("SELECT snapshot FROM tasks WHERE id=?1", [id], |r| r.get(0))
            .optional()?;
        Ok(serde_json::from_str(
            &snapshot.ok_or_else(|| Problem::invalid("task ID"))?,
        )?)
    }
    pub fn history(&self, offset: u32, count: u32) -> Result<Vec<Task>> {
        let mut stmt=self.0.prepare("SELECT snapshot FROM tasks WHERE terminal=1 ORDER BY created DESC,rowid DESC LIMIT ?1 OFFSET ?2")?;
        let rows = stmt.query_map(params![count.min(500), offset], |r| r.get::<_, String>(0))?;
        rows.map(|r| Ok(serde_json::from_str(&r?)?)).collect()
    }
    pub fn search(&self, text: &str, status: &str, tool: &str, offset: u32) -> Result<Vec<Task>> {
        if text.len() > 1024 || status.len() > 40 || tool.len() > 60 {
            return Err(Problem::invalid("search"));
        }
        let mut stmt = self.0.prepare(
            "SELECT snapshot FROM tasks WHERE terminal=1
 AND (?1='' OR json_extract(snapshot,'$.status')=?1)
 AND (?2='' OR json_extract(snapshot,'$.toolId')=?2)
 AND (?3='' OR instr(lower(replace(snapshot,char(92),'')),lower(?3))>0)
 ORDER BY created DESC,rowid DESC LIMIT 101 OFFSET ?4",
        )?;
        let rows = stmt.query_map(params![status, tool, text.replace('\\', ""), offset], |r| {
            r.get::<_, String>(0)
        })?;
        rows.map(|r| Ok(serde_json::from_str(&r?)?)).collect()
    }
    pub fn usage(&self) -> Result<std::collections::BTreeMap<String, u32>> {
        let mut stmt=self.0.prepare("SELECT json_extract(snapshot,'$.toolId'),count(*) FROM tasks WHERE terminal=1 AND json_extract(snapshot,'$.status')='Completed' AND json_array_length(json_extract(snapshot,'$.outcome.outputFiles'))>=0 GROUP BY 1")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn diagnostics(&self) -> Result<serde_json::Value> {
        let rows=self.history(0,100)?.into_iter().map(|t|serde_json::json!({
 "status":t.status,"stage":t.stage,"tool":t.tool_id,"steps":t.request.plan.steps.len(),
 "code":t.error.map(|e|e.code),"elapsedMs":t.started_at.zip(t.finished_at).map(|(a,b)|b.saturating_sub(a))
 })).collect::<Vec<_>>();
        Ok(
            serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"platform":std::env::consts::OS,"arch":std::env::consts::ARCH,"tasks":rows}),
        )
    }
    pub fn clear(&self) -> Result<()> {
        self.0.execute("DELETE FROM tasks WHERE terminal=1", [])?;
        self.0.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }
    pub fn read_config<T: serde::de::DeserializeOwned + Default>(&self, key: &str) -> Result<T> {
        let val: Option<String> = self
            .0
            .query_row("SELECT v FROM config WHERE k=?1", [key], |r| r.get(0))
            .optional()?;
        match val {
            Some(v) => Ok(serde_json::from_str(&v)?),
            None => Ok(T::default()),
        }
    }
    pub fn config<T: serde::Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let v = serde_json::to_string(value)?;
        if v.len() > 1048576 {
            return Err(Problem::limit("settings size"));
        }
        self.0.execute(
            "INSERT INTO config(k,v) VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v",
            params![key, v],
        )?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sqlite_full_keeps_previous_config() {
        let root = tempfile::tempdir().unwrap();
        let db = Store::open(&root.path().join("limited.db")).unwrap();
        db.config("settings", &"original").unwrap();
        let n: u32 =
            db.0.pragma_query_value(None, "page_count", |r| r.get(0))
                .unwrap();
        db.0.pragma_update(None, "max_page_count", n + 1).unwrap();
        assert_eq!(
            db.config("settings", &"a".repeat(512 * 1024))
                .unwrap_err()
                .code,
            Code::DiskFull
        );
        assert_eq!(db.read_config::<String>("settings").unwrap(), "original");
    }
    #[test]
    fn search_matches_paths_without_json_escaping() {
        use crate::model::*;
        let dir = tempfile::tempdir().unwrap();
        let mut db = Store::open(&dir.path().join("q.sqlite")).unwrap();
        let task = Task {
            id: "t1".into(),
            batch_id: "b1".into(),
            tool_id: "convert".into(),
            request: Request {
                files: vec![std::path::PathBuf::from(r"C:\Users\测试\照片 1.png")],
                plan: Plan {
                    version: 1,
                    id: "single".into(),
                    name: String::new(),
                    steps: vec![],
                    failure: Failure::Continue,
                },
                directory: None,
                policy: Policy::Number,
                priority: 0,
                suffix: String::new(),
            },
            status: Status::Completed,
            progress: Some(1.),
            stage: "publish".into(),
            step: 0,
            created_at: 1,
            started_at: Some(1),
            finished_at: Some(2),
            error: None,
            outcome: Outcome::default(),
            input_bytes: 0,
            resources: Resources {
                cpu: false,
                memory_mb: 256,
                external: false,
            },
            retry_of: None,
        };
        db.save_many(std::slice::from_ref(&task)).unwrap();
        for q in [r"C:\Users", r"C:\\Users", "照片", "CONVERT", "b1"] {
            assert_eq!(db.search(q, "", "", 0).unwrap().len(), 1, "{q}");
        }
        assert!(db.search("absent", "", "", 0).unwrap().is_empty());
        assert!(db.search("", "Failed", "", 0).unwrap().is_empty());
        assert_eq!(db.search("", "", "convert", 0).unwrap().len(), 1);
    }
    #[test]
    fn migration_and_restore() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("queue.sqlite");
        Store::open(&p).unwrap().config("theme", &"dark").unwrap();
        let db = Store::open(&p).unwrap();
        assert_eq!(db.read_config::<String>("theme").unwrap(), "dark");
        assert!(db.history(0, 50).unwrap().is_empty())
    }
}
