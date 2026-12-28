//! Authoring is separate from the public volume. Only local, explicit saves
//! cross the file picker bridge.
use crate::{
    article::{escape, render},
    mix::Mix,
    routes,
};
use std::fmt::Write;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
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
            let desc = lines.next().unwrap_or_default();
            let mut out = format!("<h1>{}</h1><p>{}</p>", escape(title), escape(desc));
            let mut count = 0;
            for row in lines.filter(|s| !s.is_empty() && !s.starts_with("date:")) {
                let mut parts = row.splitn(3, '|').map(str::trim);
                let path = parts.next().unwrap();
                if !path.ends_with(".png") || path.contains("..") || path.starts_with('/') {
                    return Err("사진은 images/파일.png | 제목 | 설명 형식으로 입력하세요.".into());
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
                return Err("앨범 제목과 설명 아래에 PNG 사진을 추가하세요.".into());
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate_and_escape_all_formats() {
        assert!(draft_preview("posts", "../bad", "# title").is_err());
        assert!(
            draft_preview("posts", "note", "# title\n\ntext")
                .unwrap()
                .contains("<h1>title</h1>")
        );
        assert!(
            draft_preview("gallery", "trip", "제목\n설명\nimages/a.png | <a> | 내용")
                .unwrap()
                .contains("&lt;a&gt;")
        );
        assert!(
            draft_preview(
                "music",
                "mix",
                r#"{"title":"t","blocks":[{"text":"a","youtube":"bad"}]}"#
            )
            .is_err()
        );
    }
}
