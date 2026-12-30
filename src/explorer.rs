//! UI state for the Files guest. Persist paths, never ephemeral volume indices.
use super::*;
use Action::*;
use dashboard::Action::Photo;
use design::*;
use serde::{Deserialize, Serialize};

pub(super) const INFO: u8 = 10;
const KEY: &str = "galpi:files:v1";
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Dir(usize),
    All,
    Stars,
    Recent,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Go(Place),
    Back,
    Forward,
    Up,
    Split,
    Search,
    Clear,
    Sort,
    View(bool),
    Page(i32),
    Open(usize),
    Info(usize),
    Star(usize),
    Link(usize),
    Wallpaper(usize),
    Close,
}
#[derive(Clone)]
struct Visit {
    place: Place,
    page: usize,
    query: String,
}
impl Visit {
    fn new(place: Place) -> Self {
        Self {
            place,
            page: 0,
            query: String::new(),
        }
    }
}
struct Pane {
    now: Visit,
    back: Vec<Visit>,
    forward: Vec<Visit>,
    sort: u8,
}
impl Pane {
    fn new(place: Place) -> Self {
        Self {
            now: Visit::new(place),
            back: vec![],
            forward: vec![],
            sort: 0,
        }
    }
    fn travel(&mut self, a: Action) {
        let (src, dst) = if a == Back {
            (&mut self.back, &mut self.forward)
        } else {
            (&mut self.forward, &mut self.back)
        };
        let next = if let Go(p) = a {
            src.clear();
            Visit::new(p)
        } else if let Some(next) = src.pop() {
            next
        } else {
            return;
        };
        if dst.len() >= 64 {
            dst.remove(0);
        }
        dst.push(std::mem::replace(&mut self.now, next));
    }
}
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    stars: Vec<String>,
    recent: Vec<String>,
    links: Vec<(String, f32, f32)>,
    wallpaper: Option<String>,
}
#[derive(Clone, Copy)]
struct Drag {
    id: usize,
    x: f32,
    y: f32,
    moving: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Destination {
    Terminal,
    Wallpaper,
    Open,
    Shortcut,
    Reject,
}
impl Destination {
    fn label(self) -> &'static str {
        match self {
            Self::Terminal => tr!("터미널에 경로 입력", "Enter path in Terminal"),
            Self::Wallpaper => tr!("배경화면으로 지정", "Set as wallpaper"),
            Self::Open => tr!("앱에서 열기", "Open in app"),
            Self::Shortcut => tr!("바탕화면 바로가기", "Desktop shortcut"),
            Self::Reject => tr!("여기에 놓을 수 없음", "Cannot drop here"),
        }
    }
}
pub(super) struct Explorer {
    panes: [Pane; 2],
    active: usize,
    split: bool,
    editing: bool,
    info: usize,
    drag: Option<Drag>,
    saved: Saved,
    failed: bool,
}
impl Explorer {
    pub fn load(v: &vfs::Volume) -> Self {
        let mut saved: Saved = serde_json::from_str(&storage::read(KEY)).unwrap_or_default();
        saved.wallpaper = saved.wallpaper.filter(|path| {
            v.find(path)
                .is_some_and(|i| matches!(v.files[i].target, Op::Board(Photo(..))))
        });
        saved
            .links
            .retain(|(path, x, y)| v.find(path).is_some() && x.is_finite() && y.is_finite());
        Self {
            panes: [Pane::new(Place::Dir(v.home())), Pane::new(Place::All)],
            active: 0,
            split: false,
            editing: false,
            info: 0,
            drag: None,
            saved,
            failed: false,
        }
    }
    fn save(&mut self) {
        self.failed = !storage::write(KEY, &serde_json::to_string(&self.saved).unwrap());
    }
    pub fn wallpaper_path(&self) -> Option<String> {
        self.saved.wallpaper.clone()
    }
    pub fn custom_wallpaper(&self) -> bool {
        self.saved.wallpaper.is_some()
    }
    pub fn reset_wallpaper(&mut self) {
        if self.saved.wallpaper.take().is_some() {
            self.save();
        }
    }
    pub fn opened(&mut self, path: &str) {
        let recent = &mut self.saved.recent;
        if recent.first().is_some_and(|s| s == path) {
            return;
        }
        recent.retain(|s| s != path);
        recent.insert(0, path.into());
        recent.truncate(32);
        self.save();
    }
    pub fn sync(&mut self, folder: Option<usize>, marked: bool, page: usize) {
        let loc = if marked {
            Place::Stars
        } else {
            folder.map_or(Place::All, Place::Dir)
        };
        self.panes[0].now = Visit::new(loc);
        self.panes[0].now.page = page;
        self.active = 0;
        self.editing = false;
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some_and(|d| d.moving)
    }
    pub fn cancel(&mut self) {
        self.drag = None;
        self.editing = false;
    }
}

