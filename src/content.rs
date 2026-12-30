use crate::routes;
use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};
use std::collections::BTreeMap;
use tiny_skia::Pixmap;

pub struct Post {
    pub path: String,
    pub source: String,
    pub url: String,
    pub title: String,
    pub meta: String,
    pub date: String,
    pub dev: bool,
    pub tag: String,
    pub series: String,
    pub part: u32,
    pub series_intro: String,
    pub series_complete: bool,
    pub blocks: Vec<Block>,
}
impl Post {
    pub fn part_label(&self) -> Option<String> {
        (!self.series.is_empty() && (1..=999).contains(&self.part))
            .then(|| format!("{:02}", self.part))
    }

    pub fn thumbnail(&self) -> Option<&Pixmap> {
        self.blocks.iter().find_map(|block| match &block.style {
            Style::Image(image) => Some(image),
            _ => None,
        })
    }
}

#[derive(Default)]
pub struct Block {
    pub text: String,
    pub style: Style,
}
#[derive(Default)]
pub enum Style {
    #[default]
    Paragraph,
    Heading,
    Code,
    Link(String),
    Image(Pixmap),
}
pub fn resolve(base: &str, dest: &str) -> Option<String> {
    let mut parts: Vec<_> = base.split('/').collect();
    parts.pop();
    if dest.starts_with('/') {
        parts.clear()
    }
    for part in dest.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}
pub fn mount(data: &[u8]) -> Vec<Post> {
    let files: BTreeMap<_, _> = routes::files(data).collect();
    let mut posts = vec![];
    for (&path, &bytes) in &files {
        let Some(url) = routes::address(path) else {
            continue;
        };
        let raw = String::from_utf8_lossy(bytes).replace("\r\n", "\n");
        let (meta, body) = raw
            .strip_prefix("---\n")
            .and_then(|s| s.split_once("\n---\n"))
            .unwrap_or(("", &raw));
        let field = |key: &str| {
            meta.lines()
                .find_map(|l| l.strip_prefix(key))
                .unwrap_or("")
                .trim()
        };
        let mut title = String::new();
        let mut blocks = Vec::new();
        let mut block = Block::default();
        let flush = |b: &mut Block, v: &mut Vec<Block>| {
            if !b.text.trim().is_empty() || matches!(b.style, Style::Image(_)) {
                v.push(std::mem::take(b))
            } else {
                *b = Block::default()
            }
        };
        let mut first_title = false;
        for event in Parser::new(body) {
            match event {
                Event::Start(
                    tag @ (Tag::Heading { .. }
                    | Tag::CodeBlock(_)
                    | Tag::Link { .. }
                    | Tag::Image { .. }),
                ) => {
                    flush(&mut block, &mut blocks);
                    block.style = match tag {
                        Tag::Heading { level, .. } => {
                            first_title = title.is_empty() && level == HeadingLevel::H1;
                            Style::Heading
                        }
                        Tag::CodeBlock(_) => Style::Code,
                        Tag::Link { dest_url, .. } => Style::Link(dest_url.into_string()),
                        Tag::Image { dest_url, .. } => resolve(path, &dest_url)
                            .and_then(|p| files.get(p.as_str()))
                            .and_then(|bytes| crate::gallery::article_photo(bytes))
                            .map(Style::Image)
                            .unwrap_or_default(),
                        _ => unreachable!(),
                    };
                }
                Event::End(TagEnd::Heading(_)) if first_title => {
                    title = std::mem::take(&mut block).text;
                    first_title = false;
                }
                Event::End(
                    TagEnd::Paragraph
                    | TagEnd::Heading(_)
                    | TagEnd::CodeBlock
                    | TagEnd::Link
                    | TagEnd::Image
                    | TagEnd::Item,
                ) => flush(&mut block, &mut blocks),
                Event::Start(Tag::Item) => block.text.push_str("• "),
                Event::Text(t) | Event::Code(t) => block.text.push_str(&t),
                Event::HardBreak => block.text.push('\n'),
                Event::SoftBreak => block.text.push(' '),
                _ => {}
            }
        }
        flush(&mut block, &mut blocks);
        if title.is_empty() {
            title = path
                .rsplit('/')
                .next()
                .unwrap()
                .trim_end_matches(".md")
                .into();
        }
        let date = field("date:");
        let meta = [field("tag:"), &date.replace('-', ". ")]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("    ·    ");
        posts.push((
            date.to_owned(),
            Post {
                date: date.to_owned(),
                source: raw.clone(),
                dev: field("section:") == "dev",
                series: field("series:").into(),
                part: field("part:").parse().unwrap_or(u32::MAX),
                series_intro: field("series_intro:").into(),
                series_complete: field("series_complete:") == "true",
                tag: field("tag:").to_owned(),
                path: path.into(),
                url,
                title,
                meta,
                blocks,
            },
        ));
    }
    posts.sort_by(|a, b| b.0.cmp(&a.0));
    posts.into_iter().map(|(_, p)| p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thumbnail_uses_the_first_decoded_image() {
        let mut data = Vec::new();
        let first = Pixmap::new(16, 9).unwrap().encode_png().unwrap();
        let second = Pixmap::new(9, 16).unwrap().encode_png().unwrap();
        for entry in [
            "a.md".as_bytes(),
            b"# A\n\n![missing](missing.png)\n\n![first](first.png)\n\n![second](second.png)",
            b"b.md",
            b"# B\n\nText only",
            b"first.png",
            &first,
            b"second.png",
            &second,
        ] {
            data.extend((entry.len() as u32).to_le_bytes());
            data.extend(entry);
        }
        let posts = mount(&data);
        let image = posts[0].thumbnail().unwrap();
        assert_eq!((image.width(), image.height()), (16, 9));
        assert!(posts[1].thumbnail().is_none());
    }

    #[test]
    fn volume_and_markdown() {
        let mut data = vec![];
        for s in [
            "posts/가 나.md",
            "# 글\n\n## 예시\n\n~~~\nfn f() {}\n~~~\n\n[글](./a.md)",
            "posts/a.md",
            "---\ndate: 2026-06-01\n---\n# 최신",
        ] {
            data.extend((s.len() as u32).to_le_bytes());
            data.extend(s.as_bytes());
        }
        let posts = mount(&data);
        assert_eq!(posts[0].title, "최신");
        let p = &posts[1];
        assert_eq!(p.url, "/posts/%EA%B0%80%20%EB%82%98/");
        assert!(matches!(p.blocks[0].style, Style::Heading));
        assert!(matches!(p.blocks[1].style, Style::Code));
        assert!(matches!(p.blocks[2].style, Style::Link(_)));
        assert_eq!(
            resolve(&p.path, "../images/a.png").as_deref(),
            Some("images/a.png")
        );
        assert!(resolve(&p.path, "../../a").is_none());
        assert!(mount(&data[..8]).is_empty());
    }
}
