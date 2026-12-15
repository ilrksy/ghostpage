use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Midnight,
    Paper,
    Violet,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Page {
    pub schema_version: u8,
    pub title: String,
    pub description: String,
    pub theme: Theme,
    pub sections: Vec<Block>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Block {
    Heading { text: String },
    Paragraph { text: String },
    Button { label: String, url: String },
}

impl Page {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.schema_version != 1 {
            return Err("Unsupported page schema version.");
        }
        required(&self.title, 100)?;
        if self.description.chars().count() > 240 || self.sections.len() > 24 {
            return Err("Use at most 240 description characters and 24 blocks.");
        }
        for block in &self.sections {
            match block {
                Block::Heading { text } => required(text, 160)?,
                Block::Paragraph { text } => required(text, 1600)?,
                Block::Button { label, url } => {
                    required(label, 64)?;
                    if !allowed_url(url) {
                        return Err("Buttons require an HTTPS link without embedded credentials.");
                    }
                }
            }
        }
        Ok(())
    }
}

pub fn required(text: &str, max: usize) -> Result<(), &'static str> {
    if text.trim().is_empty() || text.chars().count() > max {
        return Err("A required field is empty or too long.");
    }
    Ok(())
}

pub fn allowed_url(value: &str) -> bool {
    value.len() <= 512
        && !value.chars().any(char::is_control)
        && Url::parse(value).is_ok_and(|url| {
            url.scheme() == "https"
                && url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none()
        })
}

pub fn duration_minutes(minutes: i64) -> Result<i64, &'static str> {
    if (5..=1440).contains(&minutes) {
        Ok(minutes)
    } else {
        Err("Choose an expiry between 5 minutes and 24 hours.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_and_urls() {
        assert!(allowed_url("https://example.com/path"));
        for url in [
            "javascript:alert(1)",
            "http://example.com",
            "//example.com",
            "https://brand@example.com",
        ] {
            assert!(!allowed_url(url));
        }
        assert!(duration_minutes(5).is_ok());
        assert!(duration_minutes(1441).is_err());
    }
}