impl Desktop {
    fn starred(&self, i: usize) -> bool {
        self.marks
            .get(i)
            .copied()
            .unwrap_or_else(|| self.explorer.saved.stars.contains(&self.vfs.files[i].path))
    }
    fn entries(&self, p: usize) -> Vec<Op> {
        let pane = &self.explorer.panes[p];
        let query = pane.now.query.trim().to_lowercase();
        let files = &self.vfs.files;
        let mut entries: Vec<_> = match pane.now.place {
            Place::Dir(d) if query.is_empty() => self.vfs.children(d).collect(),
            Place::Recent => self
                .explorer
                .saved
                .recent
                .iter()
                .filter_map(|s| self.vfs.find(s).map(Op::Pick))
                .collect(),
            place => files
                .iter()
                .enumerate()
                .filter(|(i, _)| match place {
                    Place::Stars => self.starred(*i),
                    Place::Dir(d) if d != 0 && d != self.vfs.home() => {
                        self.vfs.display_path(*i)[1..].starts_with(&self.vfs.folders[d])
                            || files[*i].path.starts_with(&self.vfs.folders[d])
                    }
                    _ => true,
                })
                .map(|(i, _)| Op::Pick(i))
                .collect(),
        };
        if !query.is_empty() {
            entries.retain(|&op| {
                if let Op::Pick(i) = op {
                    let f = &files[i];
                    format!("{} {} {}", f.title, f.path, self.vfs.display_path(i))
                        .to_lowercase()
                        .contains(&query)
                } else {
                    false
                }
            });
        }
        if pane.sort != 0 {
            entries.sort_by(|&a, &b| {
                let key = |op| self.vfs.name(op).to_lowercase();
                let ext = |op| self.vfs.name(op).rsplit('.').next().unwrap_or("");
                matches!(a, Op::Pick(_))
                    .cmp(&matches!(b, Op::Pick(_)))
                    .then_with(|| match pane.sort {
                        1 => key(a).cmp(&key(b)),
                        2 => key(b).cmp(&key(a)),
                        _ => ext(a).cmp(ext(b)).then_with(|| key(a).cmp(&key(b))),
                    })
            });
        }
        entries
    }
    pub(super) fn file_input(&self) -> bool {
        self.menu == 0 && self.wm.front == FILES && self.wm.visible(FILES) && self.explorer.editing
    }
    pub(super) fn file_key(&mut self, key: &str) -> bool {
        let p = self.explorer.active;
        let now = &mut self.explorer.panes[p].now;
        match key {
            "Escape" => {
                now.query.clear();
                self.explorer.editing = false;
            }
            "Backspace" => {
                now.query.pop();
            }
            "Enter" => {
                self.explorer.editing = false;
                if let Some(Op::Pick(id)) = self.entries(p).first().copied() {
                    self.file_action(p, Open(id));
                }
                self.invalidate();
                return true;
            }
            _ if key.chars().count() == 1 => {
                if now.query.len() < 180 {
                    now.query.push_str(key);
                }
            }
            _ => return false,
        }
        now.page = 0;
        self.invalidate();
        true
    }
    fn apply_pane(&mut self, p: usize) {
        let now = &self.explorer.panes[p].now;
        let (place, page) = (now.place, now.page);
        let (cmd, arg) = match place {
            Place::Dir(d) => (abi::FOLDER, d as i32),
            _ => (abi::LIST, i32::from(place == Place::Stars)),
        };
        self.send_event(FILES, cmd, arg);
        if page > 0 {
            self.send_event(FILES, abi::PAGE, page as i32);
        }
    }
    pub(super) fn file_action(&mut self, p: usize, action: Action) {
        self.invalidate();
        self.explorer.editing = action == Search;
        self.explorer.active = p;
        let pane = &mut self.explorer.panes[p];
        match action {
            Back | Forward | Go(_) => pane.travel(action),
            Up => {
                if let Place::Dir(d) = pane.now.place {
                    let path = self.vfs.folders[d].trim_end_matches('/');
                    let parent = path.rsplit_once('/').map_or("", |(s, _)| s);
                    pane.travel(Go(Place::Dir(self.vfs.folder(parent).unwrap_or(0))));
                }
            }
            View(list) => {
                self.list_view = list;
                for pane in &mut self.explorer.panes {
                    pane.now.page = 0;
                }
            }
            Page(d) => pane.now.page = pane.now.page.saturating_add_signed(d as isize),
            Split => {
                if self.explorer.split && p == 1 {
                    self.explorer.panes.swap(0, 1);
                }
                self.explorer.split = !self.explorer.split;
                self.explorer.active = 0;
            }
            Sort => {
                pane.sort = (pane.sort + 1) % 4;
                pane.now.page = 0;
            }
            Search => {}
            Clear => {
                pane.now.query.clear();
                pane.now.page = 0;
            }
            Open(i) => {
                self.menu = 0;
                if self.kernel.info(FILES).is_some() {
                    self.dispatch(FILES, abi::OPEN, i as i32);
                } else {
                    self.explorer.opened(&self.vfs.files[i].path);
                    self.open_content(self.vfs.files[i].target);
                }
                return;
            }
            Info(i) => {
                self.menu = INFO;
                self.explorer.info = i;
                return;
            }
            Close => {
                self.menu = 0;
                return;
            }
            Star(i) => {
                if let Some(mark) = self.marks.get_mut(i) {
                    *mark = !*mark;
                } else {
                    let path = &self.vfs.files[i].path;
                    let stars = &mut self.explorer.saved.stars;
                    if stars.contains(path) {
                        stars.retain(|s| s != path);
                    } else {
                        stars.push(path.clone());
                    }
                    self.explorer.save();
                }
                return;
            }
            Link(i) => {
                let path = &self.vfs.files[i].path;
                let e = &mut self.explorer;
                if e.saved.links.iter().any(|v| &v.0 == path) {
                    e.saved.links.retain(|v| &v.0 != path);
                    e.save();
                } else {
                    let n = e.saved.links.len();
                    self.link_at(i, 55. + (n % 6) as f32 * 98., self.wm.h - 126.);
                }
                self.menu = 0;
                return;
            }
            Wallpaper(i) => {
                self.photo_wallpaper(i);
                self.menu = 0;
                return;
            }
        }
        self.apply_pane(self.explorer.active);
    }
    pub(super) fn photo_wallpaper(&mut self, i: usize) {
        if let Op::Board(Photo(a, b)) = self.vfs.files[i].target
            && self.gallery.albums[a].photos[b].preview().is_some()
        {
            self.explorer.saved.wallpaper = Some(self.vfs.files[i].path.clone());
            self.explorer.save();
            self.invalidate();
        }
    }
    fn wallpaper_photo(&self) -> Option<(usize, usize)> {
        let i = self.vfs.find(self.explorer.saved.wallpaper.as_ref()?)?;
        if let Op::Board(Photo(a, b)) = self.vfs.files[i].target {
            Some((a, b))
        } else {
            None
        }
    }
    pub(super) fn widget_light(&self, area: Rect) -> f32 {
        let custom = self
            .wallpaper_photo()
            .and_then(|(a, b)| self.gallery.albums[a].photos[b].preview());
        let light = self.canvas.wallpaper_light(area, custom);
        if self.wallpaper == 0 && custom.is_none() {
            return if self.dark { 0.18 } else { 0.84 };
        }
        if self.wallpaper != 7 && custom.is_none() {
            light * if self.dark { 0.44 } else { 0.70 }
        } else {
            light
        }
    }
    pub(super) fn draw_photo_wallpaper(&mut self) {
        if let Some((a, b)) = self.wallpaper_photo()
            && let Some(pic) = self.gallery.albums[a].photos[b].preview()
        {
            widgets::cover(&mut self.canvas, pic, r(0., 0., self.wm.w, self.wm.h), 0.);
        }
    }
    fn link_at(&mut self, i: usize, x: f32, y: f32) {
        let path = &self.vfs.files[i].path;
        let e = &mut self.explorer;
        e.saved.links.retain(|v| &v.0 != path);
        e.saved
            .links
            .push((path.clone(), x / self.wm.w, y / self.wm.h));
        e.save();
    }
    pub(super) fn draw_links(&mut self) {
        let mut used: Vec<Rect> = vec![];
        for (path, x, y) in &self.explorer.saved.links {
            let Some(i) = self.vfs.find(path) else {
                continue;
            };
            let f = &self.vfs.files[i];
            let mut b = r(
                (x * self.wm.w - 48.).clamp(0., self.wm.w - 96.),
                (y * self.wm.h - 41.).clamp(0., self.wm.h - 156.),
                96.,
                82.,
            );
            for _ in 0..used.len() {
                if !used
                    .iter()
                    .any(|a| (a.x - b.x).abs() < 96. && (a.y - b.y).abs() < 82.)
                {
                    break;
                }
                b.y -= 84.;
                if b.y < 0. {
                    b.y = self.wm.h - 156.;
                    b.x = (b.x + 98.) % (self.wm.w - 96.);
                }
            }
            used.push(b);
            self.canvas.icon(f.icon, b.x + 48., b.y + 25., 44.);
            self.canvas.circle(b.x + 30., b.y + 41., 9., WHITE);
            self.canvas.line(
                &[
                    (b.x + 27., b.y + 44.),
                    (b.x + 33., b.y + 38.),
                    (b.x + 33., b.y + 43.),
                ],
                1.6,
                0x146cac,
            );
            self.canvas
                .alpha(r(b.x + 1., b.y + 53., 94., 24.), 9., 0x081933, 134);
            self.canvas.centered_title(
                r(b.x + 4., b.y + 53., 88., 24.),
                &f.title,
                12.,
                WHITE,
                true,
            );
            self.hits.push(Hit {
                area: b,
                win: None,
                op: Op::File(0, Open(i)),
                name: tr!("바로가기", "Shortcut"),
            });
        }
    }
}

