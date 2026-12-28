use serde::{Deserialize, Serialize};
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Mix {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    pub title: String,
    pub blocks: Vec<Entry>,
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub youtube: Option<String>,
}
impl Mix {
    pub fn songs(&self) -> usize {
        self.blocks.iter().filter(|e| e.youtube.is_some()).count()
    }
    pub fn valid(&self) -> bool {
        !self.title.trim().is_empty()
            && self.songs() > 0
            && self.blocks.iter().all(|b| {
                !b.text.trim().is_empty() && b.youtube.as_deref().is_none_or(|s| video(s).is_some())
            })
    }
}
// Only emit a canonical URL constructed from a validated video ID.
pub fn video(raw: &str) -> Option<String> {
    let s = raw.trim();
    let s = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(s);
    let (host, path) = s.split_once('/')?;
    let path = path.split('#').next()?;
    let id = match host {
        "youtu.be" => path.split('?').next()?,
        "youtube.com" | "www.youtube.com" | "music.youtube.com" | "m.youtube.com" => {
            if let Some(q) = path.strip_prefix("watch?") {
                q.split('&').find_map(|pair| pair.strip_prefix("v="))?
            } else {
                let (kind, id) = path.split_once('/')?;
                if !matches!(kind, "embed" | "shorts" | "live") {
                    return None;
                }
                id.split('?').next()?
            }
        }
        _ => return None,
    };
    (id.len() == 11
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')))
    .then(|| format!("https://www.youtube.com/watch?v={id}"))
}
