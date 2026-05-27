use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

/// Supported file extensions for conversion.
const SUPPORTED_EXTENSIONS: &[&str] = &[
    "pdf", "docx", "doc", "xlsx", "xls", "pptx", "txt", "html", "htm", "md", "rtf", "csv", "tsv",
];

pub struct FileHandler {
    workspace_root: PathBuf,
}

impl FileHandler {
    pub fn new(workspace_root: PathBuf) -> Self {
        Self { workspace_root }
    }

    /// Create workspace subdirectories for a session.
    pub fn create_workspace(&self, session_id: &str) -> Result<PathBuf> {
        let dir = self.workspace_root.join(session_id);
        let originals = dir.join("originals");
        let markdowns = dir.join("markdowns");
        let output = dir.join("output");
        std::fs::create_dir_all(&originals)
            .with_context(|| format!("failed to create originals dir: {:?}", originals))?;
        std::fs::create_dir_all(&markdowns)
            .with_context(|| format!("failed to create markdowns dir: {:?}", markdowns))?;
        std::fs::create_dir_all(&output)
            .with_context(|| format!("failed to create output dir: {:?}", output))?;
        Ok(dir)
    }

    /// Get the markdown output directory for a session.
    pub fn markdown_dir(&self, session_id: &str) -> PathBuf {
        self.workspace_root.join(session_id).join("markdowns")
    }

    /// Get the output directory for a session.
    pub fn output_dir(&self, session_id: &str) -> PathBuf {
        self.workspace_root.join(session_id).join("output")
    }

    /// Copy a source file to the session's originals directory.
    /// Returns the destination path.
    pub fn copy_to_workspace(&self, source: &Path, session_id: &str) -> Result<PathBuf> {
        let originals = self.workspace_root.join(session_id).join("originals");
        std::fs::create_dir_all(&originals)?;

        let filename = source.file_name().context("invalid source file path")?;
        let dest = originals.join(filename);

        // Canonicalize to prevent directory traversal
        let canonical_source = source
            .canonicalize()
            .context("failed to canonicalize source path")?;
        std::fs::copy(&canonical_source, &dest)
            .with_context(|| format!("failed to copy {:?} to {:?}", canonical_source, dest))?;

        Ok(dest)
    }

    /// Compute SHA-256 hash of a file.
    pub fn compute_hash(&self, path: &Path) -> Result<String> {
        let mut file =
            std::fs::File::open(path).with_context(|| format!("failed to open {:?}", path))?;
        let mut hasher = Sha256::new();
        let mut buffer = [0; 8192];
        loop {
            let bytes_read = file
                .read(&mut buffer)
                .with_context(|| format!("failed to read {:?}", path))?;
            if bytes_read == 0 {
                break;
            }
            hasher.update(&buffer[..bytes_read]);
        }
        Ok(format!("{:x}", hasher.finalize()))
    }

    /// Check if a file extension is in the supported list.
    pub fn is_format_supported(path: &Path) -> bool {
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| SUPPORTED_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
            .unwrap_or(false)
    }

    /// Get all markdown files in a session's markdown directory.
    /// Delete and recreate the entire workspace directory.
    pub fn clear_all(&self) -> Result<()> {
        if self.workspace_root.exists() {
            std::fs::remove_dir_all(&self.workspace_root)
                .context("failed to remove workspace root")?;
        }
        std::fs::create_dir_all(&self.workspace_root)
            .context("failed to recreate workspace root")?;
        Ok(())
    }

    pub fn get_markdown_files(&self, session_id: &str) -> Result<Vec<PathBuf>> {
        let md_dir = self.markdown_dir(session_id);
        if !md_dir.exists() {
            return Ok(Vec::new());
        }
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&md_dir).context("failed to read markdown directory")? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("md") {
                files.push(path);
            }
        }
        files.sort();
        Ok(files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_support() {
        assert!(FileHandler::is_format_supported(Path::new("doc.pdf")));
        assert!(FileHandler::is_format_supported(Path::new("doc.docx")));
        assert!(FileHandler::is_format_supported(Path::new("doc.txt")));
        assert!(!FileHandler::is_format_supported(Path::new("doc.exe")));
        assert!(!FileHandler::is_format_supported(Path::new("doc")));
    }

    #[test]
    fn test_compute_hash() {
        let dir = std::env::temp_dir().join("cloudsafe_test_hash");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.txt");
        std::fs::write(&path, "hello world").unwrap();

        let fh = FileHandler::new(dir.clone());
        let hash = fh.compute_hash(&path).unwrap();
        // SHA-256 of "hello world"
        assert_eq!(
            hash,
            "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9"
        );

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn test_copy_and_workspace() {
        let workspace = std::env::temp_dir().join("cloudsafe_test_ws");
        let fh = FileHandler::new(workspace.clone());

        // Create a test source file
        let src_dir = std::env::temp_dir().join("cloudsafe_test_src");
        std::fs::create_dir_all(&src_dir).unwrap();
        let src = src_dir.join("test.pdf");
        std::fs::write(&src, "test content").unwrap();

        let session_id = "test-session-copy";
        fh.create_workspace(session_id).unwrap();
        let dest = fh.copy_to_workspace(&src, session_id).unwrap();
        assert!(dest.exists());
        assert_eq!(dest.file_name().unwrap(), "test.pdf");

        std::fs::remove_dir_all(workspace).ok();
        std::fs::remove_dir_all(src_dir).ok();
    }
}
