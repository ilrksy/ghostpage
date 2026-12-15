use ghost_domain::{Block, Page, Theme};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

#[derive(Clone)]
pub struct Gemini {
    client: reqwest::Client,
    key: String,
    model: String,
}

#[derive(Debug, thiserror::Error)]
pub enum GenerateError {
    #[error("Provider unavailable.")]
    Provider,
    #[error("Provider returned an invalid draft.")]
    Invalid,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Draft {
    title: String,
    description: String,
    headline: String,
    paragraph: String,
}

pub fn parse_draft(json: &str) -> Result<Page, GenerateError> {
    let draft: Draft = serde_json::from_str(json).map_err(|_| GenerateError::Invalid)?;
    let page = Page {
        schema_version: 1,
        title: draft.title,
        description: draft.description,
        theme: Theme::Midnight,
        sections: vec![
            Block::Heading {
                text: draft.headline,
            },
            Block::Paragraph {
                text: draft.paragraph,
            },
        ],
    };
    page.validate().map_err(|_| GenerateError::Invalid)?;
    Ok(page)
}

impl Gemini {
    pub fn new(key: String, model: String) -> Option<Self> {
        if key.is_empty()
            || model.is_empty()
            || model.len() > 80
            || !model
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        {
            return None;
        }
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(20))
            .build()
            .ok()?;
        Some(Self { client, key, model })
    }

    pub async fn generate(&self, prompt: &str) -> Result<Page, GenerateError> {
        let mut response = self.client
            .post(format!("https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent", self.model))
            .header("x-goog-api-key", &self.key)
            .json(&json!({
                "systemInstruction":{"parts":[{"text":"Draft plain-text copy for a lawful temporary microsite. No URLs, requests for private or financial data, impersonation, deceptive claims, scripts or HTML. Max 100 characters for the title, 240 for the description, 160 for the heading and 1200 for body copy."}]},
                "contents":[{"parts":[{"text":prompt}]}],
                "generationConfig":{"maxOutputTokens":1000,"responseMimeType":"application/json",
                    "responseJsonSchema":{"type":"object","properties":{"title":{"type":"string"},"description":{"type":"string"},"headline":{"type":"string"},"paragraph":{"type":"string"}},"required":["title","description","headline","paragraph"]}}
            }))
            .send().await.and_then(reqwest::Response::error_for_status).map_err(|_| GenerateError::Provider)?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| GenerateError::Provider)?
        {
            if bytes.len() + chunk.len() > 65_536 {
                return Err(GenerateError::Invalid);
            }
            bytes.extend_from_slice(&chunk);
        }
        let body: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|_| GenerateError::Invalid)?;
        if body
            .pointer("/candidates/0/finishReason")
            .and_then(|v| v.as_str())
            != Some("STOP")
        {
            return Err(GenerateError::Invalid);
        }
        let text = body
            .pointer("/candidates/0/content/parts/0/text")
            .and_then(|v| v.as_str())
            .ok_or(GenerateError::Invalid)?;
        parse_draft(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_or_extra_output_fails_closed() {
        assert!(
            parse_draft(r#"{"title":"T","description":"D","headline":"H","paragraph":"P"}"#)
                .is_ok()
        );
        assert!(parse_draft(
            r#"{"title":"T","description":"D","headline":"H","paragraph":"P","script":"evil"}"#
        )
        .is_err());
        assert!(parse_draft("not JSON").is_err());
    }
}