impl Desktop {
    #[allow(clippy::too_many_arguments)]
    fn file_button(
        &mut self,
        p: usize,
        b: Rect,
        a: Action,
        text: &str,
        label: &'static str,
        active: bool,
        t: Theme,
    ) {
        let op = Op::File(p, a);
        if active || self.hot(op) {
            self.canvas
                .alpha(b, 10., if active { t.selected } else { t.hover }, 215);
        }
        self.canvas
            .centered_title(b, text, 13., if active { t.accent } else { t.ink }, active);
        self.add((self.menu != INFO).then_some(FILES), b, op, label);
    }
    pub(super) fn files(&mut self, a: Rect, t: Theme) {
        let split = self.explorer.split && a.w >= 610.;
        let side = if !split && a.w >= 630. {
            (a.w * 0.21).min(190.)
        } else {
            0.
        };
        if !split && self.explorer.active == 1 {
            self.explorer.panes.swap(0, 1);
            self.explorer.active = 0;
        }
        let home = self.vfs.home();
        if side > 0. {
            self.canvas
                .alpha(r(a.x + side, a.y + 54., 1., a.h - 72.), 0., t.ink, 30);
            let pos = self.explorer.panes[0].now.place;
            for (i, (place, name, icon)) in [
                (Place::Dir(home), tr!("홈 폴더", "Home folder"), FILES),
                (Place::All, tr!("모든 파일", "All files"), READER),
                (Place::Recent, tr!("최근 항목", "Recents"), 9),
                (Place::Stars, tr!("즐겨찾기", "Favorites"), 18),
            ]
            .into_iter()
            .enumerate()
            {
                let b = r(a.x + 10., a.y + 65. + i as f32 * 42., side - 20., 37.);
                let op = Op::File(0, Go(place));
                if place == pos || self.hot(op) {
                    self.canvas
                        .alpha(b, 11., if place == pos { t.selected } else { t.bg }, 210);
                }
                self.canvas.icon(icon, b.x + 20., b.y + 18., 21.);
                self.canvas.text(
                    r(b.x + 39., b.y, b.w - 40., b.h),
                    name,
                    14.,
                    t.ink,
                    place == pos,
                );
                self.add(Some(FILES), b, op, name);
            }
            for (i, sub) in ["Documents", "Pictures", "Music", "System"]
                .into_iter()
                .enumerate()
            {
                let Some(d) = self.vfs.folder(&format!("{}/{sub}", vfs::HOME)) else {
                    continue;
                };
                let b = r(a.x + 10., a.y + 253. + i as f32 * 39., side - 20., 36.);
                if b.bottom() > a.bottom() - 10. {
                    break;
                }
                let op = Op::File(0, Go(Place::Dir(d)));
                if self.hot(op) || pos == Place::Dir(d) {
                    self.canvas.alpha(b, 10., t.selected, 174);
                }
                self.canvas.icon(FILES, b.x + 20., b.y + 18., 20.);
                self.canvas
                    .text(r(b.x + 38., b.y, b.w - 40., b.h), sub, 13., t.ink, false);
                self.add(Some(FILES), b, op, tr!("폴더 바로가기", "Folder shortcut"));
            }
        }
        let width = (a.w - side) / if split { 2. } else { 1. };
        if split {
            self.canvas
                .alpha(r(a.x + width, a.y + 54., 1., a.h - 72.), 0., t.ink, 36);
        }
        for p in 0..=usize::from(split) {
            self.file_pane(
                r(a.x + side + p as f32 * width, a.y + 51., width, a.h - 51.),
                p,
                side == 0.,
                a.w >= 610.,
                t,
            );
        }
    }
    fn file_pane(&mut self, a: Rect, p: usize, compact: bool, can_split: bool, t: Theme) {
        let x = a.x + 9.;
        let y = a.y + 3.;
        let right = a.right() - 9.;
        let pane = &self.explorer.panes[p];
        let place = pane.now.place;
        let sort = pane.sort as usize;
        let page = pane.now.page;
        let query = pane.now.query.clone();
        let history = [
            !pane.back.is_empty(),
            !pane.forward.is_empty(),
            matches!(place,Place::Dir(i) if i!=0),
        ];
        let title = match place {
            Place::Dir(d) => {
                if d == self.vfs.home() {
                    tr!("홈", "Home").into()
                } else if d == 0 {
                    "/".into()
                } else {
                    self.vfs.folders[d]
                        .trim_end_matches('/')
                        .trim_start_matches("home/galpi/")
                        .replace('/', "  /  ")
                }
            }
            Place::Stars => tr!("즐겨찾기", "Favorites").into(),
            Place::Recent => tr!("최근 항목", "Recents").into(),
            Place::All => tr!("모든 파일", "All files").into(),
        };
        for (i, (action, text, label)) in [
            (Back, "‹", tr!("뒤로", "Back")),
            (Forward, "›", tr!("앞으로", "Forward")),
            (Up, "↑", tr!("상위 폴더", "Up")),
        ]
        .into_iter()
        .enumerate()
        {
            let b = r(x + 30. * i as f32, y, 30., 34.);
            self.canvas
                .center(b, text, 19., if history[i] { t.ink } else { t.line }, true);
            if history[i] {
                self.add(Some(FILES), b, Op::File(p, action), label);
            }
        }
        let editing = self.explorer.editing && self.explorer.active == p;
        let search = editing || !query.is_empty();
        let end = right - if can_split { 74. } else { 38. };
        let field = r(x + 93., y, end - x - 93., 34.);
        self.canvas
            .alpha(field, 12., if editing { t.selected } else { t.bg }, 155);
        self.canvas.title_line(
            field.inset(7.),
            if !search {
                &title
            } else if query.is_empty() {
                tr!("검색…", "Search…")
            } else {
                &query
            },
            13.,
            if search { t.accent } else { t.ink },
            true,
        );
        self.add(
            Some(FILES),
            field,
            Op::File(p, Search),
            tr!("파일 검색", "Search files"),
        );
        if search {
            self.file_button(
                p,
                r(end, y, 36., 34.),
                Clear,
                "×",
                tr!("검색 지우기", "Clear search"),
                false,
                t,
            );
        } else {
            self.magnifier(end + 18., y + 17., t.ink);
            self.add(
                Some(FILES),
                r(end, y, 36., 34.),
                Op::File(p, Search),
                tr!("검색 시작", "Start search"),
            );
        }
        if can_split {
            let b = r(right - 36., y, 36., 34.);
            if self.explorer.split {
                self.canvas.panel(b, 10., t.selected);
            }
            for dx in [9., 19.] {
                self.canvas
                    .alpha(r(b.x + dx, y + 10., 8., 14.), 2., t.ink, 190);
            }
            self.add(
                Some(FILES),
                b,
                Op::File(p, Split),
                tr!("분할 보기", "Split view"),
            );
        }
        let y = y + 40.;
        let short = a.w < 380.;
        let mut cursor = x;
        if compact {
            for (loc, name, short_name) in [
                (
                    Place::Dir(self.vfs.home()),
                    tr!("홈", "Home"),
                    tr!("홈", "Home"),
                ),
                (Place::All, tr!("전체", "All"), tr!("전체", "All")),
                (
                    Place::Recent,
                    tr!("최근 항목", "Recents"),
                    tr!("최근", "Recent"),
                ),
                (
                    Place::Stars,
                    tr!("즐겨찾기", "Favorites"),
                    tr!("별표", "Starred"),
                ),
            ] {
                let w = if short {
                    ((a.w - 126.) / 4.).min(39.)
                } else {
                    57.
                };
                self.file_button(
                    p,
                    r(cursor, y, w, 32.),
                    Go(loc),
                    if short { short_name } else { name },
                    name,
                    place == loc,
                    t,
                );
                cursor += w;
            }
        }
        let list = self.list_view;
        self.file_button(
            p,
            r(right - 54., y, 54., 32.),
            View(!list),
            if list {
                tr!("아이콘", "Icons")
            } else {
                tr!("목록", "List")
            },
            if list {
                tr!("아이콘 보기", "Icon view")
            } else {
                tr!("목록 보기", "List view")
            },
            false,
            t,
        );
        let w = (right - cursor - 55.).min(82.);
        self.file_button(
            p,
            r(right - 55. - w, y, w, 32.),
            Sort,
            [
                tr!("기본순", "Default"),
                tr!("이름 ↑", "Name ↑"),
                tr!("이름 ↓", "Name ↓"),
                tr!("종류순", "By type"),
            ][sort],
            tr!("정렬 변경", "Change sort order"),
            false,
            t,
        );
        let entries = self.entries(p);
        let grid = r(x, y + 42., a.w - 18., a.h - 121.);
        self.canvas.panel(r(x, y + 36., grid.w, 1.), 0., t.line);
        let list = list || grid.h < 108.;
        let cols = if list {
            1
        } else {
            ((grid.w / 114.) as usize).clamp(1, 8)
        };
        let rows = ((grid.h / if list { 44. } else { 110. }) as usize).max(1);
        let capacity = rows * cols;
        let pages = entries.len().div_ceil(capacity).max(1);
        let page = page.min(pages - 1);
        self.explorer.panes[p].now.page = page;
        if entries.is_empty() {
            self.canvas.center(
                grid,
                if search {
                    tr!("검색 결과 없음", "No results")
                } else {
                    tr!("항목 없음", "No items")
                },
                14.,
                t.muted,
                false,
            );
        }
        let cw = grid.w / cols as f32;
        let ch = if list {
            44.
        } else {
            (grid.h / rows as f32).min(128.)
        };
        for (slot, &op) in entries
            .iter()
            .skip(page * capacity)
            .take(capacity)
            .enumerate()
        {
            let cell = r(
                grid.x + (slot % cols) as f32 * cw + 2.,
                grid.y + (slot / cols) as f32 * ch,
                cw - 4.,
                ch - 3.,
            );
            let action = match op {
                Op::Folder(i) => Go(Place::Dir(i)),
                Op::Pick(i) => Open(i),
                _ => continue,
            };
            let target = Op::File(p, action);
            self.add(Some(FILES), cell, target, tr!("항목", "Item"));
            let hover = self.hover_strength(target, cell);
            let down = self.pressed_at(target, cell);
            let selected = matches!(op,Op::Pick(id) if self.vfs.files[id].target==Op::Result(self.selected) && self.wm.open(READER));
            let c = &mut self.canvas;
            if down || selected || hover > 0. {
                c.alpha(
                    cell,
                    9.,
                    t.accent,
                    if down {
                        74
                    } else {
                        (hover * 36.) as u8 + if selected { 30 } else { 0 }
                    },
                );
                if selected || down {
                    c.panel(r(cell.x, cell.y + 8., 3., cell.h - 16.), 1.5, t.accent);
                }
            } else if list && slot % 2 == 0 {
                c.alpha(cell, 7., t.ink, 10);
            }
            let (icon, sub) = match op {
                Op::Folder(id) => {
                    let path = &self.vfs.folders[id];
                    let label = self
                        .vfs
                        .find(&format!("{path}album.txt"))
                        .map_or(tr!("폴더", "Folder"), |idx| {
                            self.vfs.files[idx].title.as_str()
                        });
                    (FILES, label)
                }
                Op::Pick(idx) => {
                    let f = &self.vfs.files[idx];
                    (f.icon, f.title.as_str())
                }
                _ => continue,
            };
            let name = self.vfs.name(op).trim_end_matches('/');
            if list {
                c.icon(icon, cell.x + 20., cell.y + 20., 26.);
                let start = cell.x + 39.;
                c.title_line(
                    r(start, cell.y, cell.w * 0.44, 40.),
                    name,
                    13.,
                    t.ink,
                    false,
                );
                c.title_line(
                    r(start + cell.w * 0.46, cell.y, cell.w * 0.54 - 74., 40.),
                    sub,
                    13.,
                    t.muted,
                    false,
                );
            } else {
                let cx = cell.x + cell.w * 0.5;
                let target = if let Op::Pick(idx) = op {
                    Some(self.vfs.files[idx].target)
                } else {
                    None
                };
                let picture = match target {
                    Some(Op::Result(i)) => {
                        self.posts[i].blocks.iter().find_map(|b| match &b.style {
                            Style::Image(pic) => Some(pic),
                            _ => None,
                        })
                    }
                    Some(Op::Board(dashboard::Action::Photo(a, i))) => {
                        self.gallery.albums[a].photos[i].preview()
                    }
                    Some(Op::Board(dashboard::Action::Project(i))) => {
                        self.profile.projects()[i].image.as_ref()
                    }
                    Some(Op::Board(dashboard::Action::Bio)) => self.profile.summary().2,
                    _ => None,
                };
                if let Some(img) = picture {
                    let frame = r(cx - 41., cell.y + 10., 82., 53.);
                    c.alpha(frame.inset(-1.), 7., t.ink, 32);
                    let scale = (frame.w / img.width() as f32).max(frame.h / img.height() as f32);
                    let (iw, ih) = (img.width() as f32 * scale, img.height() as f32 * scale);
                    c.picture(
                        img,
                        r(cx - iw / 2., frame.y + (frame.h - ih) / 2., iw, ih),
                        frame,
                        6.,
                    );
                    c.icon(icon, cx + 31., frame.bottom() - 4., 20.);
                } else if let Some(Op::Board(dashboard::Action::Mix(i))) = target {
                    music::sleeve(c, r(cx - 27., cell.y + 9., 54., 54.), i);
                } else {
                    c.icon(icon, cx, cell.y + 36., 51.);
                }
                c.centered_title(
                    r(cell.x + 3., cell.y + 66., cell.w - 6., 21.),
                    name,
                    12.,
                    t.ink,
                    false,
                );
                c.centered_title(
                    r(cell.x + 3., cell.y + 86., cell.w - 6., 20.),
                    sub,
                    11.5,
                    t.muted,
                    false,
                );
            }
            if let Op::Pick(i) = op {
                let dot = r(cell.right() - 30., cell.y + 1., 30., 30.);
                self.canvas.alpha(dot, 12., t.bg, 215);
                for dx in [10., 15., 20.] {
                    self.canvas.circle(dot.x + dx, dot.y + 15., 1.45, t.muted);
                }
                self.add(
                    Some(FILES),
                    dot,
                    Op::File(p, Info(i)),
                    tr!("속성", "Properties"),
                );
                if self.starred(i) {
                    self.canvas.circle(cell.x + 9., cell.y + 10., 4., t.accent);
                }
            }
        }
        let y = a.bottom() - 37.;
        self.canvas.panel(r(x, y, grid.w, 1.), 0., t.line);
        self.canvas.text(
            r(x + 8., y, grid.w - 128., 34.),
            &if self.explorer.failed {
                tr!("저장 실패", "Save failed").into()
            } else {
                tr_fmt!("{}개 항목", "{} items", entries.len())
            },
            12.,
            t.muted,
            false,
        );
        if pages > 1 {
            self.canvas.center(
                r(right - 84., y, 50., 34.),
                &format!("{} / {}", page + 1, pages),
                12.,
                t.ink,
                true,
            );
            if page > 0 {
                self.file_button(
                    p,
                    r(right - 118., y, 34., 34.),
                    Page(-1),
                    "‹",
                    tr!("이전 목록", "Previous page"),
                    false,
                    t,
                );
            }
            if page + 1 < pages {
                self.file_button(
                    p,
                    r(right - 34., y, 34., 34.),
                    Page(1),
                    "›",
                    tr!("다음 목록", "Next page"),
                    false,
                    t,
                );
            }
        }
    }

