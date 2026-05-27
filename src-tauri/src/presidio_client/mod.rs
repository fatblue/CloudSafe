use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// An entity found by the Presidio analyzer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresidioEntity {
    pub entity_type: String,
    pub score: f64,
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// Optional HTTP client for Microsoft Presidio PII detection service.
/// Feature-gated behind `presidio` feature.
pub struct PresidioClient {
    base_url: String,
    client: reqwest::Client,
}

impl PresidioClient {
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            client: reqwest::Client::new(),
        }
    }

    /// Analyze text for PII entities via the Presidio Analyzer REST API.
    pub async fn analyze(&self, text: &str, language: &str) -> Result<Vec<PresidioEntity>> {
        #[derive(Serialize)]
        struct AnalyzeRequest<'a> {
            text: &'a str,
            language: &'a str,
        }

        #[derive(Deserialize)]
        struct AnalyzeResponse {
            #[serde(default)]
            entities: Vec<PresidioEntity>,
        }

        let url = format!("{}/api/v1/projects/default/analyze", self.base_url);
        let resp = self
            .client
            .post(&url)
            .json(&AnalyzeRequest { text, language })
            .send()
            .await
            .context("failed to send request to Presidio")?;

        if !resp.status().is_success() {
            anyhow::bail!("Presidio returned status: {}", resp.status());
        }

        let result: AnalyzeResponse = resp.json().await?;
        Ok(result.entities)
    }

    /// Check if the Presidio service is reachable.
    pub async fn health_check(&self) -> bool {
        let url = format!("{}/health", self.base_url);
        self.client.get(&url).send().await.is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_creation() {
        let client = PresidioClient::new("http://localhost:5000");
        assert_eq!(client.base_url, "http://localhost:5000");
    }

    #[test]
    fn test_url_trailing_slash() {
        let client = PresidioClient::new("http://localhost:5000/");
        assert_eq!(client.base_url, "http://localhost:5000");
    }
}
