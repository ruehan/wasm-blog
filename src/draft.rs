//! Shared by the desktop preview and the publication gateway.
use crate::{
    article::{escape, render},
    mix::Mix,
    routes,
};
use std::fmt::Write;

pub fn draft_preview(kind: &str, slug: &str, text: &str) -> Result<String, String> {
    if slug.is_empty()
        || slug.len() > 72
        || !slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err("파일 이름은 영문 소문자, 숫자, 하이픈으로 입력하세요.".into());
    }
    match kind {
        "posts" => {
            if !text
                .lines()
                .any(|l| l.starts_with("# ") && l.trim().len() > 1)
            {
                return Err("# 뒤에 글 제목을 입력하세요.".into());
            }
            Ok(render(&format!("posts/{slug}.md"), text))
        }
        "gallery" => {
            let mut lines = text.lines().map(str::trim);
            let title = lines.next().unwrap_or_default();
            if title.is_empty() {
                return Err("앨범 제목을 입력하세요.".into());
            }
            let desc = lines.next().unwrap_or_default();
            let mut out = format!("<h1>{}</h1><p>{}</p>", escape(title), escape(desc));
            let mut count = 0;
            for row in lines.filter(|s| !s.is_empty() && !s.starts_with("date:")) {
                let mut parts = row.splitn(3, '|').map(str::trim);
                let path = parts.next().unwrap();
                if !routes::is_photo(path) || path.contains("..") || path.starts_with('/') {
                    return Err("사진은 PNG 또는 JPEG로, images/파일.jpg | 제목 | 설명 형식으로 입력하세요.".into());
                }
                let label = parts.next().unwrap_or(path);
                let caption = parts.next().unwrap_or_default();
                write!(
                    out,
                    r#"<img src="/media{}" alt="{}"><h2>{}</h2><p>{}</p>"#,
                    routes::url(path),
                    escape(label),
                    escape(label),
                    escape(caption)
                )
                .unwrap();
                count += 1;
            }
            if title.is_empty() || count == 0 {
                return Err("앨범 제목과 설명 아래에 사진을 추가하세요.".into());
            }
            Ok(out)
        }
        "music" => {
            let mix = serde_json::from_str::<Mix>(text)
                .map_err(|e| format!("JSON {}행을 확인하세요.", e.line()))?;
            if !mix.valid() {
                return Err("제목과 곡 이름, 유효한 YouTube 링크가 하나 이상 필요합니다.".into());
            }
            let mut out = format!("<h1>{}</h1>", escape(&mix.title));
            for b in mix.blocks {
                let tag = if b.youtube.is_some() { "h2" } else { "p" };
                write!(out, "<{tag}>{}</{tag}>", escape(&b.text)).unwrap();
            }
            Ok(out)
        }
        _ => Err("지원하지 않는 형식입니다.".into()),
    }
}
