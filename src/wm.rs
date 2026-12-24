//! Window policy lives here. Coordinates are in logical pixels.
pub const FILES: usize = 0;
pub const READER: usize = 1;
pub const TERM: usize = 2;
pub const MONITOR: usize = 3;
pub const PREFS: usize = 4;
pub const N: usize = 5;
pub const APPS: [&str; N] = ["파일", "문서 뷰어", "터미널", "작업 관리자", "시스템 설정"];
pub const GAP: f32 = 14.;
#[derive(Copy, Clone, Default, Debug, PartialEq)]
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
    fn fit(self, desk: Rect, min: f32) -> Rect {
        let w = self.w.max(min).min(desk.w);
        let h = self.h.max(266.).min(desk.h);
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
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Open,
    Hidden,
    Closed,
}
#[derive(Clone, Copy)]
pub struct Window {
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
    Body,
    Move,
    Size(u8),
    Split,
    Min,
    Max,
    Close,
    Pick(usize),
    Folder(usize),
    Browse,
    Home,
    Grid(bool),
    Search,
    Result(usize),
    Up,
    Page(i32),
    Link(usize),
    Pin(usize),
    Filter,
    Cycle(i32),
    Launch(usize),
    Tile,
    Desktop,
    Menu(u8),
    Dark,
    Wallpaper,
    DeskIcon(usize),
    Preview(i32),
    Resume,
    Save(usize),
    Saved,
    WallpaperChoice(usize),
    Calendar,
    Focus,
    Space(usize),
    Dock(usize),
    Align,
    Shortcuts,
    DashboardTab(u8),
    Palette(usize),
    Accent(usize),
    Documents,
    Process(usize),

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
    tiled: bool,
    ratio: f32,
}
pub struct Manager {
    pub w: f32,
    pub h: f32,
    pub screen: Rect,
    pub windows: [Window; N],
    pub front: usize,
    pub space: usize,
    pub order: [usize; N],
    pub tiled: bool,
    pub ratio: f32,
    pub mobile: bool,
    pub motion: bool,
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
            order: [0, 1, 2, 3, 4],
            tiled: true,
            ratio: 0.35,
            mobile: false,
            motion: true,
            drag: None,
            parked: [false; N],
        }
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
                    800.,
                    700.,
                    (w * 0.82).max(660.),
                    (w * 0.76).max(660.),
                ][i]
                    .min(desk.w);
                let height = [560_f32, 700., 410., desk.h * 0.98, desk.h * 0.98][i].min(desk.h);

                r(
                    (w - width) * 0.5,
                    desk.y + (desk.h - height) * 0.5,
                    width,
                    height,
                )
            } else {
                a.free
            }
            .fit(desk, min_width(i));
            if !self.open(i) {
                self.windows[i].pos = Rect::default();
            }
        }
        self.tick(1.);
    }
    pub fn reset(&mut self) {
        self.tiled = true;
        self.ratio = 0.4;
        for window in &mut self.windows {
            window.max = false;
            window.free = Rect::default();
        }
        self.size(self.w, self.h);
    }
    pub fn open(&self, i: usize) -> bool {
        self.windows[i].state == State::Open && self.windows[i].space == self.space
    }
    pub fn visible(&self, i: usize) -> bool {
        self.open(i) && (!self.mobile || i == self.front)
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
    }
    pub fn split(&self) -> bool {
        self.tiled
            && !self.mobile
            && self.open(FILES)
            && self.open(READER)
            && !self.windows[FILES].max
            && !self.windows[READER].max
    }
    fn target(&self, i: usize) -> Rect {
        let desk = self.screen;
        if self.mobile || self.windows[i].max {
            return desk;
        }
        if self.split() && i <= READER {
            let span = desk.w - GAP;
            let left = (span * self.ratio).clamp(250., span - 360.).round();
            if i == FILES {
                return r(desk.x, desk.y, left, desk.h);
            }
            return r(desk.x + left + GAP, desk.y, span - left, desk.h);
        }
        self.windows[i].free
    }
    pub fn tick(&mut self, f: f32) -> bool {
        let mut more = false;
        for i in 0..N {
            if !self.visible(i) {
                continue;
            }
            let dest = self.target(i);
            let factor = if !self.motion || self.drag.is_some() || self.windows[i].pos.w == 0. {
                1.
            } else {
                f
            };
            more |= self.windows[i].pos.slide(dest, factor);
        }
        more
    }
    pub fn show(&mut self, i: usize) {
        if self.tiled && i <= READER && self.open(1 - i) {
            self.windows[1 - i].max = false;
        }
        let at = self.order.iter().position(|id| *id == i).unwrap();
        self.order[at..].rotate_left(1);
        self.windows[i].space = self.space;
        self.windows[i].state = State::Open;
        self.parked[i] = false;
        self.front = i;
    }
    pub fn hide(&mut self, i: usize, closed: bool) {
        let win = &mut self.windows[i];
        win.state = if closed { State::Closed } else { State::Hidden };
        if closed {
            win.max = false;
        }
        self.parked[i] = false;
        self.focus_last();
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
    }
    pub fn tile(&mut self) {
        self.tiled = !self.tiled;
        for a in &mut self.windows {
            a.max = false;
        }
    }
    pub fn maximize(&mut self, i: usize) {
        self.show(i);
        self.windows[i].max = !self.windows[i].max;
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub fn begin(&mut self, i: usize, op: Op, x: f32, y: f32) {
        self.show(i);
        if !self.mobile && matches!(op, Op::Move | Op::Size(_) | Op::Split) {
            self.drag = Some(Drag {
                op,
                id: i,
                x,
                y,
                before: self.windows,
                tiled: self.tiled,
                ratio: self.ratio,
            });
        }
    }
    pub fn update(&mut self, x: f32, y: f32) {
        let Some(d) = self.drag else { return };
        let (dx, dy) = (x - d.x, y - d.y);
        if (dx.abs() + dy.abs()) < 3. && self.tiled == d.tiled {
            return;
        }
        let i = d.id;
        if d.op == Op::Split {
            let span = self.screen.w - GAP;
            self.ratio = ((d.before[FILES].pos.w + dx) / span).clamp(250. / span, 1. - 360. / span);
        } else {
            if self.split() && i <= READER {
                for win in &mut self.windows[..2] {
                    win.free = win.pos;
                }
                self.tiled = false;
            }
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
                        let k = dy.clamp(desk.y - a.y, (a.h - 266.).max(0.));
                        a.y += k;
                        a.h -= k;
                    }
                    if mask & BOTTOM != 0 {
                        a.h = (a.h + dy).min(desk.bottom() - a.y);
                    }
                }
                _ => {}
            }
            self.windows[i].free = a.fit(desk, min_width(i));
        }
        self.tick(1.);
    }
    pub fn end(&mut self, cancel: bool) {
        if let Some(d) = self.drag.take()
            && cancel
        {
            self.windows = d.before;
            self.tiled = d.tiled;
            self.ratio = d.ratio;
        }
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
    fn tiling_fills_available_width_and_limits_both_sides() {
        for w in [672., 723., 1200., 2000.] {
            let mut m = manager();
            m.size(w, 800.);
            for dx in [-800., 1200., -80.] {
                m.begin(FILES, Op::Split, 0., 0.);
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
    fn dragging_detaches_and_cancel_restores_the_pair() {
        let mut m = manager();
        let original = m.windows[READER].pos;
        m.begin(READER, Op::Move, 580., 90.);
        m.update(400., 150.);
        assert!(!m.tiled);
        assert!(m.windows[READER].pos.x < original.x);
        m.end(true);
        assert!(m.tiled);
        assert_eq!(m.windows[READER].pos, original);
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
}
