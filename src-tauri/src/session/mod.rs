use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use uuid::Uuid;

use crate::converter;
use crate::db::{
    CaptureResult, ConversionStatus, Database, MappingEntry, Session, SessionFile, Turn,
};
use crate::file_handler::FileHandler;

/// Manages session lifecycle: create, delete, file management, conversion, persistence.
pub struct SessionManager {
    db: Arc<dyn Database>,
    file_handler: FileHandler,
}

impl SessionManager {
    pub fn new(db: Arc<dyn Database>, file_handler: FileHandler) -> Self {
        Self { db, file_handler }
    }

    pub fn create_session(&self, name: &str) -> Result<Session> {
        let id = Uuid::new_v4().to_string();
        self.db.create_session(&id, name)?;
        self.file_handler.create_workspace(&id)?;
        self.db.get_session(&id)
    }

    pub fn delete_session(&self, session_id: &str) -> Result<()> {
        // DB cascade deletes will clean up files, mappings, results
        self.db.delete_session(session_id)?;
        // Clean up workspace files on disk
        let ws_dir = self.file_handler.create_workspace(session_id)?;
        std::fs::remove_dir_all(&ws_dir).ok();
        Ok(())
    }

    pub fn list_sessions(&self) -> Result<Vec<Session>> {
        self.db.list_sessions()
    }

    pub fn get_session(&self, session_id: &str) -> Result<Session> {
        self.db.get_session(session_id)
    }

    /// Get the output directory for a session (for masked files).
    pub fn output_dir(&self, session_id: &str) -> PathBuf {
        self.file_handler.output_dir(session_id)
    }

    pub fn add_file(&self, session_id: &str, file_path: &std::path::Path) -> Result<SessionFile> {
        let path = file_path
            .canonicalize()
            .context("failed to canonicalize file path")?;
        if !path.is_file() {
            anyhow::bail!("not a valid file: {:?}", path);
        }
        if !FileHandler::is_format_supported(&path) {
            anyhow::bail!("unsupported file format: {:?}", path);
        }

        let id = Uuid::new_v4().to_string();
        let hash = self.file_handler.compute_hash(&path)?;
        let source_path_str = path.to_string_lossy().to_string();

        // Copy to workspace
        let original_path = self.file_handler.copy_to_workspace(&path, session_id)?;

        let file = SessionFile {
            id,
            session_id: session_id.to_string(),
            source_path: source_path_str,
            original_path: original_path.to_string_lossy().to_string(),
            original_hash: hash,
            markdown_path: None,
            markdown_hash: None,
            conversion_status: ConversionStatus::Pending,
            created_at: chrono::Utc::now().to_rfc3339(),
        };

        self.db.add_file(&file)?;
        Ok(file)
    }

    pub fn remove_file(&self, file_id: &str) -> Result<()> {
        self.db.remove_file(file_id)
    }

    pub fn get_files(&self, session_id: &str) -> Result<Vec<SessionFile>> {
        self.db.get_session_files(session_id)
    }

