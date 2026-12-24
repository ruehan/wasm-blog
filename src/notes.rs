use super::*;
use design::*;

impl Desktop {
    pub(super) fn note_index(&mut self, a: Rect, t: Theme) {
        let ids = self.dev_posts();
        let width = (a.w - (a.w * 0.1).clamp(30., 84.)).min(740.);
        let x = a.x + (a.w - width) * 0.5;
        let y = a.y + if a.h < 400. { 58. } else { 76. };
        let narrow = width < 440.;
        self.canvas.text(
            r(x, y, width - 136., 40.),
            "개발 노트",
            if narrow { 21. } else { 27. },
            t.ink,
            true,
        );
        let tabs = r(x + width - 132., y, 132., 40.);
        self.canvas.alpha(tabs, 14., t.line, 112);
        for (k, label) in ["전체", "책갈피"].into_iter().enumerate() {
            let op = Op::NoteSaved(k == 1);
            let tab = r(tabs.x + 3. + k as f32 * 63., y + 3., 63., 34.);
            let active = self.notes.saved == (k == 1);
            if active || self.hot(op) {
                self.canvas
                    .panel(tab, 11., if active { t.bg } else { t.hover });
            }
            self.canvas.center(
                tab,
                label,
                13.,
                if active { t.accent } else { t.muted },
                active,
            );
            self.add(Some(READER), tab, op, label);
        }
        let top = y + if a.h < 400. { 48. } else { 64. };
        let available = a.bottom() - top - 12.;
        let min_h = if narrow { 83. } else { 98. };
        let paging = available < ids.len() as f32 * min_h;
        let height = available - if paging { 44. } else { 0. };
        let count = ((height / min_h) as usize).max(1);
        let pages = ids.len().div_ceil(count).max(1);
        self.notes.page = self.notes.page.min(pages - 1);
        let page = self.notes.page;
        let row = (height / (ids.len().min(count).max(1) as f32)).min(128.);
        if ids.is_empty() {
            self.canvas.center(
                r(x, top, width, height),
                if self.notes.saved {
                    "책갈피에 추가한 개발 글이 없습니다"
                } else {
                    "아직 개발 글이 없습니다"
                },
                14.,
                t.muted,
                false,
            );
        }
        for (j, &i) in ids.iter().skip(page * count).take(count).enumerate() {
            let area = r(x - 8., top + j as f32 * row, width + 16., row);
            let op = Op::Note(i);
            if self.hot(op) {
                self.canvas.panel(area, 14., t.hover);
            } else if j > 0 {
                self.canvas.panel(r(x, area.y, width, 1.), 0., t.line);
            }
            let mid = area.y + row * 0.5;
            let post = &self.posts[i];
            let (symbol, light, deep) = match post.meta.split_whitespace().next() {
                Some("GPU") => ("GPU", 0x558ef9, 0x2647aa),
                Some("Wasm") => ("W", 0x9c85fa, 0x5835b0),
                Some("제작기") => ("UI", 0x39bdb6, 0x126679),
                _ => ("</>", 0x425777, 0x14243b),
            };
            let side = if narrow { 48. } else { 68. };
            let c = &mut self.canvas;
            let cover = r(x, mid - side / 2., side, side);
            c.enamel(cover, 14., light, deep);
            c.center(cover, symbol, side * 0.31, WHITE, true);
            let left = x + side + if narrow { 13. } else { 21. };
            let w = x + width - left - 22.;
            let detail = !narrow && row >= 96.;
            let ty = mid - if detail { 38. } else { 26. };
            c.title_line(r(left, ty, w, 21.), &post.meta, 12., t.accent, true);
            c.title_line(
                r(left, ty + 21., w, 30.),
                &post.title,
                if narrow { 16. } else { 20. },
                t.ink,
                true,
            );
            if detail
                && let Some(p) = post
                    .blocks
                    .iter()
                    .find(|b| matches!(b.style, Style::Paragraph))
            {
                c.title_line(r(left, ty + 54., w, 24.), &p.text, 14., t.muted, false);
            }
            if self.marks[i] {
                icons::ribbon(c, x + width - 7., mid, 18., t.accent);
            } else {
                c.line(
                    &[
                        (x + width - 10., mid - 5.),
                        (x + width - 5., mid),
                        (x + width - 10., mid + 5.),
                    ],
                    1.6,
                    t.muted,
                );
            }
            self.add(Some(READER), area, op, "개발 글");
        }
        if pages > 1 {
            let y = a.bottom() - 53.;
            self.canvas.center(
                r(x, y, width, 40.),
                &format!("{}  /  {pages}", page + 1),
                13.,
                t.muted,
                true,
            );
            for (next, left, label) in [
                (page.wrapping_sub(1), x, "이전 목록"),
                (page + 1, x + width - 84., "다음 목록"),
            ] {
                if next >= pages {
                    continue;
                }
                let b = r(left, y, 84., 40.);
                let op = Op::NotePage(next);
                if self.hot(op) {
                    self.canvas.panel(b, 12., t.hover);
                }
                self.canvas.center(b, label, 13., t.accent, true);
                self.add(Some(READER), b, op, label);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dev_index_and_file_reader_share_documents() {
        let mut data = Vec::new();
        for entry in [
            "posts/a.md",
            "---\nsection: dev\n---\n# A",
            "posts/b.md",
            "# B",
            "posts/c.md",
            "---\nsection: dev\n---\n# C",
        ] {
            data.extend((entry.len() as u32).to_le_bytes());
            data.extend(entry.as_bytes());
        }
        let mut app = Desktop::new("/dev/", &data, true);
        app.resize(1280., 800., 1.);
        assert_eq!(app.address(), "/dev/");
        assert_eq!(app.dev_posts(), [0, 2]);
        app.pick(0);
        app.dispatch(READER, abi::PIN, 0);
        app.show_notes();
        app.notes.saved = true;
        assert_eq!(app.dev_posts(), [0]);
        app.pick(0);
        app.cycle(1);
        assert_eq!(app.address(), "/posts/c/");
        app.cycle(1);
        assert_eq!(app.address(), "/posts/a/");
        app.navigate("/dev/");
        assert!(app.notes.index);
        app.dispatch(FILES, abi::OPEN, 1);
        assert_eq!(app.address(), "/posts/b/");
    }
}
