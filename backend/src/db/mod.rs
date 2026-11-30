use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{fs, path::Path, sync::Mutex};

pub struct Store(pub Mutex<Connection>);
impl Store {
    pub fn open(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        if let Some(parent) = Path::new(path).parent() {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch("CREATE TABLE IF NOT EXISTS records (collection TEXT NOT NULL, id TEXT NOT NULL, document TEXT NOT NULL, PRIMARY KEY(collection,id)); CREATE TABLE IF NOT EXISTS activity (id INTEGER PRIMARY KEY, event TEXT NOT NULL, created_at TEXT DEFAULT CURRENT_TIMESTAMP);")?;
        let count: i64 = conn.query_row(
            "SELECT count(*) FROM records WHERE collection='memory'",
            [],
            |r| r.get(0),
        )?;
        if count == 0 {
            let seeds = [
                ("company", "ESP4328", "Fictional manufacturing and import-export company in Tunis. Owner: Sara Ben Salah. Currency: TND."),
                ("person", "Sara Ben Salah", "Owner of ESP4328."), ("person", "Ahmed", "Operations manager."),
                ("person", "Mariem", "Accountant, responsible for payroll."), ("person", "Youssef", "Warehouse manager."),
                ("person", "Nour", "Customer support agent."), ("event", "Payroll deadline", "The 15th of each month."),
                ("event", "Supplier meeting", "2026-12-10"), ("event", "Major delivery deadline", "2026-12-20"),
                ("note", "Salary confidentiality", "Salary files are confidential."), ("note", "COD confirmation", "COD orders must be confirmed before shipping."),
                ("preference", "Monthly reports", "Monthly reports must be written in French."), ("preference", "Email approval", "Do not send emails without approval."),
                ("preference", "Answer language", "Always answer in French unless the user writes in Arabic."),
            ];
            for (i, (kind, title, content)) in seeds.iter().enumerate() {
                let id = format!("memory-{i}");
                let doc = json!({"id": id, "type": kind, "title": title, "content": content, "company_id": "ESP4328", "people": [], "tags": [], "importance": "medium", "source": "demo seed"});
                conn.execute(
                    "INSERT INTO records VALUES ('memory', ?1, ?2)",
                    params![id, doc.to_string()],
                )?;
            }
        }
        Ok(Self(Mutex::new(conn)))
    }
    pub fn list(&self, collection: &str) -> Result<Vec<Value>, String> {
        let conn = self.0.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT document FROM records WHERE collection=?1 ORDER BY rowid DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([collection], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        rows.map(|r| {
            r.map_err(|e| e.to_string())
                .and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
        })
        .collect()
    }
    pub fn put(&self, collection: &str, id: &str, document: &Value) -> Result<(), String> {
        let conn = self.0.lock().map_err(|e| e.to_string())?;
        conn.execute("INSERT INTO records(collection,id,document) VALUES (?1,?2,?3) ON CONFLICT(collection,id) DO UPDATE SET document=excluded.document", params![collection,id,document.to_string()]).map_err(|e|e.to_string())?;
        Ok(())
    }
    pub fn delete(&self, collection: &str, id: &str) -> Result<bool, String> {
        let conn = self.0.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM records WHERE collection=?1 AND id=?2",
            params![collection, id],
        )
        .map(|n| n > 0)
        .map_err(|e| e.to_string())
    }
}