    /// Convert all pending session files to text using the built-in Rust converter.
    pub fn convert_files(&self, session_id: &str) -> Result<()> {
        let files = self.db.get_session_files(session_id)?;
        let md_dir = self.file_handler.markdown_dir(session_id);
        let output_dir = self.file_handler.output_dir(session_id);
        std::fs::create_dir_all(&md_dir)?;
        std::fs::create_dir_all(&output_dir)?;

        for file in &files {
            if file.conversion_status == ConversionStatus::Done {
                continue;
            }

            self.db
                .update_file_conversion(&file.id, "", "", ConversionStatus::Converting)?;

            let input_path = std::path::Path::new(&file.original_path);
            let stem = input_path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| file.id.clone());
            let output_path = md_dir.join(format!("{}.md", stem));

            match converter::convert_to_text(input_path) {
                Ok(text) => {
                    std::fs::write(&output_path, &text)
                        .context("failed to write converted file")?;
                    let md_hash = self.file_handler.compute_hash(&output_path)?;
                    self.db.update_file_conversion(
                        &file.id,
                        &output_path.to_string_lossy(),
                        &md_hash,
                        ConversionStatus::Done,
                    )?;
                }
                Err(e) => {
                    self.db.update_file_conversion(
                        &file.id,
                        "",
                        "",
                        ConversionStatus::Error(e.to_string()),
                    )?;
                }
            }
        }
        Ok(())
    }

    pub fn save_mapping(&self, session_id: &str, entries: &[MappingEntry]) -> Result<()> {
        self.db.upsert_mapping(session_id, entries)
    }

    pub fn get_mapping(&self, session_id: &str) -> Result<Vec<MappingEntry>> {
        self.db.get_mapping(session_id)
    }

    /// Reset entire environment: clear all DB data and workspace files.
    pub fn reset_environment(&self) -> Result<()> {
        self.db.reset_all()?;
        self.file_handler.clear_all()?;
        Ok(())
    }

    pub fn save_results(&self, session_id: &str, turns: &[Turn]) -> Result<()> {
        let results: Vec<CaptureResult> = turns
            .iter()
            .map(|t| CaptureResult {
                id: Uuid::new_v4().to_string(),
                session_id: session_id.to_string(),
                turn_index: t.turn_index,
                user_message: t.user_message.clone(),
                ai_message: t.ai_message.clone(),
                selected: true,
                created_at: chrono::Utc::now().to_rfc3339(),
            })
            .collect();
        self.db.save_capture_results(session_id, &results)
    }

    pub fn get_results(&self, session_id: &str) -> Result<Vec<CaptureResult>> {
        self.db.get_capture_results(session_id)
    }

    pub fn update_turn_selection(&self, turn_id: &str, selected: bool) -> Result<()> {
        self.db.update_turn_selection(turn_id, selected)
    }

    /// Generate final output — either masked text or unmasked (restored).
    pub fn generate_final_output(&self, session_id: &str, masked: bool) -> Result<String> {
        use crate::sanitizer::mapper::PlaceholderMapper;

        let results = self.db.get_capture_results(session_id)?;
        let selected: Vec<&CaptureResult> = results.iter().filter(|r| r.selected).collect();

        if selected.is_empty() {
            anyhow::bail!("no turns selected");
        }

        // Combine selected turns
        let mut combined = String::new();
        for turn in &selected {
            combined.push_str(&turn.user_message);
            combined.push('\n');
            combined.push_str(&turn.ai_message);
            combined.push('\n');
        }

        if masked {
            return Ok(combined);
        }

        // Restore using mapping
        let mapping_entries = self.db.get_mapping(session_id)?;
        if mapping_entries.is_empty() {
            return Ok(combined);
        }

        // Build JSON value for deserialization
        let entries_json: Vec<serde_json::Value> = mapping_entries
            .iter()
            .map(|e| {
                serde_json::json!({
                    "original": e.original,
                    "placeholder": e.placeholder,
                    "category": e.category,
                })
            })
            .collect();
        let json_value = serde_json::Value::Array(entries_json);

        let mapper = PlaceholderMapper::from_json(&json_value)
            .context("failed to build mapper from saved entries")?;
        let restored = mapper.restore_text(&combined);
        Ok(restored)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::sqlite::SqliteDatabase;
    use std::sync::Arc;

    fn setup_manager() -> SessionManager {
        let db = Arc::new(SqliteDatabase::new(std::path::Path::new(":memory:")).unwrap());
        db.init().unwrap();
        let ws = std::env::temp_dir().join("cloudsafe_test_sm");
        let fh = FileHandler::new(ws);
        SessionManager::new(db, fh)
    }

    #[test]
    fn test_session_lifecycle() {
        let sm = setup_manager();

        let session = sm.create_session("test").unwrap();
        assert_eq!(session.name, "test");

        let sessions = sm.list_sessions().unwrap();
        assert_eq!(sessions.len(), 1);

        sm.delete_session(&session.id).unwrap();
        assert!(sm.list_sessions().unwrap().is_empty());
    }

    #[test]
    fn test_add_remove_file() {
        let sm = setup_manager();
        let session = sm.create_session("test").unwrap();

        let dir = std::env::temp_dir().join("cloudsafe_test_sm_file");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.txt");
        std::fs::write(&path, "hello").unwrap();

        let file = sm.add_file(&session.id, &path).unwrap();
        assert_eq!(file.original_hash.len(), 64);

        let files = sm.get_files(&session.id).unwrap();
        assert_eq!(files.len(), 1);

        sm.remove_file(&file.id).unwrap();
        assert!(sm.get_files(&session.id).unwrap().is_empty());

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn test_generate_final_output() {
        let sm = setup_manager();
        let session = sm.create_session("test").unwrap();

        let turns = vec![Turn {
            turn_index: 0,
            user_message: "hello".into(),
            ai_message: "world".into(),
        }];
        sm.save_results(&session.id, &turns).unwrap();

        let output = sm.generate_final_output(&session.id, true).unwrap();
        assert!(output.contains("hello"));
        assert!(output.contains("world"));

        let output2 = sm.generate_final_output(&session.id, false).unwrap();
        assert!(output2.contains("hello"));
    }
}
