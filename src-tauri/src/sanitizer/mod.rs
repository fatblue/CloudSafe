pub mod mapper;
pub mod merger;
pub mod ml;
pub mod rules;

use mapper::PlaceholderMapper;
use merger::Merger;
use ml::MlEngine;
use rules::{MatchCandidate, RuleSet};

/// The Sanitizer orchestrates the full PII scanning and masking pipeline:
/// ML NER (primary for unstructured entities like names, orgs, locations)
/// → regex rules (fallback for structured data like phones, emails, IDs)
/// → merge → map placeholders.
pub struct Sanitizer {
    rule_set: RuleSet,
    ml_engine: MlEngine,
    merger: Merger,
}

/// Result of a sanitizer scan containing candidates and a configured mapper.
pub struct ScanResult {
    pub candidates: Vec<MatchCandidate>,
    pub mapper: PlaceholderMapper,
}

impl Sanitizer {
    /// Create a new Sanitizer.
    /// rules_yaml: YAML string defining regex rules.
    /// model_path: optional path to ONNX NER model.
    pub fn new(rules_yaml: &str, model_path: Option<&str>) -> anyhow::Result<Self> {
        let rule_set = RuleSet::from_yaml(rules_yaml)?;
        let ml_engine = MlEngine::load(model_path);
        let merger = Merger::new(0.5);

        Ok(Self {
            rule_set,
            ml_engine,
            merger,
        })
    }

    /// Run the full scan pipeline on a text.
    /// 1. ML NER (primary — detects names, orgs, locations via ONNX model)
    /// 2. Regex rules (fallback — structured data: phones, emails, IDs)
    /// 3. Merge and deduplicate
    /// 4. Build placeholder mapper
    pub fn scan(&self, text: &str) -> ScanResult {
        // Step 1: regex rules
        let mut candidates = self.rule_set.scan(text);

        // Step 2: ML NER (if available)
        let ml_candidates = self.ml_engine.predict(text, &[], 0.7);
        candidates.extend(ml_candidates);

        // Step 3: Filter and merge
        let merged = self.merger.merge(candidates);

        // Step 4: Build placeholder mapper
        let mut mapper = PlaceholderMapper::new();
        for c in &merged {
            mapper.register(&c.original, &c.replacement_prefix);
        }

        ScanResult {
            candidates: merged,
            mapper,
        }
    }

    /// Get all markdown text files and run scan across combined content.
    pub fn scan_files(
        &self,
        files: &[std::path::PathBuf],
    ) -> anyhow::Result<Vec<(std::path::PathBuf, ScanResult)>> {
        let mut results = Vec::new();
        for path in files {
            let text = std::fs::read_to_string(path)?;
            let scan_result = self.scan(&text);
            results.push((path.clone(), scan_result));
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn test_rules() -> &'static str {
        r#"
rules:
  - id: "cn_mobile"
    name: "手机号码"
    pattern: '\b1[3-9]\d{9}\b'
    category: "PHONE_NUMBER"
    replacement_prefix: "PHONE"
  - id: "email"
    name: "电子邮箱"
    pattern: '\b[\w._%+-]+@[\w.-]+\.\w{2,}\b'
    category: "EMAIL"
    replacement_prefix: "EMAIL"
"#
    }

    #[test]
    fn test_full_pipeline() {
        let sanitizer = Sanitizer::new(test_rules(), None).unwrap();
        let text = "联系人张三，电话13800138000，邮箱test@example.com";

        let result = sanitizer.scan(text);

        // Should find phone and email via regex
        assert!(
            result
                .candidates
                .iter()
                .any(|c| c.category == "PHONE_NUMBER"),
            "should find phone"
        );
        assert!(
            result.candidates.iter().any(|c| c.category == "EMAIL"),
            "should find email"
        );

        // Mapper should have registered both
        let masked = result.mapper.apply_to_text(text);
        assert!(
            masked.contains("[PHONE_1]"),
            "phone should be masked: {}",
            masked
        );
        assert!(
            masked.contains("[EMAIL_1]"),
            "email should be masked: {}",
            masked
        );
        // "张三" was not caught by regex (no PERSON rule) so it should remain
        assert!(masked.contains("张三"), "name should remain");

        // Restore should work
        let restored = result.mapper.restore_text(&masked);
        assert_eq!(restored, text);
    }

    #[test]
    fn test_scan_files() {
        let sanitizer = Sanitizer::new(test_rules(), None).unwrap();

        let dir = std::env::temp_dir().join("cloudsafe_test_scan");
        std::fs::create_dir_all(&dir).unwrap();

        let path = dir.join("test.md");
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all("电话13800138000".as_bytes()).unwrap();

        let results = sanitizer.scan_files(&[path]).unwrap();
        assert_eq!(results.len(), 1);
        assert!(!results[0].1.candidates.is_empty());

        std::fs::remove_dir_all(dir).ok();
    }
}
