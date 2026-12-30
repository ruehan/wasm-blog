use super::*;
use design::*;
use std::collections::BTreeMap;

#[derive(Default, PartialEq, Copy, Clone)]
pub(super) enum View {
    #[default]
    Off,
    List,
    Detail(usize),
}
pub(super) struct Book {
    pub name: String,
    pub ids: Vec<usize>,
    last: Option<usize>,
}
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Record {
    y: f32,
    done: bool,
    last: bool,
}
pub(super) struct Library {
    pub books: Vec<Book>,
    records: BTreeMap<String, Record>,
    dirty: bool,
}
const KEY: &str = "galpi:series:v1";
impl Library {
    pub fn load(posts: &[Post], scroll: &mut [f32]) -> Self {
        Self::restore(posts, scroll, &storage::read(KEY))
    }
    fn restore(posts: &[Post], scroll: &mut [f32], raw: &str) -> Self {
        let mut records: BTreeMap<String, Record> = serde_json::from_str(raw).unwrap_or_default();
        let mut groups = BTreeMap::<String, Vec<usize>>::new();
        for (i, p) in posts.iter().enumerate() {
            if p.dev && !p.series.is_empty() {
                groups.entry(p.series.clone()).or_default().push(i);
                let entry = records.entry(p.url.clone()).or_insert_with(|| Record {
                    y: scroll[i],
                    ..Default::default()
                });
                scroll[i] = entry.y.max(0.);
            }
        }
        let books = groups
            .into_iter()
            .map(|(name, mut ids)| {
                ids.sort_by_key(|&i| posts[i].part);
                let last = ids.iter().copied().find(|&i| records[&posts[i].url].last);
                Book { name, ids, last }
            })
            .collect();
        Self {
            books,
            records,
            dirty: false,
        }
    }
    pub fn find(&self, i: usize) -> Option<usize> {
        self.books.iter().position(|b| b.ids.contains(&i))
    }
    pub fn visit(&mut self, i: usize, posts: &[Post]) {
        if let Some(k) = self.find(i) {
            let book = &mut self.books[k];
            book.last = Some(i);
            for &id in &book.ids {
                self.records.get_mut(&posts[id].url).unwrap().last = id == i;
            }
            self.dirty = true;
        }
    }
    pub fn track(&mut self, p: &Post, y: f32, limit: f32) {
        if let Some(record) = self.records.get_mut(&p.url) {
            let done = record.done || y >= limit;
            self.dirty |= record.y != y || record.done != done;
            record.y = y;
            record.done = done;
        }
    }
    pub fn persist(&mut self) {
        if self.dirty && storage::write(KEY, &serde_json::to_string(&self.records).unwrap()) {
            self.dirty = false;
        }
    }
    pub fn description(&self, view: View, posts: &[Post]) -> String {
        if self.books.is_empty() {
            return tr!("아직 시리즈가 없습니다", "No series yet").into();
        }
        match view {
            View::Detail(k) => self.books[k]
                .ids
                .iter()
                .map(|&i| posts[i].title.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            _ => self
                .books
                .iter()
                .map(|b| b.name.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }
}
impl Desktop {
    pub(super) fn series_page(&mut self, a: Rect, t: Theme) {
        let detail = if let View::Detail(k) = self.notes.series {
            Some(k)
        } else {
            None
        };
        let total = detail.map_or(self.series.books.len(), |k| self.series.books[k].ids.len());
        if total == 0 {
            self.empty_view(
                a,
                READER,
                tr!("아직 시리즈가 없습니다", "No series yet"),
                tr!(
                    "연재 글을 순서대로 읽을 수 있는 곳입니다",
                    "Read related posts in order here."
                ),
                t,
            );
            return;
        }
        let small = a.w < 440.;
        let compact = a.h < 300.;
        let mut top = a.y;
        if let Some(k) = detail {
            let book = &self.series.books[k];
            let resume = book.last.unwrap_or(book.ids[0]);
            let label = if book.last.is_some() {
                tr!("이어 읽기", "Continue")
            } else {
                tr!("첫 편 읽기", "Start reading")
            };
            let back = r(a.x, top, 84., 38.);
            let next = r(a.right() - 92., top, 92., 38.);
            self.control_face(
                back,
                Op::SeriesBack,
                tr!("‹  시리즈", "‹  Series"),
                Tone::Normal,
                t,
            );
            self.control_face(next, Op::ResumeSeries(resume), label, Tone::Normal, t);
            self.add(
                Some(READER),
                back,
                Op::SeriesBack,
                tr!("시리즈 목록", "All series"),
            );
            self.add(Some(READER), next, Op::ResumeSeries(resume), label);
            top += 46.;
            if !compact {
                self.book_card(k, r(a.x, top, a.w, 112.), false, t);
                top += 122.;
            }
        }
        let unit = if detail.is_some() { 58. } else { 128. };
        let room = a.bottom() - top;
        let paged = room < total as f32 * unit;
        let space = room - if paged { 44. } else { 0. };
        let count = ((space / unit) as usize).max(1);
        let pages = total.div_ceil(count);
        let page = self.notes.page.min(pages - 1);
        self.notes.page = page;
        let row = space.min(unit);
        for n in page * count..total.min((page + 1) * count) {
            let b = r(a.x, top + (n % count) as f32 * row, a.w, row);
            if let Some(k) = detail {
                let book = &self.series.books[k];
                let i = book.ids[n];
                let op = Op::Chapter(i);
                let done = self.series.records[&self.posts[i].url].done;
                let last = book.last == Some(i);
                if last || self.hot(op) {
                    self.canvas
                        .panel(b.inset(1.), 12., if last { t.selected } else { t.hover });
                } else if n % count != 0 {
                    self.canvas
                        .panel(r(b.x + 10., b.y, b.w - 20., 1.), 0., t.line);
                }
                self.canvas.center(
                    r(b.x, b.y, 44., b.h),
                    &self.posts[i]
                        .part_label()
                        .unwrap_or_else(|| format!("{:02}", n + 1)),
                    13.,
                    t.accent,
                    true,
                );
                self.canvas.title_line(
                    r(b.x + 46., b.y, b.w - 112., b.h),
                    &self.posts[i].title,
                    if small { 14. } else { 16. },
                    t.ink,
                    last,
                );
                self.canvas.center(
                    r(b.right() - 64., b.y, 60., b.h),
                    if done {
                        tr!("읽음", "Read")
                    } else if last {
                        tr!("읽는 중", "Reading")
                    } else {
                        "›"
                    },
                    13.,
                    t.muted,
                    false,
                );
                self.add(Some(READER), b, op, tr!("시리즈", "Series"));
            } else {
                self.book_card(n, r(b.x, b.y, b.w, b.h - 8.), true, t);
            }
        }
        self.note_pager(r(a.x, a.bottom() - 40., a.w, 40.), page, pages, t);
    }
    fn book_card(&mut self, k: usize, b: Rect, link: bool, t: Theme) {
        let book = &self.series.books[k];
        let first = &self.posts[book.ids[0]];
        let n = book.ids.len();
        let done = book
            .ids
            .iter()
            .filter(|&&i| self.series.records[&self.posts[i].url].done)
            .count();
        let status = if first.series_complete {
            tr!("완결", "Complete")
        } else {
            tr!("연재 중", "Ongoing")
        };
        let op = Op::Series(Some(k));
        let hot = link && self.hot(op);
        let c = &mut self.canvas;
        c.alpha(b, 16., if hot { t.hover } else { t.bg }, 190);
        let side = (b.h - 24.).min(b.w * 0.26).max(0.);
        let cover = r(b.x + 12., b.y + (b.h - side) / 2., side, side);
        if let Some(image) = first.thumbnail() {
            widgets::cover(c, image, cover, 11.);
        } else {
            c.enamel(cover, 11., 0x708cf8, 0x4232a3);
            c.center(cover, "</>", side * 0.3, WHITE, true);
        }
        let x = cover.right() + 14.;
        let w = b.right() - x - 12.;
        c.title_line(
            r(x, b.y + 7., w, 22.),
            &tr_fmt!(
                "{status}  ·  {done}/{n}편 읽음",
                "{status}  ·  {done}/{n} read"
            ),
            12.,
            t.accent,
            true,
        );
        c.title_line(
            r(x, b.y + 29., w, 27.),
            &book.name,
            if b.w < 400. { 16. } else { 19. },
            t.ink,
            true,
        );
        if b.h >= 96. {
            c.title_line(
                r(x, b.y + 57., w, 23.),
                &first.series_intro,
                13.,
                t.muted,
                false,
            );
        }
        if b.h >= 76. {
            let bar = r(x, b.bottom() - 17., w, 4.);
            c.panel(bar, 2., t.line);
            if done > 0 {
                c.panel(r(x, bar.y, w * done as f32 / n as f32, 4.), 2., t.accent);
            }
        }
        if link {
            self.add(Some(READER), b, op, tr!("시리즈 열기", "Open series"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn desktop() -> Desktop {
        let mut data = vec![];
        for entry in [
            "posts/a.md",
            "---\nsection: dev\nseries: OS\npart: 2\n---\n# Second",
            "posts/b.md",
            "---\nsection: dev\nseries: OS\npart: 1\nseries_complete: true\n---\n# First",
            "posts/c.md",
            "---\nseries: OS\n---\n# Journal",
            "posts/d.md",
            "---\nsection: dev\nseries: Wasm\n---\n# Other",
        ] {
            data.extend((entry.len() as u32).to_le_bytes());
            data.extend(entry.as_bytes());
        }
        Desktop::new("/dev/", &data, true)
    }

    #[test]
    fn order_and_navigation_stay_in_series() {
        let mut os = desktop();
        assert_eq!(os.series.books[0].ids, [1, 0]);
        assert!(os.posts[1].series_complete);
        assert_eq!(os.posts[0].part_label().as_deref(), Some("02"));
        assert_eq!(os.posts[3].part_label(), None);
        os.resize(1280., 800., 1.);
        os.frame(0.);
        os.open_content(Op::Series(None));
        os.frame(16.);
        assert!(os.controls.iter().any(|hit| hit.op == Op::Series(Some(0))));
        os.open_content(Op::Series(Some(0)));
        os.frame(32.);
        assert!(os.controls.iter().any(|hit| hit.op == Op::ResumeSeries(1)));
        os.open_content(Op::Chapter(1));
        os.cycle(1);
        assert_eq!(os.selected, 0);
        os.cycle(1);
        assert_eq!(os.selected, 1);
        os.open_content(Op::Notes);
        assert!(matches!(os.notes.series, View::Detail(0)));
        os.open_content(Op::NoteSaved(false));
        os.pick(1);
        os.cycle(1);
        assert_eq!(os.selected, 3);
    }

    #[test]
    fn progress_survives_reordering_and_switching_series() {
        let mut os = desktop();
        os.series.visit(1, &os.posts);
        os.series.track(&os.posts[1], 200., 200.);
        os.series.track(&os.posts[1], 50., 200.);
        os.series.visit(0, &os.posts);
        os.series.track(&os.posts[0], 60., 180.);
        os.series.visit(3, &os.posts);
        let raw = serde_json::to_string(&os.series.records).unwrap();
        os.posts.swap(0, 1);
        let mut scroll = vec![0.; 4];
        let library = Library::restore(&os.posts, &mut scroll, &raw);
        assert_eq!(scroll, [50., 60., 0., 0.]);
        assert_eq!(library.books[0].last, Some(1));
        assert_eq!(library.books[1].last, Some(3));
        assert!(library.records[&os.posts[0].url].done);
        assert!(!library.records[&os.posts[1].url].done);
    }
}
