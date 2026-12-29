//! Draft previews run in Wasm. Publishing remains a separate file picker action.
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

use super::{
    Desktop, abi,
    design::{Theme, Tone},
    wm::{Op, Rect, STUDIO, r},
};

#[derive(Default)]
pub(super) struct Editor {
    pub kind: i32,
    pub mode: i32,
    pub command: i32,
}

fn body(frame: Rect) -> Rect {
    let pad = if frame.w < 560. { 10. } else { 16. };
    let top = if frame.w < 560. { 96. } else { 60. };
    r(
        frame.x + pad,
        frame.y + top,
        frame.w - 2. * pad,
        frame.h - top - pad,
    )
}

#[wasm_bindgen]
impl Desktop {
    pub fn open_studio(&mut self) {
        if !self.studio_active || self.lock.active {
            return;
        }
        self.dismiss_welcome();
        self.menu = 0;
        self.launch(STUDIO);
        self.invalidate();
    }
    pub fn studio_save(&mut self) {
        if self.studio_active && self.wm.visible(STUDIO) && !self.lock.active && self.menu == 0 {
            self.dispatch(STUDIO, abi::EXEC, 1);
            self.invalidate();
        }
    }
    pub fn studio_kind(&mut self, kind: i32) {
        if self.studio_active && self.kernel.info(STUDIO).is_some() {
            self.dispatch(STUDIO, abi::OPEN, kind);
            self.invalidate();
        }
    }
    // Empty means destroy the editor. A single zero suspends its native inputs
    // while the desktop is locked, covered or on a different workspace.
    pub fn studio_surface(&mut self) -> Vec<f32> {
        if !self.studio_active || self.kernel.info(STUDIO).is_none() {
            return vec![];
        }
        if self.lock.active
            || self.menu != 0
            || (self.wm.front == crate::wm::READER && self.reading.focus && !self.notes.index)
            || (self.wm.front == crate::wm::GALLERY && self.gallery.view.full)
            || !self.wm.visible(STUDIO)
            || self.reveal[STUDIO] < 1.
            || (!self.wm.tiled && self.wm.front != STUDIO)
        {
            return vec![0.];
        }
        let a = self.wm.windows[STUDIO].pos;
        let b = body(r(a.x, a.y + 46., a.w, a.h - 46.));
        vec![
            b.x,
            b.y,
            b.w,
            b.h,
            self.editor.kind as f32,
            if b.w < 620. && self.editor.mode == 0 {
                1.
            } else {
                self.editor.mode as f32
            },
            self.dark as u8 as f32,
            std::mem::take(&mut self.editor.command) as f32,
            self.kernel.info(STUDIO).unwrap().0 as f32,
        ]
    }
}
impl Desktop {
    pub(super) fn studio_window(&mut self, frame: Rect, t: Theme) {
        if !self.studio_active {
            return;
        }
        let b = body(frame);
        let small = frame.w < 560.;
        let y = frame.y + 11.;
        let step = if small {
            (b.w + 4.) / 3.
        } else {
            (b.w * 0.135).min(92.)
        };
        for (idx, name) in ["개발 노트", "사진 앨범", "음악"].into_iter().enumerate() {
            let a = r(b.x + step * idx as f32, y, step - 4., 36.);
            let op = Op::StudioView(abi::OPEN, idx as i32);
            self.control_face(a, op, name, Tone::toggle(self.editor.kind == idx as i32), t);
            self.add(Some(STUDIO), a, op, name);
        }
        let y = if small { y + 41. } else { y };
        let left = if small { b.x } else { b.x + step * 3. + 12. };
        let n = if b.w < 620. { 2 } else { 3 };
        let w = ((b.right() - left - 136.) / n as f32).min(76.);
        for (i, (mode, name)) in [(1, "편집"), (2, "미리보기"), (0, "분할")]
            .into_iter()
            .take(n)
            .enumerate()
        {
            let a = r(left + i as f32 * w, y, w - 3., 36.);
            let op = Op::StudioView(abi::LIST, mode);
            let active = if n == 2 && self.editor.mode == 0 {
                1
            } else {
                self.editor.mode
            };
            self.control_face(
                a,
                op,
                if name == "미리보기" && w < 66. {
                    "보기"
                } else {
                    name
                },
                Tone::toggle(mode == active),
                t,
            );
            self.add(Some(STUDIO), a, op, name);
        }
        for (cmd, x, w, label) in [
            (1, b.right() - 129., 56., "저장"),
            (2, b.right() - 69., 69., "로그아웃"),
        ] {
            let op = Op::StudioView(abi::EXEC, cmd);
            let a = r(x, y, w, 36.);
            self.control_face(
                a,
                op,
                label,
                if cmd == 1 {
                    Tone::Primary
                } else {
                    Tone::Normal
                },
                t,
            );
            self.add(
                Some(STUDIO),
                a,
                op,
                if cmd == 1 { "서버에 저장" } else { label },
            );
        }
        if !self.wm.tiled && self.wm.front != STUDIO {
            self.canvas
                .center(b, "눌러서 편집 계속하기", 15., t.muted, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authenticated_window_owns_mode_and_closes_on_logout() {
        let mut os = Desktop::new("/studio/", &[], true);
        os.resize(1440., 900., 1.);
        os.frame(0.);
        os.open_studio();
        assert!(os.kernel.info(STUDIO).is_none());
        os.studio_session(true);
        os.open_studio();
        os.frame(16.);
        assert_eq!(os.address(), "/studio/");
        let pid = os.kernel.info(STUDIO).unwrap().0;
        assert!(os.studio_surface().len() >= 8);
        os.dispatch(STUDIO, abi::LIST, 2);
        os.studio_kind(1);
        assert_eq!((os.editor.kind, os.editor.mode), (1, 0));
        os.studio_kind(0);
        assert_eq!(os.editor.mode, 2);
        os.studio_save();
        assert_eq!(os.studio_surface()[7], 1.);
        assert_eq!(os.studio_surface()[7], 0.);
        os.wm.hide(STUDIO, false);
        assert_eq!(os.studio_surface(), vec![0.]);
        os.open_studio();
        assert_eq!(os.kernel.info(STUDIO).unwrap().0, pid);
        os.studio_session(false);
        assert!(os.studio_surface().is_empty());
        assert!(!os.wm.visible(STUDIO));
        assert!(os.kernel.info(STUDIO).is_none());
        os.launch(STUDIO);
        assert!(!os.wm.open(STUDIO));
    }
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
