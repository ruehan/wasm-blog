//! Public metadata is generated in the gateway, without a browser session.
use crate::{mix::Mix, routes};
use std::{collections::BTreeMap, fmt::Write};
use tiny_skia::*;

struct Page {
    url: String,
    title: String,
    kind: &'static str,
    date: String,
    description: String,
}
impl Page {
    fn new(url: String, title: &str, kind: &'static str, date: &str, description: &str) -> Self {
        Self {
            url,
            title: title.trim().into(),
            kind,
            date: routes::date(date),
            description: description.chars().take(160).collect(),
        }
    }
}
fn catalog(data: &[u8]) -> Vec<Page> {
    let files: BTreeMap<_, _> = routes::files(data).collect();
    let mut out: Vec<Page> = vec![];
    for (&path, &raw) in &files {
        if let Some(url) = routes::address(path) {
            let text = String::from_utf8_lossy(raw).replace("\r\n", "\n");
            let (meta, body) = text
                .strip_prefix("---\n")
                .and_then(|s| s.split_once("\n---\n"))
                .unwrap_or(("", &text));
            let date = meta
                .lines()
                .find_map(|l| l.strip_prefix("date:"))
                .unwrap_or("");
            let title = body
                .lines()
                .find_map(|l| l.strip_prefix("# "))
                .unwrap_or(path);
            let detail = body
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with(['#', '!', '`']))
                .unwrap_or("");
            out.push(Page::new(url, title, "글", date, detail));
        } else if path.starts_with("music/") && path.ends_with(".json") {
            if let Ok(m) = serde_json::from_slice::<Mix>(raw)
                && m.valid()
            {
                out.push(Page::new(
                    routes::collection(path),
                    &m.title,
                    "음악",
                    &m.date,
                    &m.blocks[0].text,
                ));
            }
        } else if path.starts_with("gallery/") && path.ends_with(".txt") {
            let Ok(text) = std::str::from_utf8(raw) else {
                continue;
            };
            let mut lines = text.lines().map(str::trim);
            let Some(title) = lines.next() else {
                continue;
            };
            let caption = lines.next().unwrap_or("");
            let date = lines
                .clone()
                .next()
                .and_then(|l| l.strip_prefix("date:"))
                .unwrap_or("");
            out.push(Page::new(
                routes::collection(path),
                title,
                "앨범",
                date,
                caption,
            ));
            for line in lines {
                let mut parts = line.splitn(3, '|').map(str::trim);
                let file = parts.next().unwrap();
                if !matches!(file, "@alpine" | "@coast" | "@opal") && !files.contains_key(file) {
                    continue;
                }
                let name = parts
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| file.rsplit('/').next().unwrap());
                out.push(Page::new(
                    routes::photo(path, file),
                    name,
                    "사진",
                    date,
                    parts.next().unwrap_or(title),
                ));
            }
        } else if path == "profile.json"
            && let Ok(v) = serde_json::from_slice::<serde_json::Value>(raw)
            && let Some(projects) = v["projects"].as_array()
        {
            for item in projects {
                let title = item["title"].as_str().unwrap_or("");
                let url = (0..)
                    .map(|i| routes::project(title, i))
                    .find(|url| !out.iter().any(|p| &p.url == url))
                    .unwrap();
                out.push(Page::new(
                    url,
                    title,
                    "프로젝트",
                    item["date"].as_str().unwrap_or(""),
                    item["detail"].as_str().unwrap_or(""),
                ));
            }
        }
    }
    out.sort_by(|a, b| b.date.cmp(&a.date));
    out
}
use crate::article::{escape, render};
fn rss(pages: &[Page], origin: &str) -> String {
    let mut xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><rss version="2.0"><channel><title>Galpi OS</title><link>{origin}/timeline/</link><description>갈피의 최신 활동</description><language>ko</language>"#
    );
    for page in pages.iter().filter(|p| p.kind != "앨범") {
        let url = format!("{origin}{}", page.url);
        write!(xml,"<item><title>{}</title><link>{url}</link><guid>{url}</guid><category>{}</category><description>{}</description>",escape(&page.title),page.kind,escape(&page.description)).unwrap();
        if page.date.len() == 10 {
            let month = page.date[5..7].parse::<usize>().unwrap();
            let name = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ][month - 1];
            write!(
                xml,
                "<pubDate>{} {name} {} 00:00:00 +0900</pubDate>",
                &page.date[8..],
                &page.date[..4]
            )
            .unwrap();
        }
        xml.push_str("</item>");
    }
    xml.push_str("</channel></rss>");
    xml
}
pub fn response(data: &[u8], path: &str, origin: &str) -> Option<(Vec<u8>, u32)> {
    if let Some(key) = path.strip_prefix("/media") {
        let (file, bytes) =
            routes::files(data).find(|(p, _)| routes::is_photo(p) && routes::url(p) == key)?;
        return Some((bytes.to_vec(), if file.ends_with(".png") { 5 } else { 9 }));
    }
    let pages = catalog(data);
    if path == "/sitemap.xml" {
        let mut xml = String::from(
            r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#,
        );
        for url in [
            "/",
            "/dev/",
            "/profile/",
            "/timeline/",
            "/gallery/",
            "/music/",
            "/projects/",
            "/read/",
        ]
        .into_iter()
        .chain(pages.iter().map(|p| p.url.as_str()))
        {
            write!(xml, "<url><loc>{origin}{}</loc></url>", escape(url)).unwrap();
        }
        xml.push_str("</urlset>");
        return Some((xml.into_bytes(), 6));
    }
    let reader = |head: &str, body: &str| {
        (
            include_str!("../web/read.html")
                .replace("<!--head-->", head)
                .replace("<!--body-->", body)
                .into_bytes(),
            0,
        )
    };
    if path == "/read/" {
        let mut list =
            String::from(r#"<nav>갈피<a href="/">데스크톱 열기</a></nav><main><h1>글 모음</h1>"#);
        if !pages.iter().any(|p| p.kind == "글") {
            list.push_str("<p>아직 공개된 글이 없습니다.</p>");
        }
        for p in pages.iter().filter(|p| p.kind == "글") {
            write!(
                list,
                r#"<p><small>{}</small><br><a href="/read{}">{}</a></p>"#,
                p.date,
                p.url,
                escape(&p.title)
            )
            .unwrap();
        }
        list.push_str("</main>");
        return Some(reader("<title>글 모음 · Galpi OS</title>", &list));
    }
    let plain = path.starts_with("/read/");
    let path = if plain {
        path.strip_prefix("/read")?
    } else {
        path
    };
    if path == "/feed.xml" {
        return Some((rss(&pages, origin).into_bytes(), 4));
    }
    let preview = path
        .strip_prefix("/preview")
        .and_then(|p| p.strip_suffix("card.png"));
    let path = preview.unwrap_or(path);
    let p = pages.iter().find(|p| p.url == path)?;
    if preview.is_some() {
        return Some((card(p)?, 5));
    }
    let title = escape(&p.title);
    let description = escape(&p.description);
    let head = format!(
        r#"<title>{title} · Galpi OS</title>
<link rel="canonical" href="{origin}{path}">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{description}">
<meta property="og:url" content="{origin}{path}">
<meta property="og:type" content="article">
<meta property="og:image" content="{origin}/preview{path}card.png">
<meta name="twitter:card" content="summary_large_image">"#
    );
    let mut shell = include_str!("../web/index.html").replace("<title>Galpi OS</title>", &head);
    if p.kind == "글" {
        let (file, raw) =
            routes::files(data).find(|(f, _)| routes::address(f).as_deref() == Some(path))?;
        let body = render(file, &String::from_utf8_lossy(raw));
        if plain {
            return Some(reader(
                &head,
                &format!(
                    r#"<nav><a href="/read/">갈피 · 글 모음</a><a href="{path}">데스크톱에서 열기 ↗</a></nav><main><small>{}</small><article>{body}</article></main>"#,
                    p.date
                ),
            ));
        }
        shell=shell.replace("<!--article-->",&format!(r#"<noscript><style>body{{overflow:auto}}main{{display:none}}article{{max-width:42rem;margin:auto;padding:1rem;line-height:1.8;overflow-wrap:anywhere}}img{{max-width:100%}}pre{{overflow:auto}}</style><article><a href="/read{path}">읽기 전용 페이지</a>{body}</article></noscript>"#));
    } else if plain {
        return None;
    }
    Some((shell.into_bytes(), 0))
}

// Build title cards from the bundled typeface. No host fonts or remote assets.
struct Outline(PathBuilder);
impl ttf_parser::OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y)
    }
    fn quad_to(&mut self, x: f32, y: f32, u: f32, v: f32) {
        self.0.quad_to(x, y, u, v)
    }
    fn curve_to(&mut self, x: f32, y: f32, u: f32, v: f32, a: f32, b: f32) {
        self.0.cubic_to(x, y, u, v, a, b)
    }
    fn close(&mut self) {
        self.0.close()
    }
}
fn card(p: &Page) -> Option<Vec<u8>> {
    let mut pic = Pixmap::new(1200, 630)?;
    let font = ttf_parser::Face::parse(include_bytes!("../assets/GalpiBold.ttf"), 0).ok()?;
    let mut paint = Paint::default();
    let hue = match p.kind {
        "음악" => [111, 66, 184],
        "사진" | "앨범" => [0, 122, 129],
        "프로젝트" => [184, 60, 94],
        _ => [20, 107, 183],
    };
    paint.shader = LinearGradient::new(
        Point::from_xy(0., 0.),
        Point::from_xy(1200., 630.),
        vec![
            GradientStop::new(0., Color::from_rgba8(13, 29, 59, 255)),
            GradientStop::new(1., Color::from_rgba8(hue[0], hue[1], hue[2], 255)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )?;
    pic.fill_rect(
        Rect::from_xywh(0., 0., 1200., 630.)?,
        &paint,
        Transform::identity(),
        None,
    );
    paint.set_color_rgba8(255, 255, 255, 22);
    for r in [420., 320., 220.] {
        pic.fill_path(
            &PathBuilder::from_circle(1120., 56., r)?,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    paint.set_color_rgba8(255, 255, 255, 255);
    for (text, size, mut y) in [
        (format!("Galpi OS    /    {}", p.kind), 34., 112.),
        (p.title.clone(), 68., 310.),
        (p.date.clone(), 32., 540.),
    ] {
        let scale = size / font.units_per_em() as f32;
        let mut x = 80.;
        for c in text.chars() {
            let Some(id) = font.glyph_index(c) else {
                continue;
            };
            let width = font.glyph_hor_advance(id)? as f32 * scale;
            if x + width > 1120. {
                if y > 350. {
                    break;
                }
                y += 90.;
                x = 80.;
            }
            let mut path = Outline(PathBuilder::new());
            font.outline_glyph(id, &mut path);
            if let Some(path) = path.0.finish() {
                pic.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    Transform::from_row(scale, 0., 0., -scale, x, y),
                    None,
                );
            }
            x += width;
        }
    }
    pic.encode_png().ok()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rss_and_card_escape_public_text() {
        let mut data = vec![];
        for s in [
            "posts/a.md",
            "---\ndate: 2026-12-24\n---\n# A & B\n\n<script>",
        ] {
            data.extend((s.len() as u32).to_le_bytes());
            data.extend(s.as_bytes());
        }
        let load = |path| response(&data, path, "https://example.org").unwrap().0;
        let xml = String::from_utf8(load("/feed.xml")).unwrap();
        assert!(xml.contains("A &amp; B"));
        assert!(xml.contains("24 Dec 2026"));
        let html = String::from_utf8(load("/posts/a/")).unwrap();
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("https://example.org/preview/posts/a/card.png"));
        let plain = String::from_utf8(load("/read/posts/a/")).unwrap();
        assert!(plain.contains("<h1>A &amp; B</h1>"));
        assert!(plain.contains("&lt;script&gt;"));
        let reader = plain.replacen(r#"<script defer src="/language.js"></script>"#, "", 1);
        assert!(!reader.contains("<script"));
        let map = String::from_utf8(load("/sitemap.xml")).unwrap();
        assert!(map.contains("<loc>https://example.org/posts/a/</loc>"));
        assert!(map.matches("<loc>https://example.org/posts/a/").count() == 1);
        assert!(load("/preview/posts/a/card.png").starts_with(b"\x89PNG"));
        assert!(response(&data, "/posts/missing/", "").is_none());
    }
}
