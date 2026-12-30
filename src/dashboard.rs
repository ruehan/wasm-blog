use super::*;
use Action::*;
use design::*;
use serde::{Deserialize, Serialize};

fn names() -> [&'static str; 6] {
    [
        tr!("갤러리", "Gallery"),
        tr!("프로필", "Profile"),
        tr!("개발 노트", "Dev Notes"),
        tr!("음악", "Music"),
        tr!("프로젝트", "Projects"),
        tr!("시스템", "System"),
    ]
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Edit,
    Reset,
    Select(usize),
    Size(usize),
    Page(usize),
    Slide(i32),
    Pause,
    Photo(usize, usize),
    Mix(usize),
    Project(usize),
    Bio,
}
#[derive(Serialize, Deserialize, Clone)]
struct Layout {
    order: [usize; 6],
    large: [bool; 6],
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            order: [0, 1, 2, 3, 4, 5],
            large: [true, false, false, false, true, false],
        }
    }
}
impl Layout {
    fn parse(raw: &str) -> Option<Self> {
        let layout: Self = serde_json::from_str(raw).ok()?;
        let mut ids = layout.order;
        ids.sort_unstable();
        (ids == [0, 1, 2, 3, 4, 5]).then_some(layout)
    }
    fn columns(w: f32) -> usize {
        if w >= 830. {
            3
        } else if w >= 510. {
            2
        } else {
            1
        }
    }
    fn cells(&self, b: Rect, page: usize, visible: [bool; 6]) -> (usize, Vec<(usize, Rect)>) {
        let cols = Self::columns(b.w);
        let gap = if cols == 1 { 9. } else { 13. };
        let ids: Vec<_> = self.order.iter().copied().filter(|&i| visible[i]).collect();
        let total_rows = ids.len().div_ceil(cols).max(1);
        let per = ((b.h + gap) / (132. + gap)) as usize;
        let rows = per.clamp(1, total_rows);
        let pages = total_rows.div_ceil(rows);
        let start = page.min(pages - 1) * rows * cols;
        let len = (rows * cols).min(ids.len() - start);
        let ids = &ids[start..start + len];
        let free = b.h - gap * (rows - 1) as f32;
        let mut cells = Vec::new();
        let mut y = b.y;
        let extra = if cols == 1 {
            (free / rows as f32 - 115.).clamp(0., 52.)
        } else {
            0.
        };
        let large = ids.iter().filter(|&&id| self.large[id]).count() as f32;
        let height = (free - large * extra) / rows as f32;
        for line in ids.chunks(cols) {
            let mut x = b.x;
            let cols = line.len();
            let space = b.w - gap * (cols - 1) as f32;
            let count = line.iter().filter(|&&id| self.large[id]).count() as f32;
            let grow = (space / cols as f32 - 182.).clamp(0., 108.);
            for &id in line {
                let w = if cols == 1 {
                    b.w
                } else {
                    (space - count * grow) / cols as f32 + if self.large[id] { grow } else { 0. }
                };
                let h = height + if self.large[id] { extra } else { 0. };
                cells.push((id, r(x, y, w, h)));
                x += w + gap;
            }
            y += cells.last().unwrap().1.h + gap;
        }
        (pages, cells)
    }
}
#[derive(Default)]
pub(super) struct Board {
    pub last: Option<usize>,
    layout: Layout,
    editing: bool,
    selected: Option<usize>,
    page: usize,
    slide: usize,
    paused: bool,
    failed: bool,
    saved: Option<(usize, f32)>,
}
const LAYOUT: &str = "galpi:dashboard:v1";
const READING: &str = "galpi:continue:v1";
impl Board {
    pub fn load(posts: &[Post]) -> (Self, Vec<f32>) {
        let mut scroll = vec![0.; posts.len()];
        let mut b = Self {
            layout: Layout::parse(&storage::read(LAYOUT)).unwrap_or_default(),
            ..Self::default()
        };
        if let Ok((url, y)) = serde_json::from_str::<(String, f32)>(&storage::read(READING))
            && let Some(i) = posts.iter().position(|p| p.dev && p.url == url)
        {
            b.last = Some(i);
            scroll[i] = y.max(0.);
            b.saved = Some((i, scroll[i]));
        }
        (b, scroll)
    }
    pub fn exit_edit(&mut self) {
        self.editing = false;
        self.selected = None;
    }
    fn persist(&mut self) {
        self.failed = !storage::write(LAYOUT, &serde_json::to_string(&self.layout).unwrap());
    }
    pub fn label(&self, a: Action, name: &str) -> String {
        match a {
            Page(i) => tr_fmt!("위젯 {}쪽으로 이동", "Go to widget page {}", i + 1),
            Select(i) => tr_fmt!("{} 위치 선택", "Choose position for {}", names()[i]),
            Size(i) => format!(
                "{} {}",
                names()[i],
                if self.layout.large[i] {
                    tr!("축소", "Zoom out")
                } else {
                    tr!("확대", "Zoom in")
                }
            ),
            _ => name.into(),
        }
    }
    fn swap(&mut self, a: usize, b: usize) {
        let ids = &mut self.layout.order;
        let from = ids.iter().position(|&v| v == a).unwrap();
        let to = ids.iter().position(|&v| v == b).unwrap();
        ids.swap(from, to);
        self.selected = None;
        self.persist();
    }
}
impl Desktop {
    pub(super) fn board_drop(&mut self, op: Option<Op>) -> bool {
        if let (Some(Op::Board(Select(a))), Some(Op::Board(Select(b) | Size(b)))) =
            (self.pressed, op)
            && a != b
            && self.board.editing
        {
            self.board.swap(a, b);
            return true;
        }
        false
    }
    fn slide_count(&self) -> usize {
        self.gallery.albums.iter().map(|a| a.photos.len()).sum()
    }
    pub(super) fn dashboard_turn(&mut self, d: i32) {
        let n = self.slide_count();
        if n > 0 {
            self.board.slide = (self.board.slide as i32 + d).rem_euclid(n as i32) as usize;
        }
    }
    pub(super) fn remember_reading(&mut self) {
        self.series.persist();
        if let Some(i) = self.board.last {
            let y = self.scroll[i];
            if self.board.saved != Some((i, y))
                && storage::write(
                    READING,
                    &serde_json::to_string(&(&self.posts[i].url, y)).unwrap(),
                )
            {
                self.board.saved = Some((i, y));
            }
        }
    }
    pub(super) fn board_tick(&mut self) -> bool {
        self.remember_reading();
        if !(self.menu == 0 && self.desk.photo || self.menu == 5 && !self.board.editing)
            || self.board.paused
            || !self.wm.motion
            || self.pressed.is_some()
            || self.slide_count() < 2
            || matches!(self.hover, Some(Op::Board(Photo(..) | Slide(_) | Pause)))
        {
            return false;
        }
        self.dashboard_turn(1);
        self.invalidate();
        true
    }
    pub(super) fn board_action(&mut self, action: Action) {
        match action {
            Edit => {
                self.board.editing = !self.board.editing;
                self.board.selected = None;
            }
            Reset => {
                self.board.layout = Layout::default();
                self.board.page = 0;
                self.board.selected = None;
                self.board.persist();
            }
            Select(i) => match self.board.selected {
                Some(a) if a != i => self.board.swap(a, i),
                Some(_) => self.board.selected = None,
                None => self.board.selected = Some(i),
            },
            Size(i) => {
                self.board.layout.large[i] = !self.board.layout.large[i];
                self.board.persist();
            }
            Page(i) => self.board.page = i,
            Slide(d) => self.dashboard_turn(d),
            Pause => self.board.paused = !self.board.paused,
            Photo(a, i) => {
                self.launch(GALLERY);
                self.menu = 0;
                if self.gallery.draft.is_none() {
                    self.dispatch(GALLERY, abi::FOLDER, a as i32);
                    self.dispatch(GALLERY, abi::OPEN, i as i32);
                }
            }
            Mix(i) => {
                self.launch(MUSIC);
                self.menu = 0;
                if !self.music.editing() {
                    self.dispatch(MUSIC, abi::OPEN, i as i32);
                }
            }
            Project(i) => {
                self.launch(PROJECTS);
                self.dispatch(PROJECTS, abi::OPEN, i as i32);
                self.menu = 0;
            }
            Bio => {
                self.launch(PROFILE);
                self.dispatch(PROFILE, abi::OPEN, 0);
                self.menu = 0;
            }
        }
    }
    fn widget_button(&mut self, b: Rect, a: Action, name: &'static str, t: Theme) {
        let op = Op::Board(a);
        self.control_face(b, op, name, Tone::Normal, t);
        self.add(None, b, op, name);
    }
    fn dashboard_shortcuts(&mut self, bar: Rect, t: Theme) {
        let items = [
            (
                Op::Search,
                tr!("검색", "Search"),
                tr!("통합 검색", "Search all"),
            ),
            (
                Op::Launch(TIMELINE),
                tr!("타임라인", "Timeline"),
                tr!("타임라인 열기", "Open timeline"),
            ),
            (
                Op::Overview(overview::Action::Toggle),
                tr!("작업 공간", "Spaces"),
                tr!("작업 공간 한눈에 보기", "Workspaces"),
            ),
            (
                Op::Inbox,
                tr!("알림", "Alerts"),
                tr!("알림 센터", "Notifications"),
            ),
        ];
        self.canvas.alpha(bar, RADIUS, t.bg, 165);
        let width = bar.w / items.len() as f32;
        for (i, (op, label, name)) in items.into_iter().enumerate() {
            let b = r(bar.x + i as f32 * width, bar.y, width, bar.h);
            if i > 0 {
                self.canvas
                    .alpha(r(b.x, b.y + 11., 1., b.h - 22.), 0., t.ink, 44);
            }
            let down = self.pressed_at(op, b);
            let strength = if down { 1. } else { self.hover_strength(op, b) };
            if strength > 0. {
                let inset = if down && self.wm.motion { 4. } else { 2. };
                self.canvas.alpha(
                    b.inset(inset),
                    RADIUS - 1.,
                    t.selected,
                    (240. * strength) as u8,
                );
            }
            let ink = crate::graphics::mix(t.ink, t.accent, strength);
            let mut text = b;
            if width >= 90. {
                let x = b.x + width / 2. - if label.chars().count() > 2 { 30. } else { 19. };
                let y = b.y + b.h / 2.;
                self.shortcut_symbol(op, x, y, ink);
                text.x += 21.;
                text.w -= 21.;
            }
            self.canvas.center(
                text,
                label,
                if width < 74. { 12. } else { SMALL },
                ink,
                true,
            );
            if op == Op::Inbox {
                self.notice_badge(r(b.right() - 42., b.y + 5., 35., 35.));
            }
            self.add(None, b, op, name);
        }
    }
    pub(super) fn dashboard_area(&self) -> Rect {
        let mut a = widgets::dashboard_bounds(self.wm.w, self.wm.h);
        let count = self.dashboard_widgets().iter().filter(|&&v| v).count();
        let width = a.w.min(match count {
            1 => 410.,
            2 => 748.,
            _ => 1300.,
        });
        let pad = if width >= 860. { 22. } else { 12. };
        let inner = width - 2. * pad;
        let cols = Layout::columns(inner);
        let top = if inner < 560. { 104. } else { 57. };
        let height =
            a.h.min(top + pad + count.div_ceil(cols) as f32 * 211. - 13.);
        a = r((self.wm.w - width) / 2., a.bottom() - height, width, height);
        // Reserve only the height of the compact banner on short screens.
        if self.welcome && a.y < 84. {
            a.h = a.bottom() - 84.;
            a.y = 84.;
        }
        a
    }

