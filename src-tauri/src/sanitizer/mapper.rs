use std::collections::HashMap;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

/// Manages forward (original→placeholder) and reverse (placeholder→original) mappings.
/// Generates stable placeholders in the format `[CATEGORY_N]`.
pub struct PlaceholderMapper {
    forward: HashMap<String, String>,
    reverse: HashMap<String, String>,
    counters: HashMap<String, u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappingEntry {
    pub original: String,
    pub placeholder: String,
    pub category: String,
}

impl PlaceholderMapper {
    pub fn new() -> Self {
        Self {
            forward: HashMap::new(),
            reverse: HashMap::new(),
            counters: HashMap::new(),
        }
    }

    /// Register an entity. If already mapped, returns the existing placeholder.
    pub fn register(&mut self, original: &str, category: &str) -> String {
        if let Some(placeholder) = self.forward.get(original) {
            return placeholder.clone();
        }
        let counter = self.counters.entry(category.to_string()).or_insert(0);
        *counter += 1;
        let placeholder = format!("[{}_{}]", category, counter);
        self.forward
            .insert(original.to_string(), placeholder.clone());
        self.reverse
            .insert(placeholder.clone(), original.to_string());
        placeholder
    }

    /// Register with a user-specified placeholder. Fails if placeholder conflicts with a different original.
    pub fn register_with_placeholder(&mut self, original: &str, placeholder: &str) -> Result<()> {
        if self.is_placeholder_conflict(placeholder, original) {
            bail!(
                "placeholder '{}' already mapped to a different original",
                placeholder
            );
        }
        // If original already had a different placeholder, remove old reverse mapping
        if let Some(old_placeholder) = self.forward.get(original) {
            self.reverse.remove(old_placeholder);
        }
        // If placeholder was mapped to a different original, remove old forward mapping
        if let Some(old_original) = self.reverse.get(placeholder) {
            self.forward.remove(old_original);
        }
        self.forward
            .insert(original.to_string(), placeholder.to_string());
        self.reverse
            .insert(placeholder.to_string(), original.to_string());
        Ok(())
    }

    /// Check if a placeholder is already used for a different original.
    pub fn is_placeholder_conflict(&self, placeholder: &str, original: &str) -> bool {
        self.reverse
            .get(placeholder)
            .is_some_and(|existing| existing != original)
    }

    /// Apply mappings to text. Replaces longest matches first to prevent partial replacement.
    pub fn apply_to_text(&self, text: &str) -> String {
        let mut replacements: Vec<(&str, &str)> = self
            .forward
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        // Sort by original length descending to avoid "San" replacing part of "Zhang San"
        replacements.sort_by_key(|b| std::cmp::Reverse(b.0.len()));

        let mut result = text.to_string();
        for (original, placeholder) in replacements {
            result = result.replace(original, placeholder);
        }
        result
    }

    /// Reverse: replace all placeholders with their original values.
    pub fn restore_text(&self, text: &str) -> String {
        // Sort by placeholder length descending for safe replacement
        let mut replacements: Vec<(&str, &str)> = self
            .reverse
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        replacements.sort_by_key(|b| std::cmp::Reverse(b.0.len()));

        let mut result = text.to_string();
        for (placeholder, original) in replacements {
            result = result.replace(placeholder, original);
        }
        result
    }

    /// Get all entries as (original, placeholder, category).
    pub fn entries(&self) -> Vec<MappingEntry> {
        // Build a reverse category lookup from placeholder -> category
        let placeholder_cat: HashMap<&str, &str> = self
            .forward
            .values()
            .map(|ph| {
                let cat = ph
                    .trim_start_matches('[')
                    .split('_')
                    .next()
                    .unwrap_or("UNKNOWN");
                (ph.as_str(), cat)
            })
            .collect();

        self.forward
            .iter()
            .map(|(orig, ph)| MappingEntry {
                original: orig.clone(),
                placeholder: ph.clone(),
                category: placeholder_cat
                    .get(ph.as_str())
                    .unwrap_or(&"UNKNOWN")
                    .to_string(),
            })
            .collect()
    }

    /// Serialize mapping to JSON.
    pub fn to_json(&self) -> Result<serde_json::Value> {
        let entries = self.entries();
        serde_json::to_value(&entries).context("failed to serialize mapping")
    }

