use tauri::State;

use crate::db::{CaptureResult, ConversionStatus, MappingEntry, Session, SessionFile, Turn};
use crate::sanitizer::rules::MatchCandidate;
use crate::AppState;

// ---- Session Commands ----

#[tauri::command]
pub fn create_session(state: State<'_, AppState>, name: String) -> Result<Session, String> {
    state
        .session_manager
        .create_session(&name)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_session(state: State<'_, AppState>, session_id: String) -> Result<(), String> {
    state
        .session_manager
        .delete_session(&session_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_sessions(state: State<'_, AppState>) -> Result<Vec<Session>, String> {
    state
        .session_manager
        .list_sessions()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_session(state: State<'_, AppState>, session_id: String) -> Result<Session, String> {
    state
        .session_manager
        .get_session(&session_id)
        .map_err(|e| e.to_string())
}

// ---- File Commands ----

#[tauri::command]
pub fn add_file_to_session(
    state: State<'_, AppState>,
    session_id: String,
    file_path: String,
) -> Result<SessionFile, String> {
    let path = std::path::Path::new(&file_path);
    state
        .session_manager
        .add_file(&session_id, path)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn remove_file(state: State<'_, AppState>, file_id: String) -> Result<(), String> {
    state
        .session_manager
        .remove_file(&file_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_session_files(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<SessionFile>, String> {
    state
        .session_manager
        .get_files(&session_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn convert_session_files(state: State<'_, AppState>, session_id: String) -> Result<(), String> {
    state
        .session_manager
        .convert_files(&session_id)
        .map_err(|e| e.to_string())
}

// ---- Sanitizer Commands ----

#[tauri::command]
pub fn scan_sensitive_info(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<MatchCandidate>, String> {
    let files = state
        .session_manager
        .get_files(&session_id)
        .map_err(|e| e.to_string())?;

    // Collect markdown file paths
    let md_paths: Vec<std::path::PathBuf> = files
        .iter()
        .filter(|f| {
            matches!(f.conversion_status, ConversionStatus::Done) && f.markdown_path.is_some()
        })
        .filter_map(|f| f.markdown_path.as_ref().map(std::path::PathBuf::from))
        .collect();

    let rules_yaml = include_str!("../../../rules.yaml");
    // Pass model directory (not file path) — MlEngine::load joins "model.onnx" internally
    let model_dir_str = if state.model_dir.join("model.onnx").exists() {
        Some(state.model_dir.to_string_lossy().to_string())
    } else {
        None
    };
    let sanitizer = crate::sanitizer::Sanitizer::new(rules_yaml, model_dir_str.as_deref())
        .map_err(|e| e.to_string())?;

    let mut all_candidates = Vec::new();
    let mut all_entries = Vec::new();

    for (_path, scan_result) in sanitizer.scan_files(&md_paths).map_err(|e| e.to_string())? {
        // Build source/confidence lookup from candidates
        let meta: std::collections::HashMap<&str, (&str, f64)> = scan_result
            .candidates
            .iter()
            .map(|c| (c.original.as_str(), (c.source.as_str(), c.confidence)))
            .collect();

        let entries: Vec<MappingEntry> = scan_result
            .mapper
            .entries()
            .into_iter()
            .map(|e| {
                let (src, conf) = meta
                    .get(e.original.as_str())
                    .copied()
                    .unwrap_or(("unknown", 1.0));
                MappingEntry {
                    id: uuid::Uuid::new_v4().to_string(),
                    session_id: session_id.clone(),
                    original: e.original,
                    placeholder: e.placeholder,
                    category: e.category,
                    confidence: conf,
                    source: src.to_string(),
                    user_modified: false,
                }
            })
            .collect();

        all_entries.extend(entries);
        all_candidates.extend(scan_result.candidates);
    }

    // Save all file entries to DB in one batch
    state
        .session_manager
        .save_mapping(&session_id, &all_entries)
        .map_err(|e| e.to_string())?;

    Ok(all_candidates)
}

#[tauri::command]
pub fn validate_mapping(
    state: State<'_, AppState>,
    session_id: String,
    entries: Vec<MappingEntry>,
) -> Result<ValidationResult, String> {
    use crate::sanitizer::mapper::PlaceholderMapper;

    let existing = state
        .session_manager
        .get_mapping(&session_id)
        .map_err(|e| e.to_string())?;

    let existing_json = serde_json::to_value(&existing).map_err(|e| e.to_string())?;
    let mapper = PlaceholderMapper::from_json(&existing_json).map_err(|e| e.to_string())?;

    // Check for conflicts
    let mut conflicts = Vec::new();
    for entry in &entries {
        if mapper.is_placeholder_conflict(&entry.placeholder, &entry.original) {
            conflicts.push(ConflictInfo {
                placeholder: entry.placeholder.clone(),
                existing_original: "unknown".to_string(), // Would need reverse lookup
                new_original: entry.original.clone(),
            });
        }
    }

    Ok(ValidationResult {
        valid: conflicts.is_empty(),
        conflicts,
    })
}

#[derive(serde::Serialize)]
pub struct ValidationResult {
    pub valid: bool,
    pub conflicts: Vec<ConflictInfo>,
}

#[derive(serde::Serialize)]
pub struct ConflictInfo {
    pub placeholder: String,
    pub existing_original: String,
    pub new_original: String,
}

#[derive(serde::Serialize)]
pub struct MaskingResult {
    pub text: String,
    pub output_dir: String,
    pub files: Vec<String>,
}

/// Apply the current mapping to all session files and save masked outputs.
fn apply_mapping_to_files(
    session_manager: &crate::session::SessionManager,
    session_id: &str,
) -> Result<MaskingResult, String> {
    let files = session_manager
        .get_files(session_id)
        .map_err(|e| e.to_string())?;
    let entries = session_manager
        .get_mapping(session_id)
        .map_err(|e| e.to_string())?;

    if entries.is_empty() {
        return Err("no mapping entries found".to_string());
    }

    let entries_json: Vec<serde_json::Value> = entries
        .iter()
        .map(|e| {
            serde_json::json!({
                "original": e.original,
                "placeholder": e.placeholder,
                "category": e.category,
            })
        })
        .collect();
    let mapper = crate::sanitizer::mapper::PlaceholderMapper::from_json(&serde_json::Value::Array(
        entries_json,
    ))
    .map_err(|e| e.to_string())?;

    let mut combined_text = String::new();
    let mut output_files = Vec::new();
    let mut first_output_dir: Option<String> = None;

    for file in &files {
        let Some(ref md_path) = file.markdown_path else {
            continue;
        };
        if !std::path::Path::new(md_path).exists() {
            continue;
        }

        // Use source_path (original file location) if available, fallback to original_path
        let base_path = if file.source_path.is_empty() {
            std::path::Path::new(&file.original_path)
        } else {
            std::path::Path::new(&file.source_path)
        };
        let parent = base_path.parent().unwrap_or(base_path);
        let output_dir = parent.join("脱敏处理");
        std::fs::create_dir_all(&output_dir).map_err(|e| format!("创建脱敏处理目录失败: {}", e))?;

        if first_output_dir.is_none() {
            first_output_dir = Some(output_dir.to_string_lossy().to_string());
        }

        let stem = base_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_string());
        let ext = base_path
            .extension()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "bin".to_string());
        let out_name = format!("{}(脱敏).{}.md", stem, ext);
        let out_path = output_dir.join(&out_name);

        let text = std::fs::read_to_string(md_path).map_err(|e| e.to_string())?;
        let masked = mapper.apply_to_text(&text);
        std::fs::write(&out_path, &masked).map_err(|e| format!("写入脱敏文件失败: {}", e))?;

        combined_text.push_str(&masked);
        combined_text.push('\n');
        output_files.push(out_name);
    }

    Ok(MaskingResult {
        text: combined_text,
        output_dir: first_output_dir.unwrap_or_default(),
        files: output_files,
    })
}

#[tauri::command]
pub fn apply_masking(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<MaskingResult, String> {
    apply_mapping_to_files(&state.session_manager, &session_id)
}

// ---- Masked File Review Commands ----

#[derive(serde::Serialize)]
pub struct MaskedFileInfo {
    pub file_id: String,
    pub original_name: String,
    pub masked_name: String,
    pub masked_path: String,
    pub original_path: String,
}

#[tauri::command]
pub fn get_masked_files(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<MaskedFileInfo>, String> {
    let files = state
        .session_manager
        .get_files(&session_id)
        .map_err(|e| e.to_string())?;

    let mut result = Vec::new();
    for file in &files {
        // Use source_path if available, fallback to original_path
        let base_path = if file.source_path.is_empty() {
            std::path::Path::new(&file.original_path)
        } else {
            std::path::Path::new(&file.source_path)
        };
        let parent = base_path.parent().unwrap_or(base_path);
        let stem = base_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_string());
        let ext = base_path
            .extension()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "bin".to_string());
        let out_name = format!("{}(脱敏).{}.md", stem, ext);
        let out_path = parent.join("脱敏处理").join(&out_name);

        if out_path.exists() {
            result.push(MaskedFileInfo {
                file_id: file.id.clone(),
                original_name: base_path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default(),
                masked_name: out_name,
                masked_path: out_path.to_string_lossy().to_string(),
                original_path: file.source_path.clone(),
            });
        }
    }
    Ok(result)
}

#[tauri::command]
pub fn read_masked_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("读取文件失败: {}", e))
}

#[tauri::command]
pub fn add_sensitive_word(
    session_id: String,
    text: String,
    category: String,
    state: State<'_, AppState>,
) -> Result<MaskingResult, String> {
    if text.trim().is_empty() {
        return Err("文本不能为空".to_string());
    }

    // Get current mapping
    let mut entries = state
        .session_manager
        .get_mapping(&session_id)
        .map_err(|e| e.to_string())?;

    // Check if already mapped
    if entries.iter().any(|e| e.original == text) {
        return Err(format!("'{}' 已在映射表中", text));
    }

    // Generate next placeholder
    let prefix = if category.is_empty() {
        "CUSTOM"
    } else {
        &category
    };
    let existing_count = entries
        .iter()
        .filter(|e| e.placeholder.starts_with(&format!("[{}_", prefix)))
        .count();
    let placeholder = format!("[{}_{}]", prefix, existing_count + 1);

    entries.push(MappingEntry {
        id: uuid::Uuid::new_v4().to_string(),
        session_id: session_id.clone(),
        original: text.clone(),
        placeholder: placeholder.clone(),
        category: category.clone(),
        confidence: 1.0,
        source: "manual".to_string(),
        user_modified: false,
    });

    // Save updated mapping
    state
        .session_manager
        .save_mapping(&session_id, &entries)
        .map_err(|e| e.to_string())?;

    // Re-apply masking to all files
    apply_mapping_to_files(&state.session_manager, &session_id)
}

#[tauri::command]
pub fn remove_placeholder(
    session_id: String,
    placeholder: String,
    state: State<'_, AppState>,
) -> Result<MaskingResult, String> {
    // Get current mapping
    let mut entries = state
        .session_manager
        .get_mapping(&session_id)
        .map_err(|e| e.to_string())?;

    // Find and remove the entry
    let before = entries.len();
    entries.retain(|e| e.placeholder != placeholder);
    if entries.len() == before {
        return Err(format!("未找到占位符 {}", placeholder));
    }

    // Save updated mapping
    state
        .session_manager
        .save_mapping(&session_id, &entries)
        .map_err(|e| e.to_string())?;

    // Re-apply masking to all files
    apply_mapping_to_files(&state.session_manager, &session_id)
}

// ---- Capture Result Commands ----

#[tauri::command]
pub fn save_capture_results(
    state: State<'_, AppState>,
    session_id: String,
    turns: Vec<Turn>,
) -> Result<(), String> {
    state
        .session_manager
        .save_results(&session_id, &turns)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_capture_results(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<CaptureResult>, String> {
    state
        .session_manager
        .get_results(&session_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_turn_selection(
    state: State<'_, AppState>,
    turn_id: String,
    selected: bool,
) -> Result<(), String> {
    state
        .session_manager
        .update_turn_selection(&turn_id, selected)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn generate_final_output(
    state: State<'_, AppState>,
    session_id: String,
    masked: bool,
) -> Result<String, String> {
    state
        .session_manager
        .generate_final_output(&session_id, masked)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reverse_masking(state: State<'_, AppState>, session_id: String) -> Result<String, String> {
    state
        .session_manager
        .generate_final_output(&session_id, false)
        .map_err(|e| e.to_string())
}

// ---- Import & Restore Commands ----

#[derive(serde::Serialize)]
pub struct RestoreResult {
    pub text: String,
    pub mapping_count: usize,
}

/// Restore placeholders in report text using the session's mapping.
#[tauri::command]
pub fn restore_report(
    session_id: String,
    text: String,
    state: State<'_, AppState>,
) -> Result<RestoreResult, String> {
    let entries = state
        .session_manager
        .get_mapping(&session_id)
        .map_err(|e| e.to_string())?;

    if entries.is_empty() {
        return Err("该会话没有脱敏映射记录，无法恢复".to_string());
    }

    // Build mapper from entries
    let entries_json: Vec<serde_json::Value> = entries
        .iter()
        .map(|e| {
            serde_json::json!({
                "original": e.original,
                "placeholder": e.placeholder,
                "category": e.category,
            })
        })
        .collect();
    let mapper = crate::sanitizer::mapper::PlaceholderMapper::from_json(&serde_json::Value::Array(
        entries_json,
    ))
    .map_err(|e| e.to_string())?;

    let restored = mapper.restore_text(&text);
    Ok(RestoreResult {
        text: restored,
        mapping_count: entries.len(),
    })
}

/// Save restored text to a result file next to the original documents.
#[tauri::command]
pub fn save_restored(
    session_id: String,
    text: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    // Get session info to determine save location
    let files = state
        .session_manager
        .get_files(&session_id)
        .map_err(|e| e.to_string())?;

    // Save to the first original file's directory under 脱敏处理/还原结果/
    if let Some(file) = files.first() {
        let orig_path = std::path::Path::new(&file.original_path);
        let parent = orig_path.parent().unwrap_or(orig_path);
        let output_dir = parent.join("脱敏处理").join("还原结果");
        std::fs::create_dir_all(&output_dir).map_err(|e| format!("创建目录失败: {}", e))?;

        let session = state
            .session_manager
            .get_session(&session_id)
            .map_err(|e| e.to_string())?;
        let safe_name = session.name.replace(
            |c: char| !c.is_alphanumeric() && c != ' ' && c != '-' && c != '_',
            "",
        );
        let out_path = output_dir.join(format!("{}-还原结果.md", safe_name));
        std::fs::write(&out_path, &text).map_err(|e| format!("保存文件失败: {}", e))?;
        Ok(out_path.to_string_lossy().to_string())
    } else {
        Err("会话中没有文件记录".to_string())
    }
}

// ---- Model Management Commands ----

#[derive(serde::Serialize)]
pub struct ModelStatus {
    pub available: bool,
    pub model_dir: String,
    pub files: Vec<String>,
}

#[tauri::command]
pub fn get_model_status(state: State<'_, AppState>) -> Result<ModelStatus, String> {
    let model_dir = &state.model_dir;
    let mut files = Vec::new();
    if model_dir.exists() {
        if let Ok(entries) = std::fs::read_dir(model_dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    files.push(name.to_string());
                }
            }
        }
    }
    let has_model = files.iter().any(|f| f == "model.onnx");
    let has_tokenizer = files.iter().any(|f| f == "tokenizer.json");

    Ok(ModelStatus {
        available: has_model && has_tokenizer,
        model_dir: model_dir.to_string_lossy().to_string(),
        files,
    })
}

#[tauri::command]
pub async fn download_model(state: State<'_, AppState>) -> Result<String, String> {
    // Clone path before async to release state borrow
    let model_dir_str = state.model_dir.to_string_lossy().to_string();
    let engine = crate::sanitizer::ml::MlEngine::load(Some(&model_dir_str));

    if engine.available {
        return Ok("model already available".to_string());
    }

    engine.download().await.map_err(|e| e.to_string())?;
    Ok("model downloaded successfully".to_string())
}

/// Open a file with the system default application (e.g. for reviewing masked files).
#[tauri::command]
pub fn open_file(path: String) -> Result<(), String> {
    // Use xdg-open on Linux, open on macOS, cmd /c start on Windows
    #[cfg(target_os = "linux")]
    let result = std::process::Command::new("xdg-open")
        .arg(&path)
        .spawn()
        .map_err(|e| format!("打开文件失败: {}", e));
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open")
        .arg(&path)
        .spawn()
        .map_err(|e| format!("打开文件失败: {}", e));
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("cmd")
        .args(["/c", "start", "", &path])
        .spawn()
        .map_err(|e| format!("打开文件失败: {}", e));

    let _ = result?.wait();
    Ok(())
}

/// Reset entire environment: clear all DB data and workspace files.
#[tauri::command]
pub fn reset_environment(state: State<'_, AppState>) -> Result<(), String> {
    state
        .session_manager
        .reset_environment()
        .map_err(|e| e.to_string())
}
