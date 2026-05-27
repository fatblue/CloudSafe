use std::path::Path;
use std::sync::Mutex;

use anyhow::{Context, Result};
use rusqlite::{params, Connection};

use super::*;

pub struct SqliteDatabase {
    conn: Mutex<Connection>,
}

impl SqliteDatabase {
    pub fn new(path: &Path) -> Result<Self> {
        let conn = Connection::open(path).context("failed to open SQLite database")?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .context("failed to set PRAGMA")?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }
}

impl Database for SqliteDatabase {
    fn init(&self) -> Result<()> {
        self.conn
            .lock()
            .unwrap()
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS session_files (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
                source_path TEXT NOT NULL DEFAULT '',
                original_path TEXT NOT NULL,
                original_hash TEXT NOT NULL,
                markdown_path TEXT,
                markdown_hash TEXT,
                conversion_status TEXT NOT NULL DEFAULT 'Pending',
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS mapping_entries (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
                original TEXT NOT NULL,
                placeholder TEXT NOT NULL,
                category TEXT NOT NULL,
                confidence REAL NOT NULL DEFAULT 1.0,
                source TEXT NOT NULL DEFAULT 'regex',
                user_modified INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS capture_results (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
                turn_index INTEGER NOT NULL,
                user_message TEXT NOT NULL,
                ai_message TEXT NOT NULL,
                selected INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS file_hash_mappings (
                file_hash TEXT PRIMARY KEY,
                session_id TEXT NOT NULL,
                mapping_json TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE INDEX IF NOT EXISTS idx_session_files_session ON session_files(session_id);
            CREATE INDEX IF NOT EXISTS idx_mapping_session ON mapping_entries(session_id);
            CREATE INDEX IF NOT EXISTS idx_capture_session ON capture_results(session_id);",
            )
            .context("failed to initialize database schema")?;
        // Migration: add source_path column if missing (existing databases)
        self.conn
            .lock()
            .unwrap()
            .execute(
                "ALTER TABLE session_files ADD COLUMN source_path TEXT NOT NULL DEFAULT ''",
                [],
            )
            .ok();
        Ok(())
    }

    fn reset_all(&self) -> Result<()> {
        self.conn
            .lock()
            .unwrap()
            .execute_batch(
                "DROP TABLE IF EXISTS file_hash_mappings;
                 DROP TABLE IF EXISTS capture_results;
                 DROP TABLE IF EXISTS mapping_entries;
                 DROP TABLE IF EXISTS session_files;
                 DROP TABLE IF EXISTS sessions;",
            )
            .context("failed to drop tables")?;
        self.init()
    }

    fn create_session(&self, id: &str, name: &str) -> Result<()> {
        self.conn
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO sessions (id, name) VALUES (?1, ?2)",
                params![id, name],
            )
            .context("failed to create session")?;
        Ok(())
    }

    fn delete_session(&self, id: &str) -> Result<()> {
        self.conn
            .lock()
            .unwrap()
            .execute("DELETE FROM sessions WHERE id = ?1", params![id])
            .context("failed to delete session")?;
        Ok(())
    }

    fn list_sessions(&self) -> Result<Vec<Session>> {
        let connection = self.conn.lock().unwrap();
        let mut stmt = connection
            .prepare(
                "SELECT id, name, created_at, updated_at FROM sessions ORDER BY created_at DESC",
            )
            .context("failed to prepare list_sessions")?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Session {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    created_at: row.get(2)?,
                    updated_at: row.get(3)?,
                })
            })
            .context("failed to query sessions")?;
        let mut sessions = Vec::new();
        for row in rows {
            sessions.push(row.context("failed to read session row")?);
        }
        Ok(sessions)
    }

    fn get_session(&self, id: &str) -> Result<Session> {
        self.conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT id, name, created_at, updated_at FROM sessions WHERE id = ?1",
                params![id],
                |row| {
                    Ok(Session {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        created_at: row.get(2)?,
                        updated_at: row.get(3)?,
                    })
                },
            )
            .context("session not found")
    }

    fn add_file(&self, file: &SessionFile) -> Result<()> {
        self.conn.lock().unwrap()
            .execute(
                "INSERT INTO session_files (id, session_id, source_path, original_path, original_hash, conversion_status, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    file.id,
                    file.session_id,
                    file.source_path,
                    file.original_path,
                    file.original_hash,
                    "Pending",
                    file.created_at,
                ],
            )
            .context("failed to add file")?;
        Ok(())
    }

    fn remove_file(&self, file_id: &str) -> Result<()> {
        self.conn
            .lock()
            .unwrap()
            .execute("DELETE FROM session_files WHERE id = ?1", params![file_id])
            .context("failed to remove file")?;
        Ok(())
    }

    fn get_session_files(&self, session_id: &str) -> Result<Vec<SessionFile>> {
        let connection = self.conn.lock().unwrap();
        let mut stmt = connection
            .prepare(
                "SELECT id, session_id, source_path, original_path, original_hash, markdown_path, markdown_hash,
                        conversion_status, created_at
                 FROM session_files WHERE session_id = ?1 ORDER BY created_at",
            )
            .context("failed to prepare get_session_files")?;
        let rows = stmt
            .query_map(params![session_id], |row| {
                let status_str: String = row.get(7)?;
                let status = match status_str.as_str() {
                    "Pending" => ConversionStatus::Pending,
                    "Converting" => ConversionStatus::Converting,
                    "Done" => ConversionStatus::Done,
                    _ => {
                        ConversionStatus::Error(status_str.trim_start_matches("Error:").to_string())
                    }
                };
                Ok(SessionFile {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    source_path: row.get(2)?,
                    original_path: row.get(3)?,
                    original_hash: row.get(4)?,
                    markdown_path: row.get(5)?,
                    markdown_hash: row.get(6)?,
                    conversion_status: status,
                    created_at: row.get(8)?,
                })
            })
            .context("failed to query session files")?;
        let mut files = Vec::new();
        for row in rows {
            files.push(row.context("failed to read file row")?);
        }
        Ok(files)
    }

    fn update_file_conversion(
        &self,
        file_id: &str,
        md_path: &str,
        md_hash: &str,
        status: ConversionStatus,
    ) -> Result<()> {
        let status_str = match status {
            ConversionStatus::Done => "Done".to_string(),
            ConversionStatus::Converting => "Converting".to_string(),
            ConversionStatus::Error(e) => format!("Error:{}", e),
            ConversionStatus::Pending => "Pending".to_string(),
        };
        self.conn.lock().unwrap()
            .execute(
                "UPDATE session_files SET markdown_path = ?1, markdown_hash = ?2, conversion_status = ?3 WHERE id = ?4",
                params![md_path, md_hash, status_str, file_id],
            )
            .context("failed to update file conversion")?;
        Ok(())
    }

    fn upsert_mapping(&self, session_id: &str, entries: &[MappingEntry]) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let tx = conn
            .unchecked_transaction()
            .context("failed to start transaction")?;
        // Delete existing mappings for clean upsert
        tx.execute(
            "DELETE FROM mapping_entries WHERE session_id = ?1",
            params![session_id],
        )
        .context("failed to clear old mappings")?;
        for entry in entries {
            tx.execute(
                "INSERT INTO mapping_entries (id, session_id, original, placeholder, category, confidence, source, user_modified)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    entry.id,
                    entry.session_id,
                    entry.original,
                    entry.placeholder,
                    entry.category,
                    entry.confidence,
                    entry.source,
                    entry.user_modified as i32,
                ],
            )
            .context("failed to insert mapping entry")?;
        }
        tx.commit()
            .context("failed to commit mapping transaction")?;
        Ok(())
    }

    fn get_mapping(&self, session_id: &str) -> Result<Vec<MappingEntry>> {
        let connection = self.conn.lock().unwrap();
        let mut stmt = connection
            .prepare(
                "SELECT id, session_id, original, placeholder, category, confidence, source, user_modified
                 FROM mapping_entries WHERE session_id = ?1 ORDER BY original",
            )
            .context("failed to prepare get_mapping")?;
        let rows = stmt
            .query_map(params![session_id], |row| {
                Ok(MappingEntry {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    original: row.get(2)?,
                    placeholder: row.get(3)?,
                    category: row.get(4)?,
                    confidence: row.get(5)?,
                    source: row.get(6)?,
                    user_modified: row.get::<_, i32>(7)? != 0,
                })
            })
            .context("failed to query mapping")?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row.context("failed to read mapping row")?);
        }
        Ok(entries)
    }

    fn delete_mapping(&self, session_id: &str) -> Result<()> {
        self.conn
            .lock()
            .unwrap()
            .execute(
                "DELETE FROM mapping_entries WHERE session_id = ?1",
                params![session_id],
            )
            .context("failed to delete mapping")?;
        Ok(())
    }

    fn save_capture_results(&self, session_id: &str, results: &[CaptureResult]) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let tx = conn
            .unchecked_transaction()
            .context("failed to start transaction")?;
        tx.execute(
            "DELETE FROM capture_results WHERE session_id = ?1",
            params![session_id],
        )
        .context("failed to clear old capture results")?;
        for r in results {
            tx.execute(
                "INSERT INTO capture_results (id, session_id, turn_index, user_message, ai_message, selected)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![r.id, r.session_id, r.turn_index, r.user_message, r.ai_message, r.selected as i32],
            )
            .context("failed to insert capture result")?;
        }
        tx.commit().context("failed to commit capture results")?;
        Ok(())
    }

    fn get_capture_results(&self, session_id: &str) -> Result<Vec<CaptureResult>> {
        let connection = self.conn.lock().unwrap();
        let mut stmt = connection
            .prepare(
                "SELECT id, session_id, turn_index, user_message, ai_message, selected, created_at
                 FROM capture_results WHERE session_id = ?1 ORDER BY turn_index",
            )
            .context("failed to prepare get_capture_results")?;
        let rows = stmt
            .query_map(params![session_id], |row| {
                Ok(CaptureResult {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    turn_index: row.get(2)?,
                    user_message: row.get(3)?,
                    ai_message: row.get(4)?,
                    selected: row.get::<_, i32>(5)? != 0,
                    created_at: row.get(6)?,
                })
            })
            .context("failed to query capture results")?;
        let mut results = Vec::new();
        for row in rows {
            results.push(row.context("failed to read capture result row")?);
        }
        Ok(results)
    }

    fn update_turn_selection(&self, turn_id: &str, selected: bool) -> Result<()> {
        self.conn
            .lock()
            .unwrap()
            .execute(
                "UPDATE capture_results SET selected = ?1 WHERE id = ?2",
                params![selected as i32, turn_id],
            )
            .context("failed to update turn selection")?;
        Ok(())
    }

    fn get_mapping_by_file_hash(&self, file_hash: &str) -> Result<Option<Vec<MappingEntry>>> {
        let json: Option<String> = self
            .conn.lock().unwrap()
            .query_row(
                "SELECT mapping_json FROM file_hash_mappings WHERE file_hash = ?1 ORDER BY created_at DESC LIMIT 1",
                params![file_hash],
                |row| row.get(0),
            )
            .ok();
        match json {
            Some(j) => {
                let entries: Vec<MappingEntry> =
                    serde_json::from_str(&j).context("failed to deserialize file hash mapping")?;
                Ok(Some(entries))
            }
            None => Ok(None),
        }
    }

    fn save_file_hash_mapping(
        &self,
        file_hash: &str,
        session_id: &str,
        entries: &[MappingEntry],
    ) -> Result<()> {
        let json = serde_json::to_string(entries).context("failed to serialize mapping")?;
        self.conn
            .lock()
            .unwrap()
            .execute(
                "INSERT OR REPLACE INTO file_hash_mappings (file_hash, session_id, mapping_json)
                 VALUES (?1, ?2, ?3)",
                params![file_hash, session_id, json],
            )
            .context("failed to save file hash mapping")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_db() -> SqliteDatabase {
        let db = SqliteDatabase::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        db
    }

    #[test]
    fn test_session_crud() {
        let db = setup_db();
        db.create_session("s1", "test-session").unwrap();
        let sessions = db.list_sessions().unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].name, "test-session");

        let session = db.get_session("s1").unwrap();
        assert_eq!(session.id, "s1");

        db.delete_session("s1").unwrap();
        assert!(db.list_sessions().unwrap().is_empty());
    }

    #[test]
    fn test_file_crud() {
        let db = setup_db();
        db.create_session("s1", "test").unwrap();

        let file = SessionFile {
            id: "f1".into(),
            session_id: "s1".into(),
            source_path: "/path/to/doc.pdf".into(),
            original_path: "/workspace/path/doc.pdf".into(),
            original_hash: "abc123".into(),
            markdown_path: None,
            markdown_hash: None,
            conversion_status: ConversionStatus::Pending,
            created_at: "2024-01-01".into(),
        };
        db.add_file(&file).unwrap();

        let files = db.get_session_files("s1").unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].original_hash, "abc123");

        db.update_file_conversion("f1", "/path/to/doc.md", "def456", ConversionStatus::Done)
            .unwrap();
        let files = db.get_session_files("s1").unwrap();
        assert_eq!(files[0].markdown_hash.clone().unwrap(), "def456");
        assert_eq!(files[0].conversion_status, ConversionStatus::Done);

        db.remove_file("f1").unwrap();
        assert!(db.get_session_files("s1").unwrap().is_empty());
    }

    #[test]
    fn test_mapping_upsert() {
        let db = setup_db();
        db.create_session("s1", "test").unwrap();

        let entries = vec![MappingEntry {
            id: "m1".into(),
            session_id: "s1".into(),
            original: "张三".into(),
            placeholder: "[PERSON_1]".into(),
            category: "PERSON".into(),
            confidence: 0.95,
            source: "regex".into(),
            user_modified: false,
        }];
        db.upsert_mapping("s1", &entries).unwrap();

        let loaded = db.get_mapping("s1").unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].original, "张三");
        assert_eq!(loaded[0].placeholder, "[PERSON_1]");
    }

    #[test]
    fn test_cascade_delete() {
        let db = setup_db();
        db.create_session("s1", "test").unwrap();

        let file = SessionFile {
            id: "f1".into(),
            session_id: "s1".into(),
            source_path: "/p".into(),
            original_path: "/p".into(),
            original_hash: "h".into(),
            markdown_path: None,
            markdown_hash: None,
            conversion_status: ConversionStatus::Pending,
            created_at: "now".into(),
        };
        db.add_file(&file).unwrap();

        db.delete_session("s1").unwrap();
        assert!(db.get_session_files("s1").unwrap().is_empty());
    }

    #[test]
    fn test_capture_results() {
        let db = setup_db();
        db.create_session("s1", "test").unwrap();

        let results = vec![CaptureResult {
            id: "c1".into(),
            session_id: "s1".into(),
            turn_index: 0,
            user_message: "hello".into(),
            ai_message: "world".into(),
            selected: true,
            created_at: "now".into(),
        }];
        db.save_capture_results("s1", &results).unwrap();

        let loaded = db.get_capture_results("s1").unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].user_message, "hello");
        assert_eq!(loaded[0].ai_message, "world");

        db.update_turn_selection("c1", false).unwrap();
        let loaded = db.get_capture_results("s1").unwrap();
        assert!(!loaded[0].selected);
    }

    #[test]
    fn test_file_hash_mapping() {
        let db = setup_db();
        db.create_session("s1", "test").unwrap();

        let entries = vec![MappingEntry {
            id: "m1".into(),
            session_id: "s1".into(),
            original: "test".into(),
            placeholder: "[T_1]".into(),
            category: "TEST".into(),
            confidence: 1.0,
            source: "regex".into(),
            user_modified: false,
        }];
        db.save_file_hash_mapping("hash123", "s1", &entries)
            .unwrap();

        let loaded = db.get_mapping_by_file_hash("hash123").unwrap();
        assert!(loaded.is_some());
        assert_eq!(loaded.unwrap().len(), 1);
    }
}