    /// Deserialize mapping from JSON.
    pub fn from_json(value: &serde_json::Value) -> Result<Self> {
        let entries: Vec<MappingEntry> =
            serde_json::from_value(value.clone()).context("failed to deserialize mapping")?;
        let mut mapper = Self::new();
        for entry in &entries {
            // Track counters
            let counter_str = entry
                .placeholder
                .trim_start_matches('[')
                .trim_end_matches(']')
                .split('_')
                .next_back()
                .unwrap_or("0");
            if let Ok(n) = counter_str.parse::<u32>() {
                let cat = entry
                    .placeholder
                    .trim_start_matches('[')
                    .split('_')
                    .next()
                    .unwrap_or("UNKNOWN");
                let current = mapper.counters.entry(cat.to_string()).or_insert(0);
                if n > *current {
                    *current = n;
                }
            }
            mapper
                .forward
                .insert(entry.original.clone(), entry.placeholder.clone());
            mapper
                .reverse
                .insert(entry.placeholder.clone(), entry.original.clone());
        }
        Ok(mapper)
    }
}

impl Default for PlaceholderMapper {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_and_apply() {
        let mut mapper = PlaceholderMapper::new();
        let p1 = mapper.register("张三", "PERSON");
        assert_eq!(p1, "[PERSON_1]");
        let p2 = mapper.register("李四", "PERSON");
        assert_eq!(p2, "[PERSON_2]");

        let text = "张三和李四是朋友";
        let masked = mapper.apply_to_text(text);
        assert_eq!(masked, "[PERSON_1]和[PERSON_2]是朋友");
    }

    #[test]
    fn test_existing_entity_returns_same_placeholder() {
        let mut mapper = PlaceholderMapper::new();
        let p1 = mapper.register("张三", "PERSON");
        let p2 = mapper.register("张三", "PERSON");
        assert_eq!(p1, p2);
    }

    #[test]
    fn test_restore_text() {
        let mut mapper = PlaceholderMapper::new();
        mapper.register("张三", "PERSON");
        mapper.register("北京", "LOCATION");

        let masked = "[PERSON_1]住在[LOCATION_1]";
        let restored = mapper.restore_text(masked);
        assert_eq!(restored, "张三住在北京");
    }

    #[test]
    fn test_longest_match_first() {
        let mut mapper = PlaceholderMapper::new();
        mapper.register("张三", "PERSON");
        mapper.register("张", "PERSON");

        let text = "张三的姓是张";
        let masked = mapper.apply_to_text(text);
        // "张三" (2 chars) should match before "张" (1 char)
        assert_eq!(masked, "[PERSON_1]的姓是[PERSON_2]");
    }

    #[test]
    fn test_conflict_detection() {
        let mut mapper = PlaceholderMapper::new();
        mapper.register("张三", "PERSON");
        // Registering same placeholder for different original should not conflict if not explicitly set
        assert!(!mapper.is_placeholder_conflict("[PERSON_1]", "张三"));
        assert!(mapper.is_placeholder_conflict("[PERSON_1]", "李四"));
    }

    #[test]
    fn test_register_with_placeholder() {
        let mut mapper = PlaceholderMapper::new();
        mapper
            .register_with_placeholder("张三", "[CUSTOM_1]")
            .unwrap();
        assert!(mapper
            .register_with_placeholder("李四", "[CUSTOM_1]")
            .is_err());

        let text = "张三是朋友";
        assert_eq!(mapper.apply_to_text(text), "[CUSTOM_1]是朋友");
    }

    #[test]
    fn test_json_roundtrip() {
        let mut mapper = PlaceholderMapper::new();
        mapper.register("张三", "PERSON");
        mapper.register("北京", "LOCATION");
        mapper.register("张三", "PERSON"); // duplicate

        let json = mapper.to_json().unwrap();
        let restored = PlaceholderMapper::from_json(&json).unwrap();

        let text = "[PERSON_1]住在[LOCATION_1]";
        assert_eq!(restored.restore_text(text), "张三住在北京");
    }

    #[test]
    fn test_multiple_categories() {
        let mut mapper = PlaceholderMapper::new();
        mapper.register("张三", "PERSON");
        mapper.register("13800138000", "PHONE");
        mapper.register("李四", "PERSON");

        assert_eq!(mapper.entries().len(), 3);

        let text = "张三的电话是13800138000，李四也是";
        let masked = mapper.apply_to_text(text);
        assert_eq!(masked, "[PERSON_1]的电话是[PHONE_1]，[PERSON_2]也是");
    }
}
