use super::*;
use Action::*;
use dashboard::Action::{Mix, Photo, Project};
use design::*;

fn kinds() -> [&'static str; 5] {
    [
        tr!("전체", "All"),
        tr!("글", "Posts"),
        tr!("사진", "Photos"),
        tr!("음악", "Music"),
        tr!("프로젝트", "Projects"),
    ]
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Kind(usize),
    Month(i32),
    Page(usize),
    Rss,
    Open(usize),
}
pub(super) struct Entry {
    pub title: String,
    date: String,
    kind: usize,
    op: Op,
    detail: String,
}
#[derive(Default)]
pub(super) struct Timeline {
    pub items: Vec<Entry>,
    kind: usize,
    month: usize,
    months: Vec<String>,
    page: usize,
}
impl Timeline {
    pub fn filter(&mut self, k: usize) {
        self.kind = k;
        self.page = 0;
        self.month = 0;
        self.months = vec![tr!("모든 날짜", "All dates").into()];
        for e in &self.items {
            if k == 0 || e.kind == k {
                let month = e.date.get(..7).unwrap_or(tr!("날짜 미지정", "No date"));
                if self.months.last().unwrap() != month {
                    self.months.push(month.into());
                }
            }
        }
    }
    fn visible(&self) -> impl Iterator<Item = usize> + '_ {
        self.items
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                (self.kind == 0 || e.kind == self.kind)
                    && (self.month == 0
                        || self.months[self.month]
                            == e.date.get(..7).unwrap_or(tr!("날짜 미지정", "No date")))
            })
            .map(|(i, _)| i)
    }
    pub fn summary(&self) -> String {
        if self.items.is_empty() {
            return tr!("아직 활동이 없습니다", "No activity yet").into();
        }
        self.visible()
            .map(|i| {
                let e = &self.items[i];
                format!("{} {} {}", e.date, kinds()[e.kind], e.title)
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}
impl Desktop {
    pub(super) fn init_timeline(&mut self) {
        let items = &mut self.timeline.items;
        for (i, p) in self.posts.iter().enumerate() {
            items.push(Entry {
                title: p.title.clone(),
                date: routes::date(&p.date),
                kind: 1,
                op: Op::Result(i),
                detail: p.tag.clone(),
            });
        }
        for (a, album) in self.gallery.albums.iter().enumerate() {
            for (i, p) in album.photos.iter().enumerate() {
                items.push(Entry {
                    title: p.title.clone(),
                    date: album.date.clone(),
                    kind: 2,
                    op: Op::Board(Photo(a, i)),
                    detail: album.title.clone(),
                });
            }
        }
        for i in 0..self.music.sources.len() {
            let date = self.music.published_date(i);
            items.push(Entry {
                title: self.music.published_title(i).into(),
                date,
                kind: 3,
                op: Op::Board(Mix(i)),
                detail: tr!("큐레이션", "Mixes").into(),
            });
        }
        for (i, p) in self.profile.projects().iter().enumerate() {
            items.push(Entry {
                title: p.title.clone(),
                date: routes::date(&p.date),
                kind: 4,
                op: Op::Board(Project(i)),
                detail: p.status.clone(),
            });
        }
        items.sort_by(|a, b| b.date.cmp(&a.date));
        self.timeline.filter(0);
    }
    pub(super) fn timeline_action(&mut self, a: Action) {
        match a {
            Kind(k) => self.dispatch(TIMELINE, abi::FILTER, k as i32),
            Month(d) => {
                let t = &mut self.timeline;
                t.month = (t.month as i32 + d).rem_euclid(t.months.len() as i32) as usize;
                t.page = 0;
            }
            Page(i) => self.timeline.page = i,
            Rss => self.link = "/feed.xml".into(),
            Open(i) => self.open_content(self.timeline.items[i].op),
        }
        self.invalidate();
    }
    fn timeline_button(&mut self, b: Rect, a: Action, name: &'static str, on: bool, t: Theme) {
        let op = Op::Timeline(a);
        self.control_face(
            b,
            op,
            name,
            if on { Tone::Selected } else { Tone::Normal },
            t,
        );
        self.add(Some(TIMELINE), b, op, name);
    }
    pub(super) fn timeline_window(&mut self, frame: Rect, t: Theme) {
        let a = frame.inset(if frame.w > 575. { 20. } else { 10. });
        if self.timeline.items.is_empty() {
            return self.empty_view(
                a,
                TIMELINE,
                tr!("아직 활동이 없습니다", "No activity yet"),
                tr!(
                    "새 글과 사진, 음악을 시간순으로 보여줍니다",
                    "New posts, photos and music will appear here."
                ),
                t,
            );
        }
        let stacked = a.w < 620. && a.h >= 230.;
        let w = if stacked { a.w } else { (a.w - 176.).min(430.) };
        let compact = !stacked && a.w < 550.;
        let month_w = if compact { 136. } else { 166. };
        let step = if compact {
            (a.w - month_w - 6.) / 5.
        } else {
            (w + 5.) / 5.
        };
        for (i, k) in kinds().iter().enumerate() {
            let label = if i == 4 && step < 51. {
                tr!("작업", "Work")
            } else {
                k
            };
            self.timeline_button(
                r(a.x + i as f32 * step, a.y, step - 4., 35.),
                Kind(i),
                label,
                self.timeline.kind == i,
                t,
            );
        }
        let y = a.y + if stacked { 43. } else { 0. };
        let x = if stacked { a.x } else { a.right() - month_w };
        self.timeline_button(r(x, y, 34., 35.), Month(-1), "‹", false, t);
        self.canvas.center(
            r(x + 34., y, month_w - 68., 35.),
            &self.timeline.months[self.timeline.month],
            12.,
            t.ink,
            true,
        );
        self.timeline_button(r(x + month_w - 34., y, 34., 35.), Month(1), "›", false, t);
        let ids = self.timeline.visible().collect::<Vec<_>>();
        let top = y + 48.;
        let height = (a.bottom() - top - 44.).max(42.);
        let per = ((height / 68.) as usize).max(1);
        let h = (height / per as f32).min(86.);
        let pages = ids.len().div_ceil(per).max(1);
        let page = self.timeline.page.min(pages - 1);
        self.timeline.page = page;
        if ids.is_empty() {
            self.canvas.center(
                r(a.x, top, a.w, height),
                tr!("표시할 활동이 없습니다", "No matching activity"),
                14.,
                t.muted,
                false,
            );
        }
        for (n, &i) in ids.iter().skip(page * per).take(per).enumerate() {
            let y = top + n as f32 * h;
            let e = &self.timeline.items[i];
            let wide = a.w >= 490.;
            let date = if e.date.is_empty() {
                tr!("날짜 미지정", "No date")
            } else {
                &e.date
            };
            let dx = if wide { 116. } else { 0. };
            let b = r(a.x + dx, y, a.w - dx, h - 7.);
            let op = Op::Timeline(Open(i));
            let hot = self.hot(op);
            if wide {
                let x = a.x + 96.;
                self.canvas.line(&[(x, y), (x, y + h - 1.)], 1.3, t.line);
                self.canvas.circle(x, y + b.h * 0.5, 5., t.accent);
                self.canvas
                    .text(r(a.x, y, 84., b.h), date, 12., t.muted, true);
            }
            self.canvas.alpha(
                b,
                15.,
                if hot { t.selected } else { t.bg },
                if hot { 215 } else { 170 },
            );
            let s = (b.h - 12.).min(55.);
            let thumb = r(b.x + 9., y + (b.h - s) / 2., s, s);
            let img = match e.op {
                Op::Board(Photo(a, p)) => self.gallery.albums[a].photos[p].preview(),
                Op::Board(Project(j)) => self.profile.projects()[j].image.as_ref(),
                Op::Result(j) => self.posts[j].blocks.iter().find_map(|b| {
                    if let Style::Image(ref pic) = b.style {
                        Some(pic)
                    } else {
                        None
                    }
                }),
                _ => None,
            };
            if let Some(pic) = img {
                widgets::cover(&mut self.canvas, pic, thumb, 10.);
            } else if let Op::Board(Mix(j)) = e.op {
                music::sleeve(&mut self.canvas, thumb, j);
            } else {
                self.canvas.icon(
                    [0, READER, GALLERY, MUSIC, PROJECTS][e.kind],
                    thumb.x + s / 2.,
                    thumb.y + s / 2.,
                    s * 0.82,
                );
            }
            let x = thumb.right() + 14.;
            let w = b.right() - x - 30.;
            let cy = y + b.h / 2.;
            let detail = if wide { &e.detail } else { date };
            let meta = if detail.is_empty() {
                kinds()[e.kind].into()
            } else {
                format!("{}   ·   {detail}", kinds()[e.kind])
            };
            self.canvas
                .text(r(x, cy - 21., w, 19.), &meta, 11., t.accent, true);
            self.canvas.title_line(
                r(x, cy - 2., w, 23.),
                &e.title,
                if wide { 16. } else { 14. },
                t.ink,
                true,
            );
            self.canvas
                .center(r(b.right() - 32., y, 28., b.h), "›", 20., t.muted, false);
            self.add(Some(TIMELINE), b, op, tr!("활동 열기", "Open activity"));
        }
        let y = a.bottom() - 34.;
        self.canvas.text(
            r(a.x, y, a.w - 128., 34.),
            &tr_fmt!(
                "활동 {}개    ·    {} / {pages}",
                "{} items    ·    {} / {pages}",
                ids.len(),
                page + 1
            ),
            12.,
            t.muted,
            true,
        );
        if a.w >= 300. {
            self.timeline_button(r(a.x + 131., y, 48., 34.), Rss, "RSS", false, t);
        }
        if page > 0 {
            self.timeline_button(
                r(a.right() - 120., y, 56., 34.),
                Page(page - 1),
                tr!("이전", "Prev"),
                false,
                t,
            );
        }
        if page + 1 < pages {
            self.timeline_button(
                r(a.right() - 56., y, 56., 34.),
                Page(page + 1),
                tr!("다음", "Next"),
                false,
                t,
            );
        }
    }
    pub(super) fn latest_widget(&mut self, b: Rect, t: Theme) {
        self.canvas.icon(TIMELINE, b.x + 26., b.y + 26., 25.);
        self.canvas.text(
            r(b.x + 46., b.y + 10., b.w - 60., 32.),
            tr!("최신 활동", "Latest activity"),
            15.,
            t.ink,
            true,
        );
        self.add(
            None,
            r(b.x, b.y, b.w, 44.),
            Op::Launch(TIMELINE),
            tr!("타임라인 보기", "View timeline"),
        );
        for i in 0..self.timeline.items.len().min(((b.h - 54.) / 36.) as usize) {
            let e = &self.timeline.items[i];
            let row = r(b.x + 12., b.y + 44. + 36. * i as f32, b.w - 24., 35.);
            let op = Op::Timeline(Open(i));
            if self.hot(op) {
                self.canvas.alpha(row, 8., t.selected, 185);
            }
            self.canvas.text(
                r(row.x + 4., row.y, 48., 35.),
                kinds()[e.kind],
                11.,
                t.accent,
                true,
            );
            self.canvas.text(
                r(row.x + 56., row.y, row.w - 60., 35.),
                &e.title,
                13.,
                t.ink,
                true,
            );
            self.add(None, row, op, tr!("활동 열기", "Open activity"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Vec<u8> {
        let mut data = vec![];
        for s in [
            "posts/a.md",
            "---\ndate: 2026-01-05\n---\n# 글",
            "gallery/sky.txt",
            "하늘\n맑음\ndate: 2026-03-04\n@alpine | 산",
            "music/test.json",
            r#"{"title":"선곡","date":"2026-02-03","blocks":[{"text":"track","youtube":"https://youtu.be/12345678901"}]}"#,
            "profile.json",
            r#"{"projects":[{"title":"작업"}]}"#,
        ] {
            data.extend((s.len() as u32).to_le_bytes());
            data.extend(s.as_bytes());
        }
        data
    }
    #[test]
    fn chronological_filters_and_public_routes() {
        let data = sample();
        let mut os = Desktop::new("/timeline/", &data, true);
        assert_eq!(os.wm.front, TIMELINE);
        assert_eq!(
            os.timeline
                .items
                .iter()
                .map(|e| e.title.as_str())
                .collect::<Vec<_>>(),
            ["산", "선곡", "글", "작업"]
        );
        os.timeline_action(Month(1));
        assert_eq!(os.timeline.visible().collect::<Vec<_>>(), [0]);
        os.timeline_action(Kind(3));
        assert_eq!(os.timeline.visible().collect::<Vec<_>>(), [1]);
        os.timeline_action(Open(1));
        assert_eq!(os.address(), "/music/test/");
        os.navigate("/gallery/sky/alpine/");
        assert_eq!(os.gallery.photo, Some(0));
        os.navigate("/gallery/");
        assert_eq!(os.gallery.album, None);
        for url in [
            "/gallery/sky/",
            "/gallery/sky/alpine/",
            "/music/test/",
            "/posts/a/",
            &routes::project("작업", 0),
        ] {
            let next = Desktop::new(url, &data, true);
            assert_eq!(next.address(), url);
        }
    }
    #[test]
    fn date_precision_and_missing_dates() {
        assert_eq!(routes::date("2026.12"), "2026-12");
        assert_eq!(routes::date("2025-02-29"), "");
        assert_eq!(routes::date("2024-02-29"), "2024-02-29");
        assert_eq!(routes::date(""), "");
    }
}
