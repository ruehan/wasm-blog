//! Window policy lives here. Coordinates are in logical pixels.
use crate::tiling::{self, Divider, Layout};
pub const FILES: usize = 0;
pub const READER: usize = 1;
pub const TERM: usize = 2;
pub const MONITOR: usize = 3;
pub const PREFS: usize = 4;
pub const GALLERY: usize = 5;
pub const MUSIC: usize = 6;
pub const PROFILE: usize = 7;
pub const PROJECTS: usize = 8;
pub const TIMELINE: usize = 9;
pub const STUDIO: usize = 10;
pub const GARAGE: usize = 11;
pub const N: usize = GARAGE + 1;
pub fn app_names() -> [&'static str; N] {
    [
        tr!("파일", "Files"),
        tr!("개발 노트", "Dev Notes"),
        tr!("터미널", "Terminal"),
        tr!("작업 관리자", "Task Manager"),
        tr!("시스템 설정", "Settings"),
        tr!("갤러리", "Gallery"),
        tr!("음악 큐레이션", "Music"),
        tr!("프로필", "Profile"),
        tr!("포트폴리오", "Portfolio"),
        tr!("타임라인", "Timeline"),
        tr!("스튜디오", "Studio"),
        tr!("개러지", "Garage"),
    ]
}
pub const GAP: f32 = 14.;
#[derive(Copy, Clone, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn has(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn inset(self, d: f32) -> Rect {
        r(self.x + d, self.y + d, self.w - 2. * d, self.h - 2. * d)
    }
    fn fit(self, desk: Rect, id: usize) -> Rect {
        let w = self.w.max(min_width(id)).min(desk.w);
        let h = self.h.max(min_height(id)).min(desk.h);
        r(
            self.x.clamp(desk.x, (desk.right() - w).max(desk.x)),
            self.y.clamp(desk.y, (desk.bottom() - h).max(desk.y)),
            w,
            h,
        )
    }
    fn slide(&mut self, to: Rect, f: f32) -> bool {
        let mut more = false;
        let mut mix = |a: f32, b: f32| {
            if f == 1. || (b - a).abs() < 0.6 {
                b
            } else {
                more = true;
                a + (b - a) * f
            }
        };
        *self = r(
            mix(self.x, to.x),
            mix(self.y, to.y),
            mix(self.w, to.w),
            mix(self.h, to.h),
        );
        more
    }
}
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum State {
    Open,
    Hidden,
    Closed,
}
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Window {
    #[serde(skip)]
    pub pos: Rect,
    pub free: Rect,
    pub state: State,
    pub max: bool,
    pub space: usize,
}
impl Window {
    fn new() -> Self {
        Self {
            pos: Rect::default(),
            free: Rect::default(),
            state: State::Closed,
            max: false,
            space: 0,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op {
    Welcome(Option<usize>),
    File(usize, crate::explorer::Action),
    Widget(crate::desk::Action),
    Brightness,
    Studio,
    StudioView(i32, i32),
    Lock,
    Unlock,
    Language,
    Body,
    Move,
    Size(u8),
    Split(usize, bool),
    Min,
    Max,
    Monocle,
    CycleWindow(bool),
    Close,
    Pick(usize),
    Folder(usize),
    Overview(crate::overview::Action),
    Inbox,
    Notice(crate::notifications::Action),
    Search,
    Found(usize),
    SearchStep(i32),
    Result(usize),
    Link(usize),
    Pin(usize),
    Cycle(i32),
    Notes,
    Note(usize),
    NotePage(usize),
    NoteSaved(bool),
    Series(Option<usize>),
    Chapter(usize),
    ResumeSeries(usize),
    SeriesBack,
    Album(usize),
    Photo(usize),
    Player(crate::player::Action),
    Reading(crate::reading::Action),
    Viewer(crate::viewer::Action),
    GalleryBack,
    GalleryMap,
    GalleryPage(usize),
    Slide(i32),
    Info,
    Caption,
    CaptionSave,
    CaptionCancel,
    Mix(crate::music::Action),
    ProfileTab(usize),
    Career(usize),
    ProfileLink(bool, usize),
    Project(usize),
    ProjectBack,
    ProjectPage(usize),
    ProjectLaunch(usize),
    ProjectRepo(usize),
    Board(crate::dashboard::Action),
    NoteSearch,
    ClearSearch,
    Topics,
    Topic(Option<usize>),
    Outline,
    Jump(Option<usize>),
    Section(usize),
    PlainArticle,
    Choices(usize),
    Launch(usize),
    Tile,
    Desktop,
    Menu(u8),
    Dark,
    Wallpaper,
    DeskIcon(usize),
    Resume,
    Save(usize),
    Calendar,
    Focus,
    Space(usize),
    Dock(usize),
    Align,
    Shortcuts,
    Palette(usize),
    Accent(usize),
    Documents,
    Personal(crate::personal::Action),
    Share(usize),
    Timeline(crate::timeline::Action),
    Diagnostic(crate::diagnostics::Action),
    Monitor(crate::monitor::Action),

    Motion,
    Reset,
    Reboot,
    None,
}
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const TOP: u8 = 4;
pub const BOTTOM: u8 = 8;
#[derive(Clone, Copy)]
pub struct Hit {
    pub area: Rect,
    pub win: Option<usize>,
    pub op: Op,
    pub name: &'static str,
}
#[derive(Clone, Copy)]
struct Drag {
    op: Op,
    id: usize,
    x: f32,
    y: f32,
    before: [Window; N],
    swap: Option<usize>,
    ratios: [f32; N - 1],
    count: usize,
    divider: Option<Divider>,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Manager {
    pub w: f32,
    pub h: f32,
    #[serde(skip)]
    pub screen: Rect,
    pub windows: [Window; N],
    pub front: usize,
    pub space: usize,
    pub order: [usize; N],
    pub tiled: bool,
    #[serde(default)]
    monocle: [bool; 3],
    #[serde(skip)]
    layout: Layout,
    #[serde(skip)]
    motion_targets: [(Rect, f32); N],
    slots: [usize; N],
    // Each app points to its preferred slot in the original split tree.
    places: [[usize; N]; 3],
    ratios: [[[f32; N - 1]; N + 1]; 3],
    #[serde(skip)]
    pub mobile: bool,
    pub motion: bool,
    #[serde(skip)]
    drag: Option<Drag>,
    parked: [bool; N],
}
impl Manager {
    pub fn new() -> Self {
        Self {
            w: 0.,
            h: 0.,
            screen: Rect::default(),
            windows: [Window::new(); N],
            front: READER,
            space: 1,
            order: std::array::from_fn(|i| i),
            tiled: true,
            monocle: [false; 3],
            layout: Layout::default(),
            motion_targets: Default::default(),
            slots: std::array::from_fn(|i| i),
            places: [std::array::from_fn(|i| i); 3],
            ratios: Default::default(),
            mobile: false,
            motion: true,
            drag: None,
            parked: [false; N],
        }
    }
    // Reflow follows permutation cycles. Check all indices before using stored data.
    pub(super) fn valid_session(&self) -> bool {
        let permutation = |mut ids: [usize; N]| {
            ids.sort_unstable();
            ids == std::array::from_fn(|i| i)
        };
        (299.0..=65536.).contains(&self.w)
            && (439.0..=65536.).contains(&self.h)
            && self.front < N
            && self.space < 3
            && self.windows.iter().all(|w| {
                w.space < 3
                    && [w.free.x, w.free.y, w.free.w, w.free.h]
                        .iter()
                        .all(|v| v.abs() <= 65536.)
            })
            && permutation(self.order)
            && permutation(self.slots)
            && self.places.iter().copied().all(permutation)
            && self
                .ratios
                .iter()
                .flatten()
                .flatten()
                .all(|r| (0.0..=1.0).contains(r))
    }
    pub fn size(&mut self, w: f32, h: f32) {
        self.drag = None;
        let changed = self.w != w || self.h != h;
        self.w = w;
        self.h = h;
        self.mobile = w < 672.;
        let m = if self.mobile { 5. } else { 16. };
        self.screen = if self.mobile {
            r(m, 4., w - 2. * m, h - 88.)
        } else {
            r(m, 8., w - 2. * m, h - 98.)
        };
        for i in 0..N {
            let desk = self.screen;
            let a = &mut self.windows[i];
            a.free = if a.free.w == 0. || (changed && (a.state == State::Closed || i >= MONITOR)) {
                let width = [
                    865_f32,
                    920.,
                    1000.,
                    890.,
                    (w * 0.82).max(660.),
                    (w * 0.76).max(660.),
                    960.,
                    900.,
                    800.,
                    1000.,
                    1100.,
                    1160.,
                ][i]
                    .min(desk.w);
                let height = [
                    560_f32,
                    700.,
                    410.,
                    (desk.h * 0.98).min(740.),
                    desk.h * 0.98,
                    690.,
                    680.,
                    664.,
                    720.,
                    702.,
                    740.,
                    760.,
                ][i]
                    .min(desk.h);

                r(
                    (w - width) * 0.5,
                    desk.y + (desk.h - height) * 0.5,
                    width,
                    height,
                )
            } else {
                a.free
            }
            .fit(desk, i);
            if !self.open(i) {
                self.windows[i].pos = Rect::default();
            }
        }
        self.reflow();
        self.tick(1.);
    }
    pub fn reset(&mut self) {
        self.tiled = true;
        self.monocle = [false; 3];
        self.ratios = Default::default();
        self.places = [std::array::from_fn(|i| i); 3];
        for window in &mut self.windows {
            window.max = false;
            window.free = Rect::default();
        }
        self.size(self.w, self.h);
    }
    pub fn open(&self, i: usize) -> bool {
        self.windows[i].state == State::Open && self.windows[i].space == self.space
    }
    pub fn overlaps_window(&self, b: Rect) -> bool {
        self.layout
            .tiles
            .iter()
            .flatten()
            .any(|a| a.x < b.right() && a.right() > b.x && a.y < b.bottom() && a.bottom() > b.y)
    }
    pub fn visible(&self, i: usize) -> bool {
        self.layout.tiles[i].is_some()
    }
    fn focus_last(&mut self) {
        if let Some(i) = self.order.into_iter().rev().find(|&i| self.open(i)) {
            self.front = i
        }
    }
    pub fn switch(&mut self, n: usize) {
        self.drag = None;
        self.space = n;
        self.focus_last();
        self.reflow();
    }
    // Moving a window changes its workspace without restarting its guest.
    pub fn transfer(&mut self, id: usize, to: usize) {
        if to >= 3
            || id >= N
            || self.windows[id].state == State::Closed
            || self.windows[id].space == to
        {
            return;
        }
        self.end(true);
        if self.windows[id].state == State::Hidden {
            self.windows[id].space = to;
            self.parked[id] = false;
            return;
        }
        let current = self.space;
        self.switch(to);
        self.windows[id].max = false;
        self.show(id);
        self.switch(current);
    }
    pub fn split(&self) -> bool {
        self.layout.dividers[0].is_some()
    }
    pub fn dividers(&self) -> [Option<Divider>; N - 1] {
        self.layout.dividers
    }
    fn reflow(&mut self) {
        let mut layout = Layout::default();
        let desk = self.screen;
        if self.mobile || self.solo() || (self.tiled && self.windows[self.front].max) {
            if self.open(self.front) {
                layout.tiles[self.front] = Some(desk);
            }
        } else if self.tiled {
            let mut ids: Vec<_> = self.slots.into_iter().filter(|&i| self.open(i)).collect();
            while ids.len() > 1 {
                // Preserve the reading column when adding tools to a document.
                if ids.contains(&FILES) && ids.contains(&READER) {
                    ids.retain(|&id| id != FILES && id != READER);
                    ids.insert(0, FILES);
                    ids.insert(2.min(ids.len()), READER);
                }
                if let Some(tiles) =
                    tiling::arrange(&ids, desk, &self.ratios[self.space][ids.len()])
                {
                    // Assign occupants after geometry so swapping cannot change
                    // divider orientation, ratios or the position of a third app.
                    let places = self.places[self.space];
                    let mut tiles = tiles;
                    let original = tiles.tiles;
                    for &id in &ids {
                        let mut slot = places[id];
                        // Skip absent slots in the permutation cycle. Restoring
                        // a minimized app brings its preferred slot back.
                        while original[slot].is_none() {
                            slot = places[slot];
                        }
                        tiles.tiles[id] = original[slot];
                    }
                    self.layout = tiles;
                    return;
                }
                // Keep overflow apps running. Selecting one from the dock
                // promotes it into the visible set without closing another.
                let oldest = self.order.into_iter().find(|i| ids.contains(i)).unwrap();
                ids.retain(|&i| i != oldest);
            }
            if let Some(&i) = ids.first() {
                layout.tiles[i] = Some(if desk.h > desk.w && matches!(i, READER | GALLERY) {
                    desk
                } else {
                    self.windows[i].free
                });
            }
        } else {
            for (i, win) in self.windows.iter().enumerate() {
                if self.open(i) {
                    layout.tiles[i] = Some(if win.max { desk } else { win.free });
                }
            }
        }
        self.layout = layout;
    }
    pub fn tick(&mut self, f: f32) -> bool {
        let mut more = false;
        for i in 0..N {
            let Some(dest) = self.layout.tiles[i] else {
                continue;
            };
            // Interpolate the remaining distance so a new target starts
            // from the displayed rectangle, even midway through a swap.
            let (target, phase) = &mut self.motion_targets[i];
            if *target != dest {
                *target = dest;
                *phase = 0.;
            }
            let prev = *phase;
            *phase = if !self.motion || self.drag.is_some() || self.windows[i].pos.w == 0. {
                1.
            } else {
                (prev + f).min(1.)
            };
            let remaining = |p: f32| crate::design::ease(1. - p);
            let factor = if *phase == 1. {
                1.
            } else {
                1. - remaining(*phase) / remaining(prev)
            };
            more |= self.windows[i].pos.slide(dest, factor);
        }
        more
    }
    pub fn show(&mut self, i: usize) {
        if self.tiled && self.front != i && self.open(self.front) {
            self.windows[self.front].max = false;
        }
        if !self.open(i)
            && (self.windows[i].state == State::Closed || self.windows[i].space != self.space)
        {
            let at = self.slots.iter().position(|&id| id == i).unwrap();
            self.slots[at..].rotate_left(1);
        }
        let at = self.order.iter().position(|id| *id == i).unwrap();
        self.order[at..].rotate_left(1);
        self.windows[i].space = self.space;
        self.windows[i].state = State::Open;
        self.parked[i] = false;
        self.front = i;
        self.reflow();
    }
    pub fn hide(&mut self, i: usize, closed: bool) {
        let win = &mut self.windows[i];
        win.state = if closed { State::Closed } else { State::Hidden };
        if closed {
            win.max = false;
        }
        self.parked[i] = false;
        self.focus_last();
        self.reflow();
    }
    pub fn desktop(&mut self) {
        let hide = (0..N).any(|i| self.open(i));
        for i in 0..N {
            if self.windows[i].space != self.space {
                continue;
            }
            if hide {
                self.parked[i] = self.open(i);
                if self.parked[i] {
                    self.windows[i].state = State::Hidden;
                }
            } else if self.parked[i] {
                self.windows[i].state = State::Open;
                self.parked[i] = false;
            }
        }
        self.focus_last();
        self.reflow();
    }
    pub fn tile(&mut self) {
        self.end(true);
        self.tiled = !self.tiled;
        for a in &mut self.windows {
            a.max = false;
        }
        self.reflow();
    }
    pub fn solo(&self) -> bool {
        self.tiled && self.monocle[self.space]
    }
    pub fn toggle_monocle(&mut self) {
        if !self.tiled || self.mobile {
            return;
        }
        self.end(true);
        self.monocle[self.space] = !self.monocle[self.space];
        for win in &mut self.windows {
            if win.space == self.space {
                win.max = false;
            }
        }
        self.reflow();
    }
    pub fn cycle_window(&mut self, forward: bool) {
        self.end(true);
        let step = if forward { 1 } else { N - 1 };
        if let Some(i) = (1..N)
            .map(|n| (self.front + n * step) % N)
            .find(|&i| self.open(i))
        {
            self.show(i);
        }
    }
    pub fn reset_split(&mut self, idx: usize) {
        self.end(true);
        if self.layout.dividers[idx].is_some() {
            let count = self.layout.tiles.iter().flatten().count();
            self.ratios[self.space][count][idx] = 0.;
            self.reflow();
        }
    }
    pub fn maximize(&mut self, i: usize) {
        if self.solo() {
            self.toggle_monocle();
            return;
        }
        self.show(i);
        self.windows[i].max = !self.windows[i].max;
        self.reflow();
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub fn swap_preview(&self) -> Option<(usize, usize)> {
        let d = self.drag?;
        Some((d.id, d.swap?))
    }
    pub fn moving(&self) -> bool {
        self.drag.is_some_and(|d| d.op == Op::Move)
    }
    pub fn begin(&mut self, i: usize, op: Op, x: f32, y: f32) {
        self.show(i);
        if self.tiled && (matches!(op, Op::Size(_)) || (op == Op::Move && !self.split())) {
            return;
        }
        if !self.mobile && matches!(op, Op::Move | Op::Size(_) | Op::Split(..)) {
            let count = self.layout.tiles.iter().flatten().count();
            self.drag = Some(Drag {
                op,
                id: i,
                x,
                y,
                before: self.windows,
                swap: None,
                ratios: self.ratios[self.space][count],
                count,
                divider: if let Op::Split(idx, _) = op {
                    self.layout.dividers[idx]
                } else {
                    None
                },
            });
        }
    }
    pub fn update(&mut self, x: f32, y: f32) {
        let Some(d) = self.drag else { return };
        let (dx, dy) = (x - d.x, y - d.y);
        if self.tiled && d.op == Op::Move {
            let destination =
                (0..N).find(|&id| id != d.id && self.layout.tiles[id].is_some_and(|a| a.has(x, y)));
            self.drag.as_mut().unwrap().swap = destination;
            return;
        }
        if d.divider.is_none() && (dx.abs() + dy.abs()) < 3. {
            return;
        }
        let i = d.id;
        if let Op::Split(idx, _) = d.op {
            let Some(div) = d.divider else {
                return;
            };
            let delta = if div.vertical { dx } else { dy };
            if delta.abs() < 1. {
                self.ratios[self.space][d.count] = d.ratios;
                self.reflow();
                self.tick(1.);
                return;
            }
            self.ratios[self.space][d.count][idx] =
                ((div.offset + delta) / div.span).clamp(0.001, 0.999);
        } else {
            let mut a = d.before[i].pos;
            let desk = self.screen;
            self.windows[i].max = false;
            match d.op {
                Op::Move => {
                    if d.before[i].max || a.w >= desk.w - 1. {
                        let frac = (d.x - a.x) / a.w;
                        a.w = a.w.min(desk.w * 0.76);
                        a.h = a.h.min(desk.h * 0.85);
                        a.x = d.x - a.w * frac;
                    }
                    a.x += dx;
                    a.y += dy;
                }
                Op::Size(mask) => {
                    if mask & LEFT != 0 {
                        let k = dx.clamp(desk.x - a.x, (a.w - min_width(i)).max(0.));
                        a.x += k;
                        a.w -= k;
                    }
                    if mask & RIGHT != 0 {
                        a.w = (a.w + dx).min(desk.right() - a.x);
                    }
                    if mask & TOP != 0 {
                        let k = dy.clamp(desk.y - a.y, (a.h - min_height(i)).max(0.));
                        a.y += k;
                        a.h -= k;
                    }
                    if mask & BOTTOM != 0 {
                        a.h = (a.h + dy).min(desk.bottom() - a.y);
                    }
                }
                _ => {}
            }
            self.windows[i].free = a.fit(desk, i);
        }
        self.reflow();
        self.tick(1.);
    }
    pub fn end(&mut self, cancel: bool) {
        let Some(d) = self.drag.take() else {
            return;
        };
        if cancel {
            self.windows = d.before;
            self.ratios[self.space][d.count] = d.ratios;
        } else if let Some(target) = d.swap
            && self.tiled
            && self.visible(d.id)
            && self.visible(target)
        {
            self.places[self.space].swap(d.id, target);
        }
        self.reflow();
    }
}
pub(super) fn min_height(id: usize) -> f32 {
    match id {
        READER | STUDIO => 350.,
        GALLERY => 324.,
        _ => 266.,
    }
}
fn min_width(i: usize) -> f32 {
    if i == FILES { 250. } else { 340. }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_boot_and_workspaces() {
        let mut m = Manager::new();
        m.size(900., 640.);
        assert!(!(0..N).any(|id| m.open(id)));
        m.show(TERM);
        m.switch(2);
        m.show(PREFS);
        assert!(!m.visible(TERM));
        m.desktop();
        m.switch(1);
        assert_eq!(m.front, TERM);
        m.switch(2);
        m.desktop();
        assert!(m.visible(PREFS));
        assert!(!m.visible(TERM));
    }
    fn manager() -> Manager {
        let mut m = Manager::new();
        m.show(FILES);
        m.show(READER);
        m.size(1200., 800.);
        m
    }
    #[test]
    fn portrait_reader_and_gallery_use_available_space_and_keep_usable_heights() {
        let mut m = Manager::new();
        m.size(768., 1024.);
        m.show(READER);
        assert_eq!(m.layout.tiles[READER], Some(m.screen));
        m.show(GALLERY);
        assert!(!m.dividers()[0].unwrap().vertical);
        for dy in [-1200., 1200.] {
            m.begin(GALLERY, Op::Split(0, false), 0., 0.);
            m.update(0., dy);
            m.end(false);
            for id in [READER, GALLERY] {
                assert!(m.layout.tiles[id].unwrap().h >= min_height(id));
            }
        }
        m.hide(READER, false);
        assert_eq!(m.layout.tiles[GALLERY], Some(m.screen));
        assert!(m.overlaps_window(m.screen));
        m.hide(GALLERY, false);
        assert!(!m.overlaps_window(m.screen));
    }
    #[test]
    fn monocle_survives_session_and_preserves_splits() {
        let mut m = manager();
        let original = m.layout.tiles;
        m.begin(READER, Op::Split(0, true), 0., 0.);
        m.update(70., 0.);
        m.end(false);
        let adjusted = m.layout.tiles;
        assert_ne!(adjusted, original);
        m.toggle_monocle();
        m.cycle_window(true);
        assert_eq!(m.layout.tiles[FILES], Some(m.screen));
        assert!(!m.visible(READER));
        m.switch(2);
        assert!(!m.solo());
        let mut m: Manager = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        m.size(1200., 800.);
        m.switch(1);
        assert!(m.solo());
        m.hide(FILES, false);
        assert_eq!(m.layout.tiles[READER], Some(m.screen));
        m.show(FILES);
        m.toggle_monocle();
        assert_eq!(adjusted, m.layout.tiles);
        m.reset_split(0);
        assert_eq!(original, m.layout.tiles);
    }
    #[test]
    fn reflow_is_consistent_at_different_refresh_rates() {
        let mut m = manager();
        m.maximize(READER);
        let mut fast = m.clone();
        for _ in 0..6 {
            m.tick(1. / (60. * 0.22));
        }
        for _ in 0..12 {
            fast.tick(1. / (120. * 0.22));
        }
        assert!((m.windows[READER].pos.x - fast.windows[READER].pos.x).abs() < 0.01);
        m.maximize(READER);
        m.tick(1.);
        assert_eq!(m.layout.tiles[READER], Some(m.windows[READER].pos));
    }
    #[test]
    fn tiling_fills_available_width_and_limits_both_sides() {
        for w in [672., 723., 1200., 2000.] {
            let mut m = manager();
            m.size(w, 800.);
            for dx in [-800., 1200., -80.] {
                m.begin(FILES, Op::Split(0, true), 0., 0.);
                m.update(dx, 0.);
                m.end(false);
                let [a, b, ..] = m.windows.map(|win| win.pos);
                assert!(a.w >= 249.9 && b.w >= 359.4);
                assert!((a.right() + GAP - b.x).abs() < 0.01);
                assert!((b.right() - m.screen.right()).abs() < 0.01);
            }
        }
    }
    #[test]
    fn swap_is_committed_only_on_drop() {
        let mut m = manager();
        let original = m.layout.tiles;
        for cancel in [true, false] {
            m.begin(READER, Op::Move, 580., 30.);
            m.update(100., 150.);
            assert_eq!(m.swap_preview(), Some((READER, FILES)));
            assert_eq!(m.layout.tiles, original);
            assert!(m.tiled);
            m.end(cancel);
            m.tick(1.);
            if cancel {
                assert_eq!(m.layout.tiles, original);
            }
        }
        assert_eq!(m.layout.tiles[FILES], original[READER]);
        assert_eq!(m.layout.tiles[READER], original[FILES]);
        assert_eq!(m.front, READER);
        assert!(m.swap_preview().is_none());
    }
    #[test]
    fn no_free_drag_in_auto_mode() {
        let mut m = manager();
        let original = m.layout.tiles;
        for op in [Op::Move, Op::Size(RIGHT)] {
            m.begin(FILES, op, 100., 35.);
            m.update(800., 100.);
            m.update(-5., 100.);
            m.end(false);
            assert_eq!(m.layout.tiles, original);
            assert!(m.tiled);
        }
        m.hide(READER, false);
        let single = m.layout.tiles;
        m.begin(FILES, Op::Move, 200., 30.);
        m.update(600., 500.);
        m.end(false);
        assert_eq!(m.layout.tiles, single);
    }
    #[test]
    fn swaps_keep_other_tiles_and_survive_restore() {
        let mut m = manager();
        m.show(TERM);
        m.tick(1.);
        let initial = m.layout.tiles;
        let target = initial[READER].unwrap();
        m.begin(TERM, Op::Move, 123., 400.);
        m.update(target.x + 10., target.y + 20.);
        m.end(false);
        let swapped = m.layout.tiles;
        assert_eq!(swapped[FILES], initial[FILES]);
        assert_eq!(swapped[TERM], initial[READER]);
        assert_eq!(swapped[READER], initial[TERM]);
        m.hide(TERM, false);
        assert!(m.visible(READER) && m.visible(FILES));
        m.show(TERM);
        m.switch(0);
        m.switch(1);
        assert_eq!(m.layout.tiles, swapped);
        m.reset();
        assert_eq!(m.layout.tiles, initial);
    }
    #[test]
    fn resize_stays_inside_desktop() {
        let mut m = manager();
        m.tile();
        m.tick(1.);
        for edge in [LEFT | TOP, RIGHT | BOTTOM, LEFT | BOTTOM, RIGHT | TOP] {
            for d in [10000., -10000.] {
                m.begin(READER, Op::Size(edge), 0., 0.);
                m.update(d, d);
                m.end(false);
                let a = m.windows[READER].pos;
                assert!(a.w >= 340. && a.h >= 266.);
                assert!(a.x >= m.screen.x - 0.01 && a.y >= m.screen.y - 0.01);
                assert!(
                    a.right() <= m.screen.right() + 0.01 && a.bottom() <= m.screen.bottom() + 0.01
                );
            }
        }
    }
    #[test]
    fn restore_preserves_focus_and_closure() {
        let mut m = manager();
        m.hide(FILES, true);
        m.desktop();
        assert!(!m.open(READER));
        m.desktop();
        assert!(m.open(READER));
        assert_eq!(m.windows[FILES].state, State::Closed);
        m.show(FILES);
        m.size(375., 700.);
        assert!(m.visible(FILES) && !m.visible(READER));
        m.hide(FILES, false);
        assert!(m.visible(READER));
        m.show(FILES);
        m.size(1024., 720.);
        assert!(m.split());
    }
    #[test]
    fn maximization_and_motion_can_be_reversed() {
        let mut m = manager();
        let a = m.windows[READER].pos;
        m.maximize(READER);
        assert!(m.tick(0.33));
        m.motion = false;
        assert!(!m.tick(0.33));
        assert_eq!(m.windows[READER].pos, m.screen);
        m.maximize(READER);
        m.tick(1.);
        assert_eq!(m.windows[READER].pos, a);
    }

    #[test]
    fn reader_keeps_a_column_and_focus_does_not_reorder_tiles() {
        let mut m = manager();
        m.show(TERM);
        m.tick(1.);
        let before = m.windows.map(|w| w.pos);
        assert_eq!(before[READER].h, m.screen.h);
        assert_eq!(before[FILES].x, before[TERM].x);
        assert!(before[FILES].bottom() < before[TERM].y);
        for i in [FILES, READER, TERM] {
            m.show(i);
            m.tick(1.);
            assert_eq!(m.windows.map(|w| w.pos), before);
        }
        m.maximize(TERM);
        assert!(m.visible(TERM) && !m.visible(READER));
        m.maximize(TERM);
        assert_eq!(m.layout.tiles[READER], Some(before[READER]));
        m.hide(TERM, false);
        assert_eq!(m.layout.tiles[FILES].unwrap().h, m.screen.h);
        m.show(TERM);
        assert_eq!(m.layout.tiles[TERM], Some(before[TERM]));
    }
    #[test]
    fn both_divider_axes_resize_cancel_and_restore() {
        let mut m = manager();
        m.show(TERM);
        m.tick(1.);
        for (index, div) in m.dividers().into_iter().enumerate() {
            let Some(div) = div else {
                continue;
            };
            let original = m.layout.tiles;
            m.begin(TERM, Op::Split(index, div.vertical), 0., 0.);
            m.update(36., 36.);
            assert_ne!(m.layout.tiles, original);
            m.end(true);
            assert_eq!(m.layout.tiles, original);
            m.begin(TERM, Op::Split(index, div.vertical), 0., 0.);
            m.update(-24., -24.);
            m.end(false);
            let adjusted = m.layout.tiles;
            m.show(PREFS);
            m.hide(PREFS, true);
            assert_eq!(m.layout.tiles, adjusted);
        }
    }
    #[test]
    fn all_app_sets_fit_without_overlap_or_losing_focus() {
        let mut m = Manager::new();
        for (w, h) in [
            (375., 667.),
            (672., 440.),
            (768., 1024.),
            (1024., 768.),
            (1440., 900.),
            (2560., 1440.),
        ] {
            m.size(w, h);
            for mask in 1..1 << N {
                for i in 0..N {
                    if mask & (1 << i) != 0 {
                        m.show(i);
                    } else {
                        m.hide(i, true);
                    }
                }
                for i in 0..N {
                    if !m.open(i) {
                        continue;
                    }
                    m.show(i);
                    assert!(m.visible(i));
                    let tiles = m.layout.tiles.iter().flatten().collect::<Vec<_>>();
                    if w >= 1440. {
                        // 1440 × 900 has room for two rows of four minimum-size windows.
                        let capacity = if w == 1440. { 8 } else { N };
                        assert_eq!(
                            tiles.len(),
                            ((mask as u32).count_ones() as usize).min(capacity)
                        );
                    }
                    if m.mobile {
                        assert_eq!(tiles.len(), 1);
                    }
                    assert_eq!(m.dividers().iter().flatten().count(), tiles.len() - 1);
                    for (j, a) in tiles.iter().enumerate() {
                        assert!(a.x >= m.screen.x && a.y >= m.screen.y);
                        assert!(
                            a.right() <= m.screen.right() + 0.01
                                && a.bottom() <= m.screen.bottom() + 0.01
                        );
                        for b in &tiles[j + 1..] {
                            assert!(
                                a.right() <= b.x
                                    || b.right() <= a.x
                                    || a.bottom() <= b.y
                                    || b.bottom() <= a.y
                            );
                        }
                    }
                }
            }
        }
    }
}
