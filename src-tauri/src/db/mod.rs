pub mod sqlite;
pub use sqlite::SqliteDatabase;

use serde::{Deserialize, Serialize};

/// Session represents a processing task grouping related files and results.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Status of a file's conversion to markdown.
/// Always serialized as a plain string for frontend compatibility.
#[derive(Debug, Clone, PartialEq)]
pub enum ConversionStatus {
    Pending,
    Converting,
    Done,
    Error(String),
}

impl serde::Serialize for ConversionStatus {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let s = match self {
            Self::Pending => "Pending",
            Self::Converting => "Converting",
            Self::Done => "Done",
            Self::Error(msg) => return serializer.serialize_str(&format!("Error:{}", msg)),
        };
        serializer.serialize_str(s)
    }
}

impl<'de> serde::Deserialize<'de> for ConversionStatus {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        match s.as_str() {
            "Pending" => Ok(Self::Pending),
            "Converting" => Ok(Self::Converting),
            "Done" => Ok(Self::Done),
            _ => Ok(Self::Error(s.trim_start_matches("Error:").to_string())),
        }
    }
}

/// A file associated with a session, tracking its conversion state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionFile {
    pub id: String,
    pub session_id: String,
    pub source_path: String,
    pub original_path: String,
    pub original_hash: String,
    pub markdown_path: Option<String>,
    pub markdown_hash: Option<String>,
    pub conversion_status: ConversionStatus,
    pub created_at: String,
}

/// A single mapping entry from original text to placeholder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappingEntry {
    pub id: String,
    pub session_id: String,
    pub original: String,
    pub placeholder: String,
    pub category: String,
    pub confidence: f64,
    pub source: String,
    pub user_modified: bool,
}

/// A single turn in an AI conversation (user message + AI response).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Turn {
    pub turn_index: usize,
    pub user_message: String,
    pub ai_message: String,
}

/// A captured result with selection state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureResult {
    pub id: String,
    pub session_id: String,
    pub turn_index: usize,
    pub user_message: String,
    pub ai_message: String,
    pub selected: bool,
    pub created_at: String,
}

/// Core database operations trait.
pub trait Database: Send + Sync {
    fn init(&self) -> anyhow::Result<()>;
    fn reset_all(&self) -> anyhow::Result<()>;
    fn create_session(&self, id: &str, name: &str) -> anyhow::Result<()>;
    fn delete_session(&self, id: &str) -> anyhow::Result<()>;
    fn list_sessions(&self) -> anyhow::Result<Vec<Session>>;
    fn get_session(&self, id: &str) -> anyhow::Result<Session>;

    fn add_file(&self, file: &SessionFile) -> anyhow::Result<()>;
    fn remove_file(&self, file_id: &str) -> anyhow::Result<()>;
    fn get_session_files(&self, session_id: &str) -> anyhow::Result<Vec<SessionFile>>;
    fn update_file_conversion(
        &self,
        file_id: &str,
        md_path: &str,
        md_hash: &str,
        status: ConversionStatus,
    ) -> anyhow::Result<()>;

    fn upsert_mapping(&self, session_id: &str, entries: &[MappingEntry]) -> anyhow::Result<()>;
    fn get_mapping(&self, session_id: &str) -> anyhow::Result<Vec<MappingEntry>>;
    fn delete_mapping(&self, session_id: &str) -> anyhow::Result<()>;

    fn save_capture_results(
        &self,
        session_id: &str,
        results: &[CaptureResult],
    ) -> anyhow::Result<()>;
    fn get_capture_results(&self, session_id: &str) -> anyhow::Result<Vec<CaptureResult>>;
    fn update_turn_selection(&self, turn_id: &str, selected: bool) -> anyhow::Result<()>;

    fn get_mapping_by_file_hash(
        &self,
        file_hash: &str,
    ) -> anyhow::Result<Option<Vec<MappingEntry>>>;
    fn save_file_hash_mapping(
        &self,
        file_hash: &str,
        session_id: &str,
        entries: &[MappingEntry],
    ) -> anyhow::Result<()>;
}