    pub(super) fn dashboard_widgets(&self) -> [bool; 6] {
        [
            self.gallery.albums.iter().any(|a| !a.photos.is_empty()),
            self.profile.populated,
            self.posts.iter().any(|p| p.dev),
            self.music.titles().next().is_some(),
            !self.profile.projects().is_empty(),
            true,
        ]
    }
    pub(super) fn widget_dashboard(&mut self, t: Theme) {
        let a = self.dashboard_area();
        self.frosted(a, WINDOW_RADIUS, t);
        self.add(None, a, Op::Body, "");
        let pad = if a.w >= 860. { 22. } else { 12. };
        let stacked = a.w - 2. * pad < 560.;
        let top = if stacked && !self.board.editing {
            104.
        } else {
            57.
        };
        let content = r(a.x + pad, a.y + top, a.w - 2. * pad, a.h - top - pad);
        let visible = self.dashboard_widgets();
        let editable = visible[..5].iter().any(|&v| v);
        let (pages, cells) = self.board.layout.cells(content, self.board.page, visible);
        self.board.page = self.board.page.min(pages - 1);
        let x = content.x;
        let y = a.y + 11.;
        let right = content.right();
        let editing = self.board.editing;
        if pages == 1 {
            icons::ribbon(&mut self.canvas, x + 9., y + 17., 19., t.accent);
            let heading = if self.board.failed {
                tr!("저장 실패", "Save failed")
            } else if editing {
                tr!("위젯 편집", "Edit widgets")
            } else {
                tr!("갈피", "Galpi")
            };
            self.canvas
                .text(r(x + 26., y, 104., 35.), heading, 17., t.ink, true);
        } else if content.w < 300. && !editing {
            self.widget_button(
                r(x, y, 27., 35.),
                Page((self.board.page + pages - 1) % pages),
                "‹",
                t,
            );
            self.widget_button(
                r(x + 31., y, 27., 35.),
                Page((self.board.page + 1) % pages),
                "›",
                t,
            );
        } else {
            self.widget_button(
                r(x, y, 32., 35.),
                Page((self.board.page + pages - 1) % pages),
                "‹",
                t,
            );
            self.canvas.center(
                r(x + 32., y, 39., 35.),
                &format!("{}/{}", self.board.page + 1, pages),
                12.,
                t.ink,
                true,
            );
            self.widget_button(
                r(x + 71., y, 32., 35.),
                Page((self.board.page + 1) % pages),
                "›",
                t,
            );
        }
        if editing {
            self.widget_button(
                r(right - 140., y, 71., 35.),
                Reset,
                tr!("초기화", "Reset"),
                t,
            );
            if a.w > 590. {
                self.canvas.center(
                    r(x + 110., y, content.w - 265., 35.),
                    if self.board.selected.is_some() {
                        tr!("맞바꿀 위젯을 선택하세요", "Select another widget")
                    } else {
                        tr!(
                            "두 위젯을 선택하거나 끌어서 위치를 바꾸세요",
                            "Select two widgets or drag to swap."
                        )
                    },
                    13.,
                    t.muted,
                    false,
                );
            }
        } else {
            let bar = if stacked {
                r(x, a.y + 52., content.w, 42.)
            } else {
                let width = (content.w - 270.).min(392.);
                r(x + (content.w - width) * 0.5 - 15., y - 2., width, 39.)
            };
            self.dashboard_shortcuts(bar, t);
            let b = r(right - if editable { 133. } else { 76. }, y, 35., 35.);
            self.control_surface(b, Op::Lock, Tone::Normal, t);
            lock::padlock(&mut self.canvas, b.x + 17.5, y + 17., t.ink);
            self.add(None, b, Op::Lock, tr!("화면 잠금", "Lock screen"));
            let close = r(right - 35., y, 35., 35.);
            self.close_button(close, Op::None, tr!("대시보드 닫기", "Close dashboard"), t);
        }
        if editable || editing {
            self.widget_button(
                r(right - if editing { 62. } else { 93. }, y, 51., 35.),
                Edit,
                if editing {
                    tr!("완료", "Done")
                } else {
                    tr!("편집", "Edit")
                },
                t,
            );
        }
        for (id, b) in cells {
            let first = self.hits.len();
            widgets::card(&mut self.canvas, b, t);
            match id {
                0 => self.gallery_tile(b, t),
                1 => self.bio_tile(b, t),
                2 => self.notes_tile(b, t),
                3 => self.music_tile(b, t),
                4 => self.project_tile(b, t),
                _ => self.system_tile(b, t),
            }
            if editing {
                self.hits.truncate(first);
                let op = Op::Board(Select(id));
                let chosen = self.board.selected == Some(id) || self.pressed == Some(op);
                let swapping = matches!(self.pressed,Some(Op::Board(Select(src))) if src!=id)
                    && self.motion.pointer.is_some_and(|(x, y)| b.has(x, y));
                if swapping {
                    self.canvas.panel(b.inset(-3.), 18., t.accent);
                }
                let hover = self.hover_strength(op, b);
                self.canvas.alpha(
                    b,
                    16.,
                    if chosen { t.accent } else { 0x102038 },
                    if chosen {
                        220
                    } else if swapping {
                        206
                    } else {
                        (178. - hover * 42.) as u8
                    },
                );
                self.canvas.center(
                    r(b.x, b.y + b.h / 2. - 31., b.w, 26.),
                    names()[id],
                    16.,
                    if chosen { t.on_accent() } else { WHITE },
                    true,
                );
                self.add(None, b, op, tr!("위치 선택", "Choose position"));
                if swapping {
                    let pill = r(b.x + b.w / 2. - 52., b.y + b.h / 2. + 4., 104., 36.);
                    self.canvas.panel(pill, 12., t.selected);
                    self.canvas
                        .center(pill, tr!("맞바꾸기", "Swap"), 13., t.ink, true);
                    continue;
                }
                self.widget_button(
                    r(b.x + b.w / 2. - 40., b.y + b.h / 2. + 4., 80., 36.),
                    Size(id),
                    if self.board.layout.large[id] {
                        tr!("축소", "Zoom out")
                    } else {
                        tr!("확대", "Zoom in")
                    },
                    t,
                );
            }
        }
    }
}
impl Desktop {
    pub(super) fn gallery_tile(&mut self, b: Rect, t: Theme) {
        let Some((a, i, p)) = self
            .gallery
            .albums
            .iter()
            .enumerate()
            .flat_map(|(a, album)| album.photos.iter().enumerate().map(move |(i, p)| (a, i, p)))
            .nth(self.board.slide)
        else {
            self.canvas
                .center(b, tr!("갤러리", "Gallery"), 16., t.ink, true);
            self.add(None, b, Op::Launch(GALLERY), tr!("갤러리", "Gallery"));
            return;
        };
        self.canvas.enamel(b, 16., 0x568ba6, 0x18435b);
        if let Some(pic) = p.preview() {
            widgets::cover(&mut self.canvas, pic, b, 16.);
        }
        if self.menu != 5 {
            let counter = r(b.x + 10., b.y + 10., 65., 29.);
            if b.w >= 300. {
                let album = r(
                    counter.right() + 6.,
                    counter.y,
                    (b.w - 140.).min(170.),
                    counter.h,
                );
                self.canvas.alpha(album, 12., 0x091629, 162);
                self.canvas.title_line(
                    r(album.x + 10., album.y, album.w - 20., album.h),
                    &self.gallery.albums[a].title,
                    12.,
                    WHITE,
                    true,
                );
            }
            self.canvas.alpha(counter, 12., 0x091629, 162);
            self.canvas.center(
                counter,
                &format!("{} / {}", self.board.slide + 1, self.slide_count()),
                12.,
                WHITE,
                true,
            );
        }
        let bar = r(b.x + 9., b.bottom() - 46., b.w - 18., 37.);
        self.canvas.alpha(bar, 12., 0x091629, 146);
        self.canvas.title_line(
            r(bar.x + 10., bar.y, bar.w - 85., 37.),
            &p.title,
            14.,
            WHITE,
            true,
        );
        self.add(
            None,
            b,
            Op::Board(Photo(a, i)),
            tr!("갤러리 사진 열기", "Open gallery photo"),
        );
        if self.slide_count() < 2 {
            return;
        }
        for (d, label) in [
            (-1, tr!("이전 사진", "Previous photo")),
            (1, tr!("다음 사진", "Next photo")),
        ] {
            let x = bar.right() - if d < 0 { 53. } else { 18. };
            let y = bar.y + 18.;
            let dx = d as f32 * 2.5;
            self.canvas.line(
                &[(x - dx, y - 5.), (x + dx, y), (x - dx, y + 5.)],
                1.8,
                WHITE,
            );
            self.add(
                None,
                r(x - 17., bar.y, 34., 37.),
                Op::Board(Slide(d)),
                label,
            );
        }
        if self.wm.motion {
            let s = r(b.right() - 43., b.y + 9., 34., 34.);
            self.canvas.alpha(s, 17., 0x091629, 132);
            let x = s.x + 17.;
            let y = s.y + 17.;
            if self.board.paused {
                self.canvas.line(
                    &[
                        (x - 3., y - 5.),
                        (x + 5., y),
                        (x - 3., y + 5.),
                        (x - 3., y - 5.),
                    ],
                    2.,
                    WHITE,
                );
            } else {
                for dx in [-3., 3.] {
                    self.canvas
                        .line(&[(x + dx, y - 5.), (x + dx, y + 5.)], 2.4, WHITE);
                }
            }
            self.add(
                None,
                s,
                Op::Board(Pause),
                if self.board.paused {
                    tr!("슬라이드 재생", "Play slideshow")
                } else {
                    tr!("슬라이드 정지", "Stop slideshow")
                },
            );
        }
    }
    fn bio_tile(&mut self, b: Rect, t: Theme) {
        let (name, tag, pic) = self.profile.summary();
        let x = b.x + 17.;
        let y = b.y + (b.h - 110.) / 2.;
        let av = r(x, y, 46., 46.);
        if let Some(pic) = pic {
            widgets::cover(&mut self.canvas, pic, av, 23.);
        } else {
            self.canvas.enamel(av, 23., 0x65cce8, 0x4854ba);
            icons::ribbon(&mut self.canvas, x + 23., y + 23., 23., WHITE);
        }
        self.canvas
            .title_line(r(x + 58., y, b.w - 90., 46.), name, 18., t.ink, true);
        self.canvas
            .title_line(r(x, y + 50., b.w - 34., 25.), tag, 13., t.muted, false);
        self.add(
            None,
            b,
            Op::Board(Bio),
            tr!("프로필 소개 보기", "View profile"),
        );
        self.canvas.text(
            r(x, y + 77., 87., 33.),
            tr!("소개 보기  >", "About  >"),
            13.,
            t.accent,
            true,
        );
        if let Some((i, label)) = self.profile.social() {
            let link = r(x + 89., y + 77., b.w - 106., 33.);
            self.canvas.title_line(link, label, 13., t.ink, true);
            self.add(
                None,
                link,
                Op::ProfileLink(false, i),
                tr!("소셜 링크", "Social links"),
            );
        }
    }
    pub(super) fn notes_tile(&mut self, b: Rect, t: Theme) {
        let a = b.inset(14.);
        let n = if b.h >= 170. {
            3
        } else if b.h >= 128. {
            2
        } else {
            1
        };
        self.canvas.text(
            r(a.x, a.y, a.w - 55., 25.),
            tr!("개발 노트  >", "Dev Notes  >"),
            15.,
            t.ink,
            true,
        );
        let saved = r(b.right() - 68., b.y + 4., 61., 35.);
        self.add(
            None,
            r(b.x, b.y, b.w - 68., 43.),
            Op::NoteSaved(false),
            tr!("개발 노트 목록 보기", "View posts"),
        );
        self.control_face(
            saved,
            Op::NoteSaved(true),
            tr!("책갈피", "Bookmarks"),
            Tone::Normal,
            t,
        );
        self.add(
            None,
            saved,
            Op::NoteSaved(true),
            tr!("책갈피 열기", "Open bookmarks"),
        );
        let last = self.board.last;
        let ids = last
            .into_iter()
            .chain(
                self.posts
                    .iter()
                    .enumerate()
                    .filter(|(i, p)| p.dev && Some(*i) != last)
                    .map(|(i, _)| i),
            )
            .take(n)
            .collect::<Vec<_>>();
        let h = (a.h - 29.) / n as f32;
        for (k, i) in ids.into_iter().enumerate() {
            let row = r(a.x - 5., a.y + 29. + k as f32 * h, a.w + 10., h);
            let resume = last == Some(i) && !self.posts[i].series.is_empty();
            let open = if resume {
                Op::ResumeSeries(i)
            } else {
                Op::Result(i)
            };
            if self.hot(open) {
                self.canvas.alpha(row, 9., t.selected, 165);
            }
            let chapter = self.series.find(i).filter(|_| last == Some(i)).map(|k| {
                let b = &self.series.books[k];
                let pos = b.ids.iter().position(|&id| id == i).unwrap() + 1;
                tr_fmt!("{} · {pos}/{}편", "{} · {pos}/{}", b.name, b.ids.len())
            });
            let label = if last == Some(i) {
                tr!("이어 읽기", "Continue")
            } else if Some(i) == self.posts.iter().position(|p| p.dev) {
                tr!("최신", "Latest")
            } else {
                " • "
            };
            let w = if last == Some(i) { 57. } else { 33. };
            self.canvas
                .text(r(a.x, row.y, w, h), label, 11., t.accent, true);
            self.canvas.title_line(
                r(a.x + w, row.y, a.w - w - 32., h),
                chapter.as_deref().unwrap_or(&self.posts[i].title),
                13.,
                t.ink,
                false,
            );
            let button = r(row.right() - 36., row.y, 36., h);
            let op = Op::Save(i);
            let cx = button.x + 18.;
            let cy = button.y + h / 2.;
            if self.hot(op) {
                self.canvas.alpha(button.inset(2.), 9., t.selected, 165);
            }
            let pulse = self
                .motion
                .bookmark
                .filter(|(idx, _)| *idx == i)
                .map_or(0., |(_, p)| (p * std::f32::consts::PI).sin());
            ui::bookmark(
                &mut self.canvas,
                cx,
                cy - 2. * pulse,
                if self.marks[i] { t.accent } else { t.muted },
                self.marks[i],
            );
            self.add(
                None,
                r(row.x, row.y, row.w - 36., h),
                open,
                if resume {
                    tr!("시리즈 이어 읽기", "Continue series")
                } else {
                    tr!("글 열기", "Open post")
                },
            );
            self.add(None, button, op, tr!("책갈피 전환", "Toggle bookmark"));
        }
    }
    pub(super) fn music_tile(&mut self, b: Rect, t: Theme) {
        let Some((i, title, count, song)) = self.music.featured() else {
            self.canvas
                .center(b, tr!("음악", "Music"), 16., t.ink, true);
            self.add(None, b, Op::Launch(MUSIC), tr!("음악", "Music"));
            return;
        };
        let d = (b.w * 0.33).min(b.h - 32.).min(136.);
        let mid = b.y + b.h / 2.;
        music::sleeve(&mut self.canvas, r(b.x + 14., mid - d / 2., d, d), i);
        let line = |dy| r(b.x + d + 27., mid + dy, b.w - d - 40., 28.);
        self.canvas.title_line(
            line(-45.),
            &tr_fmt!("추천 음악 · {count}곡", "Featured music · {count} tracks"),
            12.,
            t.accent,
            true,
        );
        self.canvas.title_line(line(-14.), title, 16., t.ink, true);
        self.canvas.title_line(line(15.), song, 12., t.muted, false);
        self.add(
            None,
            b,
            Op::Board(Mix(i)),
            tr!("추천 큐레이션 열기", "Open featured mix"),
        );
    }
    fn project_tile(&mut self, b: Rect, t: Theme) {
        let projects = self.profile.projects();
        let Some((i, p)) = projects
            .iter()
            .enumerate()
            .find(|(_, p)| p.status == "개발 중")
            .or_else(|| projects.iter().enumerate().next())
        else {
            self.canvas
                .center(b, tr!("프로젝트", "Projects"), 16., t.ink, true);
            self.add(None, b, Op::Launch(PROJECTS), tr!("프로젝트", "Projects"));
            return;
        };
        let mid = b.y + b.h / 2.;
        let line = |dy| r(b.x + 17., mid + dy, b.w - 34., 26.);
        self.canvas.title_line(
            line(-55.),
            &tr_fmt!("프로젝트   /   {}", "Projects   /   {}", p.status),
            12.,
            t.accent,
            true,
        );
        self.canvas
            .title_line(line(-26.), &p.title, 18., t.ink, true);
        self.canvas
            .title_line(line(1.), &p.detail, 13., t.muted, false);
        self.canvas
            .title_line(line(31.), &p.stack.join("   ·   "), 12., t.ink, true);
        self.add(
            None,
            b,
            Op::Board(Project(i)),
            tr!("프로젝트 열기", "Open project"),
        );
    }
    fn system_tile(&mut self, b: Rect, t: Theme) {
        let a = b.inset(14.);
        let y = b.y + b.h / 2.;
        let studio = self.studio_active && a.w >= 236.;
        let clock = r(a.x, y - 55., a.w - if studio { 132. } else { 43. }, 65.);
        if self.studio_active && !studio {
            let button = r(a.x, y - 45., clock.w - 4., 40.);
            self.control_face(
                button,
                Op::Studio,
                tr!("스튜디오", "Studio"),
                Tone::Normal,
                t,
            );
            self.add(
                None,
                button,
                Op::Studio,
                tr!("관리자 스튜디오 열기", "Open admin studio"),
            );
        } else {
            self.canvas
                .text(r(a.x, y - 55., clock.w, 34.), &self.time, 26., t.ink, true);
            self.canvas.title_line(
                r(a.x, y - 21., clock.w, 24.),
                &self.date,
                12.,
                t.muted,
                false,
            );
            self.add(None, clock, Op::Calendar, tr!("달력 보기", "View calendar"));
        }
        if studio {
            let button = r(a.right() - 129., y - 45., 82., 40.);
            self.control_face(
                button,
                Op::Studio,
                tr!("스튜디오", "Studio"),
                Tone::Normal,
                t,
            );
            self.add(
                None,
                button,
                Op::Studio,
                tr!("관리자 스튜디오 열기", "Open admin studio"),
            );
        }
        let prefs = r(a.right() - 42., y - 46., 42., 42.);
        self.canvas.icon(PREFS, prefs.x + 21., prefs.y + 21., 38.);
        self.add(None, prefs, Op::Launch(PREFS), tr!("설정", "Settings"));
        let w = (a.w - 12.) / 3.;
        for (i, name) in [
            tr!("작업 공간 1", "Space 1"),
            tr!("작업 공간 2", "Space 2"),
            tr!("작업 공간 3", "Space 3"),
        ]
        .into_iter()
        .enumerate()
        {
            let cell = r(a.x + (w + 6.) * i as f32, y + 14., w, 38.);
            let active = self.wm.space == i;
            let ink = self.control_surface(
                cell,
                Op::Space(i),
                if active { Tone::Primary } else { Tone::Normal },
                t,
            );
            let custom = &self.overview.names[i];
            let label = if custom.is_empty() {
                (i + 1).to_string()
            } else {
                custom.clone()
            };
            self.canvas.centered_title(
                cell.inset(3.),
                &label,
                if custom.is_empty() { 14. } else { 12. },
                ink,
                true,
            );
            self.add(None, cell, Op::Space(i), name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_bookmarks_use_the_reader_and_preserve_layout() {
        let mut data = vec![];
        for s in [
            "posts/a.md",
            "---\nsection: dev\n---\n# 읽기",
            "posts/b.md",
            "---\nsection: dev\n---\n# 다른 글",
        ] {
            data.extend((s.len() as u32).to_le_bytes());
            data.extend(s.as_bytes());
        }
        let mut os = Desktop::new("/", &data, true);
        os.resize(1440., 900., 1.);
        os.frame(0.);
        os.frame(20.);
        let order = os.board.layout.order;
        let click = |os: &mut Desktop, op| {
            let h = os.controls.iter().find(|h| h.op == op).copied().unwrap();
            os.run(h);
        };
        click(&mut os, Op::Save(0));
        assert_eq!(os.menu, 5);
        assert!(os.marks[0]);
        click(&mut os, Op::NoteSaved(true));
        assert!(os.notes.saved && os.notes.index);
        assert_eq!(os.dev_posts(), [0]);
        assert_eq!(os.wm.front, READER);
        assert_eq!(os.board.layout.order, order);
        assert!(os.kernel.info(FILES).is_none());
    }

    #[test]
    fn blank_dashboard_keeps_only_the_system_and_no_virtual_profile() {
        let os = Desktop::new("/", &[], true);
        assert_eq!(
            os.dashboard_widgets(),
            [false, false, false, false, false, true]
        );
        assert!(os.vfs.find("profile.json").is_none());
        assert!(os.timeline.items.is_empty());
        assert!(os.posts.is_empty());
        assert_eq!(os.inbox.unread(), 0);
    }

    #[test]
    fn hidden_widgets_leave_no_gaps_or_empty_pages() {
        let layout = Layout::default();
        for width in [300., 600., 940.] {
            let b = r(0., 0., width, 375.);
            for bits in 0..32 {
                let visible = std::array::from_fn(|i| i == 5 || bits & (1 << i) != 0);
                let mut ids = vec![];
                for p in 0..layout.cells(b, 0, visible).0 {
                    let (_, cells) = layout.cells(b, p, visible);
                    assert!(!cells.is_empty());
                    assert!((cells.last().unwrap().1.right() - width).abs() < 0.01);
                    ids.extend(cells.into_iter().map(|(id, _)| id));
                }
                assert_eq!(
                    ids,
                    layout
                        .order
                        .into_iter()
                        .filter(|&i| visible[i])
                        .collect::<Vec<_>>()
                );
            }
        }
    }

    #[test]
    fn reject_duplicate_widgets() {
        let mut layout = Layout::default();
        layout.order[0] = 1;
        assert!(Layout::parse(&serde_json::to_string(&layout).unwrap()).is_none());
    }

    #[test]
    fn widgets_fit_once_across_pages() {
        for (w, h) in [
            (252., 276.),
            (340., 496.),
            (510., 360.),
            (720., 560.),
            (830., 380.),
            (1050., 420.),
        ] {
            let b = r(12., 48., w, h);
            for mask in 0..64 {
                let layout = Layout {
                    large: std::array::from_fn(|i| mask & (1 << i) != 0),
                    ..Layout::default()
                };
                let mut ids = Vec::new();
                for page in 0..layout.cells(b, 0, [true; 6]).0 {
                    let (_, cells) = layout.cells(b, page, [true; 6]);
                    for (j, &(id, a)) in cells.iter().enumerate() {
                        assert!(a.w >= 182. && a.h >= 115.);
                        assert!(a.right() <= b.right() + 0.01 && a.bottom() <= b.bottom() + 0.01);
                        assert!(
                            cells[..j]
                                .iter()
                                .all(|(_, prev)| prev.right() <= a.x || prev.bottom() <= a.y)
                        );
                        ids.push(id);
                    }
                }
                assert_eq!(ids, layout.order);
            }
        }
    }
}
