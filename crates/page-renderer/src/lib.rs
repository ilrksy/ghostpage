use ghost_domain::{Block, Page, Theme};
use std::fmt::Write;

pub fn escape(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            c if c == char::from(39) => output.push_str("&#39;"),
            _ => output.push(ch),
        }
    }
    output
}

pub fn render(
    page: &Page,
    expiry: Option<&str>,
    report: Option<&str>,
) -> Result<String, &'static str> {
    page.validate()?;
    let palette = match page.theme {
        Theme::Midnight => "#101014:#fafafa:#b8b4c7:#c5b6ff",
        Theme::Paper => "#f9f7f3:#20201f:#545053:#54379b",
        Theme::Violet => "#251742:#fff5ff:#dfd0f5:#f0b9ff",
    };
    let colours: Vec<_> = palette.split(':').collect();
    let title = escape(&page.title);
    let description = escape(&page.description);
    let mut html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"robots\" content=\"noindex,nofollow,noarchive\"><meta name=\"referrer\" content=\"no-referrer\"><title>{title}</title><style>
        body{{margin:0;background:{};color:{};font:1rem system-ui,sans-serif}}main{{width:min(680px,100% - 3rem);margin:auto;padding:clamp(3rem,10vw,8rem) 0}}h1{{font-size:clamp(2.8rem,9vw,6rem);letter-spacing:-.07em;line-height:.98;margin:1rem 0}}h2{{font-size:clamp(1.25rem,4vw,2rem);letter-spacing:-.03em}}p{{line-height:1.65;color:{};white-space:pre-wrap;overflow-wrap:anywhere}}a{{color:{}}}.button{{display:inline-block;margin:.45rem 0;padding:.65rem 1rem;border:1px solid currentColor;border-radius:.5rem;text-decoration:none}}h1,h2{{overflow-wrap:anywhere}}footer{{margin-top:3rem;border-top:1px solid #8886;padding:1rem 0;font-size:.9rem}}small{{font-size:.85rem}}</style></head><body><main>",
        colours[0], colours[1], colours[2], colours[3]
    );
    if let Some(value) = expiry {
        let _ = write!(
            html,
            "<small>Available until <time>{}</time> UTC</small>",
            escape(value)
        );
    }
    let _ = write!(html, "<h1>{title}</h1><p>{description}</p>");
    for block in &page.sections {
        match block {
            Block::Heading { text } => {
                let _ = write!(html, "<h2>{}</h2>", escape(text));
            }
            Block::Paragraph { text } => {
                let _ = write!(html, "<p>{}</p>", escape(text));
            }
            Block::Button { label, url } => {
                let _ = write!(html, "<a class=\"button\" href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer nofollow\">{}</a>", escape(url), escape(label));
            }
        }
    }
    if let Some(path) = report {
        let _ = write!(
            html,
            "<footer><a href=\"{}\">Report this page</a></footer>",
            escape(path)
        );
    }
    html.push_str("</main></body></html>");
    Ok(html)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn content_is_escaped() {
        let page = Page {
            schema_version: 1,
            title: "<script>alert(1)</script>".into(),
            description: "\"<&".into(),
            theme: Theme::Paper,
            sections: vec![Block::Paragraph {
                text: "<img src=x onerror=alert(1)>".into(),
            }],
        };
        let html = render(&page, None, None).unwrap();
        assert!(!html.contains("<script>"));
        assert!(!html.contains("<img"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("&quot;&lt;&amp;"));
    }
}