    pub(super) fn file_info(&mut self, t: Theme) {
        let i = self.explorer.info;
        let f = &self.vfs.files[i];
        let photo = if let Op::Board(Photo(a, b)) = f.target {
            Some(&self.gallery.albums[a].photos[b])
        } else {
            None
        };
        let (len, details) =
            photo.map_or_else(|| (self.file_text(i).len(), &[][..]), |p| p.metadata());
        let mut lines = vec![
            self.vfs.display_path(i),
            format!(
                "{}    ·    {} bytes    ·    {}",
                self.vfs
                    .name(Op::Pick(i))
                    .rsplit('.')
                    .next()
                    .unwrap()
                    .to_uppercase(),
                len,
                app_names()[f.icon]
            ),
        ];
        if let Op::Result(index) = f.target {
            lines.push(self.posts[index].meta.clone());
        }
        lines.extend_from_slice(details);
        let title = f.title.clone();
        let icon = f.icon;
        let linked = self.explorer.saved.links.iter().any(|v| v.0 == f.path);
        let image = photo.and_then(|p| p.preview()).is_some();
        let (w, h) = (self.wm.w, self.wm.h);
        let width = (w - 22.).min(414.);
        let height = (196. + lines.len() as f32 * 23.).min(h - 18.);
        let a = r((w - width) / 2., (h - height) / 2., width, height);
        self.hits.clear();
        self.add(None, r(0., 0., w, h), Op::File(0, Close), "");
        self.add(None, a, Op::Body, "");
        self.canvas.alpha(r(0., 0., w, h), 0., 0x061831, 95);
        self.frosted(a, WINDOW_RADIUS, t);
        self.canvas.alpha(a, 24., t.bg, 155);
        self.canvas.icon(icon, a.x + 40., a.y + 39., 41.);
        self.canvas.title_line(
            r(a.x + 72., a.y + 16., width - 125., 44.),
            &title,
            17.,
            t.ink,
            true,
        );
        let p = self.explorer.active;
        self.file_button(
            p,
            r(a.right() - 53., a.y + 16., 40., 40.),
            Close,
            "×",
            tr!("속성 닫기", "Close properties"),
            false,
            t,
        );
        for (j, line) in lines.iter().enumerate() {
            self.canvas.title_line(
                r(a.x + 20., a.y + 71. + j as f32 * 23., width - 40., 23.),
                line,
                13.,
                if j == 0 { t.accent } else { t.ink },
                false,
            );
        }
        let y = a.bottom() - 106.;
        let step = (width - 30.) / 2.;
        for (j, (action, name)) in [
            (
                Star(i),
                if self.starred(i) {
                    tr!("즐겨찾기 해제", "Unstar")
                } else {
                    tr!("즐겨찾기 추가", "Star")
                },
            ),
            (
                Link(i),
                if linked {
                    tr!("바로가기 삭제", "Delete shortcut")
                } else {
                    tr!("바로가기 만들기", "Create shortcut")
                },
            ),
            (Open(i), tr!("열기", "Open")),
            (Wallpaper(i), tr!("배경화면 지정", "Set wallpaper")),
        ]
        .into_iter()
        .enumerate()
        {
            if j == 3 && !image {
                break;
            }
            let b = r(
                a.x + 15. + (j % 2) as f32 * step,
                y + (j / 2) as f32 * 48.,
                if j == 2 && !image {
                    step * 2. - 4.
                } else {
                    step - 4.
                },
                42.,
            );
            self.canvas.alpha(b, 12., t.line, 122);
            self.file_button(p, b, action, name, name, j == 2, t);
        }
    }

