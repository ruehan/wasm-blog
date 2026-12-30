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
        return Err(tr!(
            "파일 이름은 영문 소문자, 숫자, 하이픈으로 입력하세요.",
            "Use lowercase letters, digits and hyphens for the filename."
        )
        .into());
    }
    match kind {
        "posts" => {
            if !text
                .lines()
                .any(|l| l.starts_with("# ") && l.trim().len() > 1)
            {
                return Err(tr!("# 뒤에 글 제목을 입력하세요.", "Enter a title after #.").into());
            }
            Ok(render(&format!("posts/{slug}.md"), text))
        }
        "gallery" => {
            let mut lines = text.lines().map(str::trim);
            let title = lines.next().unwrap_or_default();
            if title.is_empty() {
                return Err(tr!("앨범 제목을 입력하세요.", "Enter an album title.").into());
            }
            let desc = lines.next().unwrap_or_default();
            let mut out = format!("<h1>{}</h1><p>{}</p>", escape(title), escape(desc));
            places(text)?;
            let mut count = 0;
            for row in lines
                .filter(|s| !s.is_empty() && !s.starts_with("date:") && !s.starts_with("place:"))
            {
                let mut parts = row.splitn(3, '|').map(str::trim);
                let path = parts.next().unwrap();
                if !routes::is_photo(path) || path.contains("..") || path.starts_with('/') {
                    return Err(tr!("사진은 PNG 또는 JPEG로, images/파일.jpg | 제목 | 설명 형식으로 입력하세요.", "Use a PNG or JPEG in this format: images/file.jpg | title | description.").into());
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
                return Err(tr!(
                    "앨범 제목과 설명 아래에 사진을 추가하세요.",
                    "Add photos below the album title and description."
                )
                .into());
            }
            Ok(out)
        }
        "music" => {
            let mix = serde_json::from_str::<Mix>(text).map_err(|e| {
                tr_fmt!(
                    "JSON {}행을 확인하세요.",
                    "Check line {} of the JSON.",
                    e.line()
                )
            })?;
            if !mix.valid() {
                return Err(tr!(
                    "제목과 곡 이름, 유효한 YouTube 링크가 하나 이상 필요합니다.",
                    "Include a title and at least one track with a name and valid YouTube link."
                )
                .into());
            }
            let mut out = format!("<h1>{}</h1>", escape(&mix.title));
            for b in mix.blocks {
                let tag = if b.youtube.is_some() { "h2" } else { "p" };
                write!(out, "<{tag}>{}</{tag}>", escape(&b.text)).unwrap();
            }
            Ok(out)
        }
        _ => Err(tr!("지원하지 않는 형식입니다.", "Unsupported format.").into()),
    }
}

// One optional public annotation per image. Private locations have no row.
#[derive(serde::Deserialize, serde::Serialize, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Place {
    pub file: String,
    pub mode: String,
    pub lat: f64,
    pub lng: f64,
    pub label: String,
    pub country: String,
    pub taken: String,
}

pub(crate) fn places(text: &str) -> Result<std::collections::BTreeMap<String, Place>, String> {
    let rows = text.lines().skip(2).map(str::trim);
    let files: std::collections::BTreeSet<_> = rows
        .clone()
        .filter_map(|row| row.split_once('|').map(|p| p.0.trim()))
        .collect();
    let mut result = std::collections::BTreeMap::new();
    let error = tr!(
        "사진 위치를 확인하세요. 사진당 공개 위치 하나만 지정할 수 있어요.",
        "Check the location. Only one public location per photo is allowed."
    );
    for raw in rows.filter_map(|row| row.strip_prefix("place:")) {
        let p: Place = serde_json::from_str(raw).map_err(|_| error)?;
        if !files.contains(p.file.as_str())
            || !matches!(p.mode.as_str(), "city" | "exact")
            || !(-90.0..=90.0).contains(&p.lat)
            || !(-180.0..=180.0).contains(&p.lng)
            || p.label.chars().count() > 80
            || p.label.contains(['\n', '\r'])
            || !(p.country.is_empty()
                || (p.country.len() == 2 && p.country.bytes().all(|c| c.is_ascii_uppercase())))
            || !(p.taken.is_empty()
                || (p.taken.len() == 16
                    && p.taken.is_ascii()
                    && routes::date(&p.taken[..10]) == p.taken[..10]
                    && p.taken.as_bytes()[10] == b'T'
                    && p.taken.as_bytes()[13] == b':'
                    && p.taken[11..13].parse::<u8>().is_ok_and(|v| v < 24)
                    && p.taken[14..].parse::<u8>().is_ok_and(|v| v < 60)))
            || result.insert(p.file.clone(), p).is_some()
        {
            return Err(error.into());
        }
    }
    Ok(result)
}
