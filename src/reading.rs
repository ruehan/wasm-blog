use super::*;
use Action::*;
use design::*;
const KEY: &str = "galpi:reading-style:v1";
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Options,
    Focus,
    Size(i8),
    Spacing(i8),
    Copy(usize),
}
#[derive(Default)]
pub(super) struct Reading {
    pub focus: bool,
    pub viewport: f32,
    pub options: bool,
    pub size: i8,
    leading: i8,
    pending: String,
    pub copied: Option<usize>,
}
impl Reading {
    pub fn load() -> Self {
        let (size, leading) =
            serde_json::from_str::<(i8, i8)>(&storage::read(KEY)).unwrap_or_default();
        Self {
            size: size.clamp(-2, 8),
            leading: leading.clamp(-2, 3),
            ..Default::default()
        }
    }
    pub fn spacing(&self) -> f32 {
        1.7 + self.leading as f32 * 0.15
    }
}
#[wasm_bindgen]
impl Desktop {
    pub fn take_code(&mut self) -> String {
        std::mem::take(&mut self.reading.pending)
    }
    pub fn reset_copy(&mut self) {
        self.reading.copied = None;
        self.invalidate();
    }
}
impl Desktop {
    pub(super) fn read_action(&mut self, a: Action) {
        let p = &mut self.reading;
        match a {
            Focus => {
                p.focus = !p.focus;
                p.options = false;
                self.notes.choosing = false;
            }
            Options => {
                p.options = !p.options;
                self.notes.choosing = false;
            }
            Size(d) => p.size = (p.size + d).clamp(-2, 8),
            Spacing(d) => p.leading = (p.leading + d).clamp(-2, 3),
            Copy(i) => {
                if let Some(b) = self.posts[self.selected].blocks.get(i)
                    && matches!(b.style, Style::Code)
                {
                    p.pending = b.text.clone();
                    p.copied = Some(i);
                }
            }
        }
        if matches!(a, Size(_) | Spacing(_)) {
            storage::write(KEY, &serde_json::to_string(&(p.size, p.leading)).unwrap());
        }
        self.invalidate();
    }
    pub(super) fn read_key(&mut self, key: &str) -> bool {
        match key {
            "Escape" if self.reading.options => self.read_action(Options),
            "Escape" if self.reading.focus && !self.notes.choosing => self.read_action(Focus),
            "f" | "F" => self.read_action(Focus),
            "Home" => self.scroll_by(-self.limit),
            "End" => self.scroll_by(self.limit),
            "PageDown" | "PageUp" => self.scroll_by(
                (self.reading.viewport - 28.).max(1.) * if key == "PageDown" { 1. } else { -1. },
            ),
            _ => return false,
        }
        true
    }
    pub(super) fn read_button(
        &mut self,
        b: Rect,
        a: Action,
        text: &str,
        label: &'static str,
        t: Theme,
    ) {
        let op = Op::Reading(a);
        self.control_face(
            b,
            op,
            text,
            if a == Options && self.reading.options || a == Focus && self.reading.focus {
                Tone::Selected
            } else {
                Tone::Normal
            },
            t,
        );
        self.add(Some(READER), b, op, label);
    }
    pub(super) fn read_options(&mut self, a: Rect, t: Theme) {
        let b = r(a.right() - a.w.min(288.), a.y, a.w.min(288.), 158.);
        self.add(Some(READER), a, Op::Reading(Options), "");
        self.canvas.shadow(b, 14.);
        self.canvas.panel(b, 14., t.bg);
        self.add(Some(READER), b, Op::None, "");
        for (i, (name, value, minus, plus, lower, higher)) in [
            (
                tr!("글자 크기", "Text size"),
                format!("{:+}", self.reading.size),
                Size(-1),
                Size(1),
                tr!("글자 작게", "Smaller text"),
                tr!("글자 크게", "Larger text"),
            ),
            (
                tr!("줄 간격", "Line height"),
                format!("{:.2}", self.reading.spacing()),
                Spacing(-1),
                Spacing(1),
                tr!("줄 간격 줄이기", "Reduce spacing"),
                tr!("줄 간격 늘리기", "Increase spacing"),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = b.y + 10. + i as f32 * 48.;
            self.canvas
                .text(r(b.x + 15., y, b.w - 160., 38.), name, 13., t.ink, true);
            self.read_button(r(b.right() - 146., y, 38., 38.), minus, "−", lower, t);
            self.canvas.center(
                r(b.right() - 108., y, 56., 38.),
                &value,
                14.,
                t.accent,
                true,
            );
            self.read_button(r(b.right() - 52., y, 38., 38.), plus, "+", higher, t);
        }
        let link = r(b.x + 12., b.bottom() - 48., b.w - 24., 38.);
        self.control_face(
            link,
            Op::PlainArticle,
            tr!("일반 읽기 페이지 ↗", "Reader page ↗"),
            Tone::Normal,
            t,
        );
        self.add(
            Some(READER),
            link,
            Op::PlainArticle,
            tr!("일반 읽기 페이지 열기", "Open reader page"),
        );
    }
}
pub(super) fn related(posts: &[Post], i: usize) -> Vec<usize> {
    let p = &posts[i];
    let mut ids: Vec<_> = (0..posts.len())
        .filter(|&j| j != i && posts[j].dev == p.dev)
        .collect();
    ids.sort_by_key(|&j| (posts[j].tag != p.tag, i.abs_diff(j)));
    ids.truncate(2);
    ids
}

// Highlight common programming tokens without changing the copied source.
pub(super) fn highlight(mut s: &str, dark: bool) -> Vec<(&str, u32)> {
    let palette = if dark {
        [0xdfeaf7, 0xc1a6ff, 0x77debc, 0xffb875, 0x98adbf, 0x74d6ff]
    } else {
        [0x25354d, 0x753bb8, 0x007357, 0xb04b19, 0x586c77, 0x0965a4]
    };
    let mut spans = vec![];
    while let Some(c) = s.chars().next() {
        let (n, k) = if s.starts_with("//") || s.starts_with("# ") {
            (s.find('\n').unwrap_or(s.len()), 4)
        } else if let Some(inner) = s.strip_prefix("/*") {
            (inner.find("*/").map_or(s.len(), |i| i + 4), 4)
        } else if matches!(c, '"' | '\'' | '`') {
            let mut escape = false;
            let mut end = s.len();
            for (i, ch) in s.char_indices().skip(1) {
                if ch == '\n' {
                    end = i;
                    break;
                }
                if !escape && ch == c {
                    end = i + 1;
                    break;
                }
                escape = ch == '\\' && !escape;
            }
            (end, 2)
        } else if c.is_alphanumeric() || c == '_' {
            let n = s
                .find(|ch: char| !ch.is_alphanumeric() && ch != '_')
                .unwrap_or(s.len());
            (
                n,
                match &s[..n] {
                    "let" | "mut" | "pub" | "use" | "struct" | "impl" | "self" | "fn" | "match"
                    | "enum" | "for" | "in" | "if" | "else" | "return" | "const" | "var"
                    | "function" | "class" | "def" | "import" | "from" | "async" | "await"
                    | "while" | "export" | "true" | "false" | "None" | "Some" | "type" | "as" => 1,
                    _ if c.is_ascii_digit() => 3,
                    _ if s[n..].starts_with(['(', '!']) || c.is_uppercase() => 5,
                    _ => 0,
                },
            )
        } else {
            (c.len_utf8(), 0)
        };
        spans.push((&s[..n], palette[k]));
        s = &s[n..];
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syntax_colors_preserve_source() {
        let source = r#"let name = "갈피 ✨"; // 설명"#;
        for dark in [true, false] {
            let spans = highlight(source, dark);
            assert!(spans.len() > 1);
            assert_eq!(
                spans.into_iter().map(|(s, _)| s).collect::<String>(),
                source
            );
        }
    }
}