    pub(super) fn file_context(&mut self, x: f32, y: f32) -> bool {
        if self.menu == INFO {
            return true;
        }
        if self.menu != 0 {
            return false;
        }
        if let Some(Hit {
            op: Op::File(p, Open(i) | Info(i)),
            ..
        }) = self.at(x, y)
        {
            self.explorer.drag = None;
            self.pressed = None;
            self.file_action(p, Info(i));
            return true;
        }
        false
    }
    // Use the same rules for the drag preview, cursor and committed drop.
    fn destination(&self, id: usize, hit: Option<Hit>, y: f32) -> Destination {
        let f = &self.vfs.files[id];
        let app = hit.and_then(|h| {
            if let Op::Dock(n) = h.op {
                Some(n)
            } else {
                h.win
            }
        });
        match app {
            Some(TERM) if f.icon != TERM => Destination::Terminal,
            Some(PREFS) if matches!(f.target, Op::Board(Photo(a,b)) if self.gallery.albums[a].photos[b].preview().is_some()) => {
                Destination::Wallpaper
            }
            Some(n) if n == f.icon => Destination::Open,
            None if y < self.wm.h - 72.
                && self.menu == 0
                && hit.is_none_or(|h| matches!(h.op, Op::None | Op::Body)) =>
            {
                Destination::Shortcut
            }
            _ => Destination::Reject,
        }
    }
    pub(super) fn dock_accepts_file(&self, op: Op, area: Rect) -> bool {
        let hit = Hit {
            op,
            area,
            win: None,
            name: "",
        };
        self.explorer
            .drag
            .is_some_and(|d| self.destination(d.id, Some(hit), area.y) != Destination::Reject)
    }
    pub(super) fn accepts_drop(&self, x: f32, y: f32) -> bool {
        self.explorer
            .drag
            .is_some_and(|d| self.destination(d.id, self.at(x, y), y) != Destination::Reject)
    }
    pub(super) fn file_pointer(&mut self, phase: u8, hit: Option<Hit>, x: f32, y: f32) -> bool {
        if phase == 0 {
            self.explorer.editing = false;
            self.explorer.drag = match hit {
                Some(Hit {
                    op: Op::File(_, Open(id)),
                    ..
                }) if self.menu == 0 => Some(Drag {
                    id,
                    x,
                    y,
                    moving: false,
                }),
                _ => None,
            };
            return false;
        }
        let Some(mut drag) = self.explorer.drag else {
            return false;
        };
        if phase == 3 {
            self.explorer.drag = None;
            self.invalidate();
            return false;
        }
        drag.moving |= (drag.x - x).hypot(drag.y - y) > 9.;
        self.explorer.drag = if phase == 1 { Some(drag) } else { None };
        if !drag.moving {
            return false;
        }
        self.invalidate();
        if phase == 2 {
            self.pressed = None;
            let id = drag.id;
            match self.destination(id, hit, y) {
                Destination::Terminal => {
                    if self.terminal.line.is_empty() {
                        self.terminal.line.push_str("open ");
                    } else if !self.terminal.line.ends_with(' ') {
                        self.terminal.line.push(' ');
                    }
                    self.terminal.line.push_str(&self.vfs.display_path(id));
                    self.launch(TERM);
                }
                Destination::Wallpaper => self.photo_wallpaper(id),
                Destination::Open => self.file_action(0, Open(id)),
                Destination::Shortcut => self.link_at(id, x, y),
                Destination::Reject => {}
            }
        }
        true
    }
    pub(super) fn drag_badge(&mut self) {
        if let Some(d) = self.explorer.drag.filter(|d| d.moving)
            && let Some((x, y)) = self.motion.pointer
        {
            let dest = self.destination(d.id, self.at(x, y), y);
            let b = r(
                (x - 102.).clamp(6., (self.wm.w - 210.).max(6.)),
                if y >= 95. { y - 88. } else { y + 22. },
                204.,
                60.,
            );
            self.gpu_layer(N * 2 + 5, b);
            let f = &self.vfs.files[d.id];
            self.canvas.alpha(b, 16., 0x10233d, 239);
            self.canvas.icon(f.icon, b.x + 24., b.y + 30., 28.);
            self.canvas.title_line(
                r(b.x + 47., b.y + 7., 145., 23.),
                &f.title,
                13.,
                WHITE,
                true,
            );
            let color = if dest == Destination::Reject {
                0xffb5b9
            } else {
                0x8befe2
            };
            self.canvas.title_line(
                r(b.x + 47., b.y + 30., 145., 22.),
                dest.label(),
                12.,
                color,
                true,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Desktop {
        let mut data = vec![];
        for s in [
            "posts/dev/article.md",
            "# 글",
            "gallery/sea.txt",
            "여행\n설명\n@coast|해안|바다",
        ] {
            data.extend((s.len() as u32).to_le_bytes());
            data.extend(s.as_bytes());
        }
        let mut os = Desktop::new("/", &data, true);
        os.resize(1152., 820., 1.);
        os.launch(FILES);
        os
    }
    #[test]
    fn home_aliases_share_file_ids_and_terminal_routes() {
        let mut os = fixture();
        for i in 0..os.vfs.files.len() {
            let path = os.vfs.display_path(i);
            assert_eq!(os.vfs.find(&path), Some(i));
            let dir = path[1..].rsplit_once('/').unwrap().0;
            assert!(
                os.vfs
                    .children(os.vfs.folder(dir).unwrap())
                    .any(|op| op == Op::Pick(i))
            );
        }
        os.launch(TERM);
        os.terminal.line = "open /home/galpi/Documents/개발 노트/dev/article.md".into();
        os.type_key("Enter");
        assert_eq!(os.wm.front, READER);
        assert_eq!(os.explorer.saved.recent, ["posts/dev/article.md"]);
    }
    #[test]
    fn independent_history_and_search() {
        let mut os = fixture();
        let pictures = Place::Dir(os.vfs.folder("home/galpi/Pictures").unwrap());
        os.file_action(0, Go(pictures));
        os.file_action(0, Split);
        os.file_action(1, Search);
        os.file_key("글");
        assert_eq!(os.entries(1), [Op::Pick(0)]);
        os.file_action(0, Back);
        assert_eq!(os.explorer.panes[0].now.place, Place::Dir(os.vfs.home()));
        os.file_action(0, Forward);
        assert_eq!(os.explorer.panes[0].now.place, pictures);
        assert_eq!(os.entries(1), [Op::Pick(0)]);
        os.file_action(1, Split);
        assert_eq!(os.entries(0), [Op::Pick(0)]);
    }
    #[test]
    fn properties_links_and_favorites() {
        let mut os = fixture();
        let id = os.vfs.find("gallery/sea/해안.photo").unwrap();
        os.frame(0.);
        os.file_action(0, Info(id));
        os.frame(20.);
        assert!(
            os.controls
                .iter()
                .any(|h| h.op == Op::File(0, Wallpaper(id)))
        );
        os.file_action(0, Star(id));
        os.file_action(0, Wallpaper(id));
        assert!(os.explorer.custom_wallpaper());
        os.configure(3);
        assert!(!os.explorer.custom_wallpaper());
        os.file_action(0, Star(0));
        os.file_action(0, Go(Place::Stars));
        assert_eq!(os.entries(0), [Op::Pick(0), Op::Pick(id)]);
        os.link_at(id, 10., 40.);
        os.link_at(id, 60., 80.);
        assert_eq!(os.explorer.saved.links.len(), 1);
        os.file_action(0, Link(id));
        assert!(os.explorer.saved.links.is_empty());
    }
    #[test]
    fn file_drop_preview_and_escape() {
        let mut os = fixture();
        os.menu = 0;
        let dock = |id| {
            Some(Hit {
                win: None,
                area: Rect::default(),
                op: Op::Dock(id),
                name: "",
            })
        };
        assert_eq!(os.destination(0, dock(TERM), 790.), Destination::Terminal);
        assert_eq!(os.destination(0, dock(READER), 790.), Destination::Open);
        assert_eq!(os.destination(0, dock(PREFS), 790.), Destination::Reject);
        assert_eq!(os.destination(0, None, 100.), Destination::Shortcut);
        os.explorer.drag = Some(Drag {
            id: 0,
            x: 30.,
            y: 50.,
            moving: true,
        });
        assert!(os.key("Escape", false));
        assert!(!os.explorer.dragging());
        os.pointer(2, 12., 120.);
        assert!(os.explorer.saved.links.is_empty());
    }
    #[test]
    fn terminal_drop_does_not_execute_or_discard_input() {
        let mut os = fixture();
        os.launch(TERM);
        os.terminal.line = "cat".into();
        os.explorer.drag = Some(Drag {
            id: 0,
            x: 1.,
            y: 1.,
            moving: true,
        });
        let term = Hit {
            win: Some(TERM),
            area: Rect::default(),
            op: Op::Body,
            name: "",
        };
        os.file_pointer(2, Some(term), 500., 200.);
        assert_eq!(
            os.terminal.line,
            "cat /home/galpi/Documents/개발 노트/dev/article.md"
        );
        assert!(os.explorer.saved.recent.is_empty());
    }
}
