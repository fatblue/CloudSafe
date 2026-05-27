use regex::Regex;
use serde::Deserialize;
use serde::Serialize;

/// A match candidate found by any scanning source.
#[derive(Debug, Clone, Serialize)]
pub struct MatchCandidate {
    pub start: usize,
    pub end: usize,
    pub original: String,
    pub category: String,
    pub confidence: f64,
    pub source: String,
    pub replacement_prefix: String,
}

/// A single rule parsed from rules.yaml.
#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    pub id: String,
    pub name: String,
    #[serde(skip)]
    pub pattern: Option<Regex>,
    #[serde(rename = "pattern")]
    #[allow(dead_code)]
    pattern_str: String,
    pub category: String,
    pub replacement_prefix: String,
}

/// A collection of regex rules for scanning.
#[derive(Debug, Clone)]
pub struct RuleSet {
    pub rules: Vec<Rule>,
}

impl RuleSet {
    /// Load rules from a YAML string.
    pub fn from_yaml(yaml_str: &str) -> anyhow::Result<Self> {
        #[derive(Deserialize)]
        struct RulesFile {
            rules: Vec<RuleDef>,
        }
        #[derive(Deserialize)]
        struct RuleDef {
            id: String,
            name: String,
            pattern: String,
            category: String,
            replacement_prefix: String,
        }

        let rules_file: RulesFile = serde_yaml::from_str(yaml_str)
            .map_err(|e| anyhow::anyhow!("failed to parse rules YAML: {}", e))?;

        let mut rules = Vec::new();
        for def in rules_file.rules {
            let has_unicode = def.pattern.chars().any(|c| c > '\x7f');
            let has_s_escape = def.pattern.contains("\\s");
            let pattern = if has_unicode || has_s_escape {
                // Unicode or \s patterns: enable unicode mode. For Chinese patterns also
                // strip \b assertions since \b treats Chinese chars as word chars.
                let cleaned = if has_unicode {
                    def.pattern.replace("\\b", "")
                } else {
                    def.pattern.clone()
                };
                regex::RegexBuilder::new(&cleaned).unicode(true).build()
            } else {
                regex::RegexBuilder::new(&def.pattern)
                    .unicode(false)
                    .build()
            }
            .map_err(|e| {
                anyhow::anyhow!(
                    "invalid regex '{}' for rule '{}': {}",
                    def.pattern,
                    def.id,
                    e
                )
            })?;
            rules.push(Rule {
                id: def.id,
                name: def.name,
                pattern: Some(pattern),
                pattern_str: def.pattern,
                category: def.category,
                replacement_prefix: def.replacement_prefix,
            });
        }

        Ok(RuleSet { rules })
    }

    /// Scan text with all rules, returning match candidates sorted by position.
    pub fn scan(&self, text: &str) -> Vec<MatchCandidate> {
        let mut candidates = Vec::new();

        for rule in &self.rules {
            if let Some(ref pattern) = rule.pattern {
                for m in pattern.find_iter(text) {
                    candidates.push(MatchCandidate {
                        start: m.start(),
                        end: m.end(),
                        original: m.as_str().to_string(),
                        category: rule.category.clone(),
                        confidence: 1.0, // regex matches are 100% confident
                        source: "regex".to_string(),
                        replacement_prefix: rule.replacement_prefix.clone(),
                    });
                }
            }
        }

        // Sort by start position, then by length descending
        candidates.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| b.end.cmp(&a.end)));
        candidates
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_rules_yaml() -> &'static str {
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
  - id: "cn_id_card"
    name: "身份证号"
    pattern: '\b[1-9]\d{5}(19|20)\d{2}(0[1-9]|1[0-2])(0[1-9]|[12]\d|3[01])\d{3}[\dXx]\b'
    category: "ID_NUMBER"
    replacement_prefix: "ID"
"#
    }

    #[test]
    fn test_load_rules() {
        let rs = RuleSet::from_yaml(test_rules_yaml()).unwrap();
        assert_eq!(rs.rules.len(), 3);
    }

    #[test]
    fn test_scan_phone() {
        let rs = RuleSet::from_yaml(test_rules_yaml()).unwrap();
        let candidates = rs.scan("请联系13800138000获取信息");
        assert!(!candidates.is_empty());
        let phone = candidates.iter().find(|c| c.category == "PHONE_NUMBER");
        assert!(phone.is_some());
        assert_eq!(phone.unwrap().original, "13800138000");
    }

    #[test]
    fn test_scan_email() {
        let rs = RuleSet::from_yaml(test_rules_yaml()).unwrap();
        let candidates = rs.scan("邮箱是test@example.com");
        assert!(!candidates.is_empty());
        let email = candidates.iter().find(|c| c.category == "EMAIL");
        assert!(email.is_some());
        assert_eq!(email.unwrap().original, "test@example.com");
    }

    #[test]
    fn test_scan_id_card() {
        let rs = RuleSet::from_yaml(test_rules_yaml()).unwrap();
        let candidates = rs.scan("身份证号110101199001011234");
        assert!(!candidates.is_empty());
        let id = candidates.iter().find(|c| c.category == "ID_NUMBER");
        assert!(id.is_some());
    }

    #[test]
    fn test_no_false_positives() {
        let rs = RuleSet::from_yaml(test_rules_yaml()).unwrap();
        // Short number shouldn't match phone
        let candidates = rs.scan("普通数字12345");
        assert!(
            candidates
                .iter()
                .filter(|c| c.category == "PHONE_NUMBER")
                .count()
                == 0
        );
    }

    #[test]
    fn test_invalid_regex() {
        let result = RuleSet::from_yaml(
            r#"
rules:
  - id: "bad"
    name: "Bad Regex"
    pattern: '[invalid'
    category: "TEST"
    replacement_prefix: "T"
"#,
        );
        assert!(result.is_err());
    }
}
