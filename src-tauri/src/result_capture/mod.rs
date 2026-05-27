use anyhow::Result;
use serde::Deserialize;

use crate::db::Turn;

/// Handles WebView conversation capture: JS injection and HTML parsing.
pub struct ResultCapture;

/// JS injection script for scraping conversation content from AI chat UIs.
/// Embedded as a constant string at compile time.
pub const INJECTION_SCRIPT: &str = r#"(function() {
    try {
        // Try multiple selectors for different chat UIs
        const selectors = [
            // DeepSeek Chat
            '.ds-chat-message-container',
            // ChatGPT
            '[data-message-author-role]',
            // Claude
            '.message-container',
            // Generic fallback
            '[class*="message"]',
        ];

        let messages = [];
        for (const selector of selectors) {
            const elements = document.querySelectorAll(selector);
            if (elements.length > 0) {
                messages = Array.from(elements).map(function(el) {
                    var role = el.getAttribute('data-message-author-role') || '';
                    if (!role) {
                        if (el.className.indexOf('user') >= 0 || el.className.indexOf('UserMessage') >= 0) {
                            role = 'user';
                        } else if (el.className.indexOf('assistant') >= 0 || el.className.indexOf('AssistantMessage') >= 0) {
                            role = 'assistant';
                        }
                    }
                    return {
                        role: role,
                        text: (el.textContent || '').trim()
                    };
                }).filter(function(m) { return m.text.length > 0; });
                if (messages.length > 0) break;
            }
        }

        // Group into user-assistant pairs
        var turns = [];
        for (var i = 0; i < messages.length - 1; i++) {
            if (messages[i].role === 'user') {
                var turn = {
                    turn_index: turns.length,
                    user_message: messages[i].text,
                    ai_message: ''
                };
                // Find the next assistant message
                for (var j = i + 1; j < messages.length; j++) {
                    if (messages[j].role === 'assistant') {
                        turn.ai_message = messages[j].text;
                        i = j;  // Skip ahead
                        break;
                    }
                }
                turns.push(turn);
            }
        }

        return JSON.stringify(turns);
    } catch(e) {
        return JSON.stringify([]);
    }
})()"#;

impl ResultCapture {
    /// Returns the JS injection script for WebView scraping.
    pub fn injection_script() -> &'static str {
        INJECTION_SCRIPT
    }

    /// Parse raw scraped HTML/JSON into structured conversation turns.
    /// Accepts JSON string in the format produced by injection_script().
    pub fn parse_turns(raw: &str) -> Result<Vec<Turn>> {
        // First try JSON parse (from our injection script)
        if let Ok(turns) = serde_json::from_str::<Vec<JsTurn>>(raw) {
            return Ok(turns
                .into_iter()
                .map(|t| Turn {
                    turn_index: t.turn_index,
                    user_message: t.user_message,
                    ai_message: t.ai_message,
                })
                .collect());
        }

        // Fallback: try to parse as HTML and extract message patterns
        Ok(parse_html_fallback(raw))
    }
}

#[derive(Debug, Deserialize)]
struct JsTurn {
    turn_index: usize,
    user_message: String,
    ai_message: String,
}

/// Fallback HTML parser for when JSON is not available.
fn parse_html_fallback(html: &str) -> Vec<Turn> {
    let mut turns = Vec::new();
    let user_patterns = ["user-message", "UserMessage", "user_message"];
    let ai_patterns = ["assistant-message", "AssistantMessage", "ai_message"];

    let mut user_texts = Vec::new();
    let mut ai_texts = Vec::new();

    for pattern in &user_patterns {
        extract_sections(html, pattern, &mut user_texts);
    }
    for pattern in &ai_patterns {
        extract_sections(html, pattern, &mut ai_texts);
    }

    // Remove duplicates
    user_texts.sort();
    user_texts.dedup();
    ai_texts.sort();
    ai_texts.dedup();

    let count = user_texts.len().min(ai_texts.len());
    for i in 0..count {
        turns.push(Turn {
            turn_index: i,
            user_message: user_texts[i].clone(),
            ai_message: ai_texts[i].clone(),
        });
    }

    turns
}

fn extract_sections(html: &str, class_name: &str, results: &mut Vec<String>) {
    // Simple tag-based extraction
    let search = format!("class=\"{}\"", class_name);
    if let Some(_start) = html.find(&search) {
        // Try to extract text content between tags
        for line in html.lines() {
            if line.contains(class_name) {
                let text = line
                    .split('>')
                    .nth(1)
                    .unwrap_or("")
                    .split('<')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if !text.is_empty() {
                    results.push(text);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_injection_script_valid_js() {
        let script = ResultCapture::injection_script();
        assert!(script.starts_with("(function()"));
        assert!(script.ends_with("})()"));
    }

    #[test]
    fn test_parse_json_turns() {
        let json = r#"[
            {"turn_index": 0, "user_message": "hello", "ai_message": "world"},
            {"turn_index": 1, "user_message": "how are you?", "ai_message": "I'm fine"}
        ]"#;

        let turns = ResultCapture::parse_turns(json).unwrap();
        assert_eq!(turns.len(), 2);
        assert_eq!(turns[0].user_message, "hello");
        assert_eq!(turns[0].ai_message, "world");
    }

    #[test]
    fn test_parse_empty_json() {
        let turns = ResultCapture::parse_turns("[]").unwrap();
        assert!(turns.is_empty());
    }

    #[test]
    fn test_parse_malformed_html() {
        // Should not crash on garbage input
        let turns = ResultCapture::parse_turns("not json at all").unwrap_or_default();
        // Should return empty since HTML parsing fallback is minimal
        assert!(turns.is_empty());
    }

    #[test]
    fn test_injection_script_no_exceptions() {
        // The injection script should not throw for lack of DOM
        // This is a compile-time check — the script wraps in try-catch
        assert!(INJECTION_SCRIPT.contains("try {"));
        assert!(INJECTION_SCRIPT.contains("catch(e)"));
    }
}
