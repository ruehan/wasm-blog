//! Search snapshots mounted content when opened, including locally edited captions and mixes.
use super::*;
use dashboard::Action::{Mix, Photo, Project};
use design::*;

struct Item {
    title: String,
    category: &'static str,
    detail: String,
    icon: usize,
    op: Op,
    heading: String,
    text: String,
}

#[derive(Default)]
pub(super) struct Search {
    items: Vec<Item>,
    results: Vec<usize>,
    query: String,
    selected: usize,
    first: usize,
    previous: u8,
    wheel: f32,
    snippet: String,
}

// Parse a bounded arithmetic expression without executing user input.
fn calculate(raw: &str) -> Option<String> {
    fn expr(s: &mut &str, min: u8) -> Option<f64> {
        *s = s.trim_start();
        let mut v = match s.as_bytes().first()? {
            b'(' => {
                *s = &s[1..];
                let n = expr(s, 0)?;
                *s = s.trim_start().strip_prefix(')')?;
                n
            }
            b'-' => {
                *s = &s[1..];
                -expr(s, 3)?
            }
            _ => {
                let end = s
                    .find(|c: char| !c.is_ascii_digit() && c != '.')
                    .unwrap_or(s.len());
                let n = s[..end].parse::<f64>().ok()?;
                *s = &s[end..];
                n
            }
        };
        loop {
            *s = s.trim_start();
            let op = s.as_bytes().first().copied();
            let prec = match op {
                Some(b'+' | b'-') => 1,
                Some(b'*' | b'/') => 2,
                _ => break,
            };
            if prec < min {
                break;
            }
            *s = &s[1..];
            let rhs = expr(s, prec + 1)?;
            v = match op {
                Some(b'+') => v + rhs,
                Some(b'-') => v - rhs,
                Some(b'*') => v * rhs,
                _ => v / rhs,
            };
            if !v.is_finite() {
                return None;
            }
        }
        Some(v)
    }
    if raw.len() > 160 || !raw.contains(['+', '-', '*', '/']) {
        return None;
    }
    let mut tail = raw;
    let n = expr(&mut tail, 0)?;
    if !tail.is_empty() || !n.is_finite() {
        return None;
    }
    Some(if n.abs() >= 1e-9 && n.abs() < 1e12 {
        format!("{n:.12}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    } else {
        n.to_string()
    })
}
impl Search {
    fn push(&mut self, title: &str, category: &'static str, detail: &str, icon: usize, op: Op) {
        self.items.push(Item {
            title: title.into(),
            category,
            detail: detail.split_whitespace().collect::<Vec<_>>().join(" "),
            icon,
            op,
            heading: title.to_lowercase(),
            text: format!("{category} {} {detail}", app_names()[icon]).to_lowercase(),
        });
    }
    fn filter(&mut self) {
        self.first = 0;
        self.selected = 0;
        self.wheel = 0.;
        let q = self.query.trim().to_lowercase();
        if self
            .items
            .last()
            .is_some_and(|i| i.category == tr!("계산기", "Calculator"))
        {
            self.items.pop();
        }
        if let Some(n) = calculate(&q) {
            self.push(
                &n,
                tr!("계산기", "Calculator"),
                &tr_fmt!(
                    "{q} = {n} · Enter로 이어서 계산",
                    "{q} = {n} · Enter to continue"
                ),
                TERM,
                Op::None,
            );
            self.results = vec![self.items.len() - 1];
            self.update_snippet();
            return;
        }
        let words = q.split_whitespace().collect::<Vec<_>>();
        let mut ranked = Vec::new();
        for (i, item) in self.items.iter().enumerate() {
            if !words
                .iter()
                .all(|w| item.heading.contains(w) || item.text.contains(w))
            {
                continue;
            }
            let score = if item.heading == q || item.category == q {
                0
            } else if item.heading.starts_with(&q) {
                1
            } else if words.iter().all(|w| item.heading.contains(w)) {
                2
            } else {
                3
            };
            ranked.push((score, i));
        }
        ranked.sort_unstable();
        self.results = ranked.into_iter().map(|(_, i)| i).collect();
        self.update_snippet();
    }
    fn update_snippet(&mut self) {
        self.snippet = self
            .item(self.selected)
            .map(|item| item.excerpt(&self.query))
            .unwrap_or_default();
    }
    fn item(&self, i: usize) -> Option<&Item> {
        self.results.get(i).map(|&id| &self.items[id])
    }
    pub fn label(&self, i: usize) -> String {
        self.item(i)
            .map_or_else(String::new, |it| format!("{} · {}", it.category, it.title))
    }
    pub fn summary(&self) -> String {
        tr_fmt!(
            "통합 검색 · 결과 {}개 · {}",
            "Search · {} results · {}",
            self.results.len(),
            self.label(self.selected)
        )
    }
}

impl Desktop {
    pub(super) fn open_search(&mut self) {
        let mut s = Search {
            previous: if self.menu == 5 { self.menu } else { 0 },
            ..Default::default()
        };
        let aliases = [
            tr!(
                "Files · 폴더와 문서 탐색",
                "Files · Browse documents and folders"
            ),
            tr!("Reader · 개발 글과 책갈피", "Reader · Posts and bookmarks"),
            tr!("Terminal · 명령어 실행", "Terminal · Run commands"),
            tr!(
                "Monitor · 프로세스와 메모리",
                "Monitor · Processes and memory"
            ),
            tr!(
                "Settings · 테마와 작업 환경",
                "Settings · Themes and preferences"
            ),
            tr!("Gallery · 사진과 앨범", "Gallery · Photos and albums"),
            tr!("Music · 음악과 글", "Music · Stories and tracks"),
            tr!("Profile · 소개와 링크", "Profile · Bio and links"),
            tr!("Projects · 프로젝트 모음", "Projects · Portfolio"),
            tr!("Timeline · 최신 활동", "Timeline · Recent activity"),
            tr!("Studio · 비공개 초안 작성", "Studio · Private drafts"),
            tr!(
                "Garage · 자동차 차량 3D 모델 렌더링",
                "Garage · 3D cars and renders"
            ),
        ];
        for (i, name) in app_names().iter().enumerate() {
            if i == STUDIO && !self.studio_active {
                continue;
            }
            s.push(name, tr!("앱", "App"), aliases[i], i, Op::Launch(i));
        }
        for (id, file) in self.vfs.files.iter().enumerate() {
            let (kind, body) = match file.target {
                Op::Launch(_) => continue,
                Op::Result(i) => {
                    let p = &self.posts[i];
                    let body = p
                        .blocks
                        .iter()
                        .map(|b| b.text.as_str())
                        .collect::<Vec<_>>()
                        .join(" ");
                    (
                        if p.dev {
                            tr!("개발 노트", "Dev Notes")
                        } else {
                            tr!("문서", "Documents")
                        },
                        format!("{}  {}\n{}", p.meta, p.tag, body),
                    )
                }
                Op::Album(a) => (
                    tr!("앨범", "Album"),
                    self.gallery.albums[a].description().to_owned(),
                ),
                Op::Board(Photo(a, i)) => {
                    let album = &self.gallery.albums[a];
                    (
                        tr!("사진", "Photos"),
                        format!("{} · {}", album.title, album.photos[i].description()),
                    )
                }
                Op::Board(Mix(i)) => (tr!("큐레이션", "Mixes"), self.music.searchable(i)),
                Op::Board(Project(i)) => {
                    let p = &self.profile.projects()[i];
                    (
                        tr!("프로젝트", "Projects"),
                        format!(
                            "{} · {}\n{}\n{}",
                            p.status,
                            p.stack.join(" · "),
                            p.detail,
                            p.body
                        ),
                    )
                }
                Op::Board(dashboard::Action::Bio) => (
                    tr!("프로필", "Profile"),
                    self.profile.summary().1.to_owned(),
                ),
                _ => unreachable!(),
            };
            let body = format!("{}\n{body}", self.vfs.display_path(id));
            s.push(
                &file.title,
                kind,
                &format!("{body}\n/{}", file.path),
                file.icon,
                file.target,
            );
        }
        for (name, detail, op) in [
            (
                tr!("다크 모드 전환", "Toggle dark mode"),
                tr!("dark · 화면 색상 변경", "dark · Change appearance"),
                Op::Dark,
            ),
            (
                tr!("자동 배치 전환", "Toggle tiling"),
                tr!("tile · 창 정렬", "tile · Arrange windows"),
                Op::Tile,
            ),
            (
                tr!("바탕화면 보기", "Show desktop"),
                tr!(
                    "desktop · 창 숨기기 또는 복원",
                    "desktop · Hide or restore windows"
                ),
                Op::Desktop,
            ),
            (tr!("화면 잠금", "Lock screen"), "lock", Op::Lock),
            (
                tr!("알림 센터", "Notifications"),
                "notifications",
                Op::Inbox,
            ),
        ] {
            s.push(name, tr!("시스템", "System"), detail, PREFS, op);
        }
        s.filter();
        self.search = s;
        self.menu = 1;
        self.hover = None;
        self.invalidate();
    }
    pub(super) fn close_search(&mut self) {
        self.menu = self.search.previous;
        self.search = Search::default();
        self.invalidate();
    }
    pub(super) fn open_result(&mut self, i: usize) {
        if self.menu != 1 {
            return;
        }
        let Some(item) = self.search.item(i) else {
            return;
        };
        if item.category == tr!("계산기", "Calculator") {
            self.search.query = item.title.clone();
            self.search.filter();
            self.invalidate();
            return;
        }
        let op = item.op;
        self.search = Search::default();
        self.menu = 0;
        self.hover = None;
        self.invalidate();
        self.open_content(op);
    }
    pub(super) fn preview_result(&mut self, i: usize) {
        if i != self.search.selected && i < self.search.results.len() {
            self.search.selected = i;
            self.search.update_snippet();
            self.invalidate();
        }
    }
    pub(super) fn move_result(&mut self, delta: isize) {
        let i = self
            .search
            .selected
            .saturating_add_signed(delta)
            .min(self.search.results.len().saturating_sub(1));
        self.preview_result(i);
    }
    pub(super) fn search_wheel(&mut self, dy: f32) {
        self.search.wheel += dy;
        let steps = (self.search.wheel / 46.) as isize;
        self.search.wheel %= 46.;
        self.move_result(steps);
    }
    pub(super) fn search_key(&mut self, key: &str) -> bool {
        match key {
            "Escape" => self.close_search(),
            "Enter" => self.open_result(self.search.selected),
            "ArrowDown" => self.move_result(1),
            "ArrowUp" => self.move_result(-1),
            "Home" => self.preview_result(0),
            "End" => self.move_result(isize::MAX),
            _ => {
                if key == "Backspace" {
                    self.search.query.pop();
                } else if key.chars().count() == 1 {
                    if self.search.query.len() >= 160 {
                        return true;
                    }
                    self.search.query.push_str(key);
                } else {
                    return false;
                }
                self.search.filter();
                self.invalidate();
            }
        }
        true
    }
}

impl Item {
    fn excerpt(&self, query: &str) -> String {
        let body = &self.detail;
        let lower = body.to_lowercase();
        let pos = query
            .to_lowercase()
            .split_whitespace()
            .filter_map(|word| lower.find(word))
            .min()
            .unwrap_or(0);
        let skip = lower[..pos].chars().count().saturating_sub(22);
        let part = body.chars().skip(skip).take(160).collect::<String>();
        if skip == 0 {
            part
        } else {
            format!("… {part}")
        }
    }
}

impl Desktop {
    pub(super) fn launcher(&mut self, t: Theme) {
        let w = (self.wm.w - 24.).min(760.);
        let h = (self.wm.h - 94.).min(472.);
        let panel = r(
            (self.wm.w - w) / 2.,
            ((self.wm.h - h) / 2.).min(self.wm.h - h - 76.),
            w,
            h,
        );
        self.popup_surface(panel, t, Self::paint_launcher);
    }
    fn paint_launcher(&mut self, panel: Rect, t: Theme) {
        let (w, h) = (panel.w, panel.h);
        self.frosted(panel, WINDOW_RADIUS, t);
        self.canvas.alpha(panel, 24., t.bg, 135);
        self.add(None, panel, Op::Body, "");
        let a = panel.inset(13.);
        let bar = r(a.x, a.y, a.w, 50.);
        self.canvas.alpha(bar, CARD_RADIUS, t.bg, 198);
        self.magnifier(bar.x + 24., bar.y + 25., t.accent);
        let empty = self.search.query.is_empty();
        let input = r(bar.x + 44., bar.y, bar.w - 98., 50.);
        let limit = (input.w / 17.) as usize;
        let tail = self
            .search
            .query
            .chars()
            .skip(self.search.query.chars().count().saturating_sub(limit))
            .collect::<String>();
        self.canvas.title_line(
            input,
            if empty {
                tr!(
                    "앱, 글, 사진, 음악, 프로젝트 검색",
                    "Search apps, posts, photos, music and projects"
                )
            } else {
                &tail
            },
            16.,
            if empty { t.muted } else { t.ink },
            false,
        );
        let exit = r(bar.right() - 45., bar.y + 7., 38., 36.);
        self.canvas.alpha(exit, 10., t.ink, 14);
        self.canvas.center(exit, "Esc", 12., t.muted, true);
        self.add(None, exit, Op::Search, tr!("검색 닫기", "Close search"));
        let count = self.search.results.len();
        if count == 0 {
            self.canvas.center(
                r(a.x, a.y + h / 2. - 24., a.w, 32.),
                tr!("검색 결과가 없습니다", "No results"),
                17.,
                t.ink,
                true,
            );
            self.canvas.center(
                r(a.x, a.y + h / 2. + 11., a.w, 27.),
                tr!(
                    "다른 제목이나 키워드로 검색해 보세요",
                    "Try another title or keyword."
                ),
                13.,
                t.muted,
                false,
            );
            return;
        }
        let wide = w >= 600.;
        let y = bar.bottom() + 12.;
        let height = a.bottom() - y;
        let list = r(
            a.x,
            y,
            if wide { a.w * 0.49 } else { a.w },
            if wide { height } else { height - 94. },
        );
        let preview = if wide {
            r(
                list.right() + 12.,
                y,
                a.right() - list.right() - 12.,
                height,
            )
        } else {
            r(a.x, list.bottom() + 6., a.w, 88.)
        };
        let per = ((list.h - 40.) / 46.).floor().max(1.) as usize;
        let row_h = (list.h - 40.) / per as f32;
        let selected = self.search.selected;
        let first = self.search.first.clamp(
            (selected + 1).saturating_sub(per),
            selected.min(count.saturating_sub(per)),
        );
        self.search.first = first;
        for i in first..(first + per).min(count) {
            let item = self.search.item(i).unwrap();
            let row = r(
                list.x,
                list.y + (i - first) as f32 * row_h,
                list.w,
                row_h - 3.,
            );
            if selected == i {
                self.canvas.alpha(row, 12., t.selected, 230);
            }
            self.canvas
                .icon(item.icon, row.x + 23., row.y + row.h / 2., 31.);
            self.canvas.title_line(
                r(row.x + 46., row.y, row.w - 121., row.h),
                &item.title,
                14.,
                t.ink,
                selected == i,
            );
            self.canvas.center(
                r(row.right() - 74., row.y, 72., row.h),
                item.category,
                11.,
                if selected == i { t.accent } else { t.muted },
                false,
            );
            self.add(None, row, Op::Found(i), tr!("결과 열기", "Open result"));
        }
        let bottom = list.bottom() - 36.;
        self.canvas.text(
            r(list.x + 10., bottom, list.w - 96., 36.),
            &format!(
                "{}  /  {}    {}",
                selected + 1,
                count,
                if empty {
                    tr!("전체", "All")
                } else {
                    tr!("검색 결과", "Results")
                }
            ),
            12.,
            t.muted,
            false,
        );
        for (d, label) in [
            (-1, tr!("이전 결과", "Previous result")),
            (1, tr!("다음 결과", "Next result")),
        ] {
            let b = r(
                list.right() - if d < 0 { 80. } else { 38. },
                bottom,
                38.,
                36.,
            );
            let op = Op::SearchStep(d);
            self.canvas
                .alpha(b, 10., if self.hot(op) { t.selected } else { t.bg }, 175);
            let x = b.x + 19.;
            let y = b.y + 18.;
            let dy = d as f32 * 2.5;
            self.canvas.line(
                &[(x - 5., y - dy), (x, y + dy), (x + 5., y - dy)],
                1.7,
                t.ink,
            );
            self.add(None, b, op, label);
        }
        self.search_preview(preview, wide, t);
    }

    fn search_preview(&mut self, b: Rect, wide: bool, t: Theme) {
        let item = self.search.item(self.search.selected).unwrap();
        widgets::card(&mut self.canvas, b, t);
        let a = b.inset(if wide { 16. } else { 11. });
        let picture = match item.op {
            Op::Album(i) => self.gallery.albums[i]
                .photos
                .first()
                .and_then(|p| p.preview()),
            Op::Board(Photo(a, i)) => self.gallery.albums[a].photos[i].preview(),
            Op::Board(Project(i)) => self.profile.projects()[i].image.as_ref(),
            _ => None,
        };
        let h = if wide { (a.h * 0.42).min(145.) } else { a.h };
        let size = if picture.is_some() && wide { a.w } else { h };
        let art = r(
            if wide { a.x + (a.w - size) / 2. } else { a.x },
            a.y,
            size,
            h,
        );
        if let Some(pic) = picture {
            widgets::cover(&mut self.canvas, pic, art, 12.);
        } else if let Op::Board(Mix(i)) = item.op {
            music::sleeve(&mut self.canvas, art, i);
        } else {
            self.canvas
                .icon(item.icon, art.x + size / 2., art.y + h / 2., h * 0.78);
        }
        let x = if wide { a.x } else { art.right() + 12. };
        let y = if wide { art.bottom() + 10. } else { a.y };
        let width = a.right() - x;
        self.canvas.title_line(
            r(x, y, width, 26.),
            &item.title,
            if wide { 18. } else { 14. },
            t.ink,
            true,
        );
        let editing = match item.op {
            Op::Board(Mix(_)) => self.music.editing(),
            Op::Board(Photo(..)) | Op::Album(_) => self.gallery.draft.is_some(),
            _ => false,
        };
        let snippet = if editing {
            tr!(
                "편집 중인 내용을 먼저 저장하거나 취소하세요",
                "Save or cancel your edits first."
            )
        } else {
            self.search.snippet.as_str()
        };
        self.canvas.body(
            r(
                x,
                y + 29.,
                width,
                a.bottom() - y - if wide { 76. } else { 29. },
            ),
            snippet,
            if wide { 13. } else { 11. },
            t.muted,
            false,
            0.,
        );
        if wide {
            let button = r(a.x, a.bottom() - 37., a.w, 37.);
            self.canvas.alpha(button, 11., t.accent, 35);
            self.canvas.center(
                button,
                if editing {
                    tr!("편집으로 돌아가기", "Return to editor")
                } else if item.category == tr!("계산기", "Calculator") {
                    tr!("Enter   ·   이어서 계산", "Enter   ·   Continue")
                } else {
                    tr!("Enter   ·   열기", "Enter   ·   Open")
                },
                13.,
                t.accent,
                true,
            );
        }
        self.add(
            None,
            b,
            Op::Found(self.search.selected),
            tr!("미리보기 열기", "Open preview"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_precedence_and_invalid_input() {
        for (q, n) in [
            ("2*(31+4)", "70"),
            ("-6 / 3 + 2*4", "6"),
            ("0.1+0.2", "0.3"),
        ] {
            assert_eq!(calculate(q).as_deref(), Some(n));
        }
        for q in ["(2+", "3/0", "3+4)", "한글/글", "1 2+3"] {
            assert_eq!(calculate(q), None);
        }
    }
    #[test]
    fn rank_category_and_match_across_fields() {
        let mut s = Search::default();
        s.push(
            "사진 갤러리",
            "프로젝트",
            "Wasm",
            PROJECTS,
            Op::Board(Project(0)),
        );
        s.push(
            "첫 햇살",
            "사진",
            "바다와 저녁",
            GALLERY,
            Op::Board(Photo(0, 0)),
        );
        s.query = "사진".into();
        s.filter();
        assert_eq!(s.label(0), "사진 · 첫 햇살");
        s.query = "갤러리 WASM".into();
        s.filter();
        assert_eq!(s.results, vec![0]);
        s.query = "없는 단어".into();
        s.filter();
        assert!(s.results.is_empty() && s.snippet.is_empty());
    }

    #[test]
    fn keyboard_preview_cancel_and_open_photo() {
        let mut data = vec![];
        for s in [
            "gallery/a.txt",
            "여행\n설명\n@coast|해안|저녁\n@alpine|산|아침",
        ] {
            data.extend((s.len() as u32).to_le_bytes());
            data.extend(s.as_bytes());
        }
        let mut os = Desktop::new("/", &data, true);
        os.toggle_search();
        os.key("End", false);
        os.key("Escape", false);
        assert_eq!(os.menu, 5);
        os.key("/", false);
        for key in ["사", "진", "ArrowDown"] {
            os.key(key, false);
        }
        assert!(os.search.snippet.contains("아침"));
        os.key("Enter", false);
        assert_eq!(os.menu, 0);
        os.gallery.edit();
        os.toggle_search();
        for key in ["저", "녁", "Enter"] {
            os.key(key, false);
        }
        assert_eq!(os.gallery.draft.as_deref(), Some("아침"));
    }
}
