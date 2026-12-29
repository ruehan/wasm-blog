//! Limited, escaped Markdown for the script-free reader and local draft preview.
use crate::routes;
use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};
use std::fmt::Write;

pub fn escape(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
fn local(path: &str, dest: &str) -> Option<String> {
    let mut parts = if dest.starts_with('/') {
        vec![]
    } else {
        path.split('/').collect::<Vec<_>>()
    };
    parts.pop();
    for item in dest.split('/') {
        match item {
            "" | "." => (),
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(item),
        }
    }
    Some(parts.join("/"))
}
fn href(path: &str, dest: &str) -> Option<String> {
    if dest.starts_with("https://") || dest.starts_with("http://") || dest.starts_with('#') {
        return Some(dest.into());
    }
    if dest.starts_with('/')
        && !dest.starts_with("//")
        && !dest.contains('\\')
        && dest.ends_with('/')
    {
        return Some(dest.into());
    }
    let url = routes::address(&local(path, dest)?)?;
    Some(format!("/read{url}"))
}
pub fn render(path: &str, source: &str) -> String {
    let raw = source.replace("\r\n", "\n");
    let body = raw
        .strip_prefix("---\n")
        .and_then(|s| s.split_once("\n---\n"))
        .map_or(raw.as_str(), |(_, body)| body);
    let mut out = String::new();
    let mut title = false;
    let mut level = 1;
    let mut section = 0;
    let mut link = false;
    let mut image = None;
    let mut alt = String::new();
    for e in Parser::new(body) {
        match e {
            Event::Start(Tag::Heading { level: l, .. }) => {
                if !title && l == HeadingLevel::H1 {
                    title = true;
                    level = 1;
                    out.push_str("<h1>");
                } else {
                    section += 1;
                    level = if l == HeadingLevel::H3 { 3 } else { 2 };
                    write!(out, r#"<h{level} id="section-{section}">"#).unwrap();
                }
            }
            Event::End(TagEnd::Heading(_)) => write!(out, "</h{level}>").unwrap(),
            Event::Start(Tag::Paragraph) => out.push_str("<p>"),
            Event::End(TagEnd::Paragraph) => out.push_str("</p>"),
            Event::Start(Tag::List(Some(_))) => out.push_str("<ol>"),
            Event::Start(Tag::List(None)) => out.push_str("<ul>"),
            Event::End(TagEnd::List(n)) => out.push_str(if n { "</ol>" } else { "</ul>" }),
            Event::Start(Tag::Item) => out.push_str("<li>"),
            Event::End(TagEnd::Item) => out.push_str("</li>"),
            Event::Start(Tag::BlockQuote(_)) => out.push_str("<blockquote>"),
            Event::End(TagEnd::BlockQuote(_)) => out.push_str("</blockquote>"),
            Event::Start(Tag::Strong) => out.push_str("<strong>"),
            Event::End(TagEnd::Strong) => out.push_str("</strong>"),
            Event::Start(Tag::Emphasis) => out.push_str("<em>"),
            Event::End(TagEnd::Emphasis) => out.push_str("</em>"),
            Event::Start(Tag::CodeBlock(_)) => out.push_str("<pre><code>"),
            Event::End(TagEnd::CodeBlock) => out.push_str("</code></pre>"),
            Event::Start(Tag::Link { dest_url, .. }) => {
                if let Some(url) = href(path, &dest_url) {
                    link = true;
                    write!(out, r#"<a href="{}">"#, escape(&url)).unwrap();
                }
            }
            Event::End(TagEnd::Link) if link => {
                link = false;
                out.push_str("</a>");
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                image = local(path, &dest_url);
                alt.clear();
            }
            Event::End(TagEnd::Image) => {
                if let Some(file) = image.take().filter(|f| routes::is_photo(f)) {
                    write!(
                        out,
                        r#"<img loading="lazy" src="/media{}" alt="{}">"#,
                        routes::url(&file),
                        escape(&alt)
                    )
                    .unwrap();
                }
            }
            Event::Text(s) if image.is_some() => alt.push_str(&s),
            Event::Text(s) | Event::Html(s) | Event::InlineHtml(s) => out.push_str(&escape(&s)),
            Event::Code(s) => write!(out, "<code>{}</code>", escape(&s)).unwrap(),
            Event::SoftBreak => out.push(' '),
            Event::HardBreak => out.push_str("<br>"),
            Event::Rule => out.push_str("<hr>"),
            _ => (),
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_sections_and_relative_paths() {
        let body = render(
            "posts/dev.md",
            "# 제목\n\n## 절\n\n<script>bad()</script>\n\n[x](javascript:bad) [a](a.md) ![a](../a.png)",
        );
        assert!(
            body.contains("section-1")
                && body.contains("/read/posts/a/")
                && body.contains("/media/a.png/")
        );
        assert!(!body.contains("<script>") && !body.contains("javascript:"));
    }
}
