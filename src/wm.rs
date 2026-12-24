//! Window policy lives here. Coordinates are in logical pixels.
pub const FILES: usize = 0;
pub const READER: usize = 1;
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
}
impl Window {
    fn new() -> Self {
        Self {
            pos: Rect::default(),
            free: Rect::default(),
            state: State::Open,
            max: false,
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
    Settings,
    Process(usize),
    Saved,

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
    before: [Window; 2],
    tiled: bool,
    ratio: f32,
}
pub struct Manager {
    pub w: f32,
    pub h: f32,
    pub screen: Rect,
    pub windows: [Window; 2],
    pub front: usize,
    pub tiled: bool,
    pub ratio: f32,
    pub mobile: bool,
    pub motion: bool,
    drag: Option<Drag>,
    parked: [bool; 2],
}
impl Manager {
    pub fn new() -> Self {
        Self {
            w: 0.,
            h: 0.,
            screen: Rect::default(),
            windows: [Window::new(); 2],
            front: READER,
            tiled: true,
            ratio: 0.35,
            mobile: false,
            motion: true,
            drag: None,
            parked: [false; 2],
        }
    }
    pub fn size(&mut self, w: f32, h: f32) {
        self.drag = None;
        self.w = w;
        self.h = h;
        self.mobile = w < 672.;
        let m = if self.mobile {
            6.
        } else {
            (w * 0.035).min(66.)
        };
        self.screen = r(
            m,
            if self.mobile { 56. } else { 66. },
            w - 2. * m,
            (h - if self.mobile { 142. } else { 168. }).max(250.),
        );
        if self.windows[0].free.w == 0. {
            self.reset();
        }
        for i in 0..2 {
            self.windows[i].free = self.windows[i].free.fit(self.screen, min_width(i));
            if !self.visible(i) {
                self.windows[i].pos = Rect::default();
            }
        }
        self.tick(1.);
    }
    pub fn reset(&mut self) {
        let d = self.screen;
        self.tiled = true;
        self.ratio = 0.35;
        self.windows = [Window::new(); 2];
        self.front = READER;
        self.windows[0].free = r(
            d.x + d.w * 0.03,
            d.y + d.h * 0.06,
            (d.w * 0.36).min(450.),
            (d.h * 0.80).min(520.),
        )
        .fit(d, 250.);
        self.windows[1].free = r(
            d.x + d.w * 0.34,
            d.y + d.h * 0.1,
            (d.w * 0.63).min(840.),
            (d.h * 0.86).min(680.),
        )
        .fit(d, 360.);
    }
    pub fn open(&self, i: usize) -> bool {
        self.windows[i].state == State::Open
    }
    pub fn visible(&self, i: usize) -> bool {
        self.open(i) && (!self.mobile || i == self.front)
    }
    pub fn split(&self) -> bool {
        self.tiled
            && !self.mobile
            && self.open(0)
            && self.open(1)
            && !self.windows.iter().any(|a| a.max && a.state == State::Open)
    }
    fn mid(&self) -> f32 {
        let n = self.screen.w - GAP;
        (n * self.ratio).clamp(250., (n - 360.).max(250.)).round()
    }
    fn target(&self, i: usize) -> Rect {
        let d = self.screen;
        if self.mobile || self.windows[i].max {
            return d;
        }
        if !self.tiled {
            return self.windows[i].free;
        }
        let h = d.h.min(820.);
        let y = d.y + ((d.h - h) / 2.).round();
        if self.split() {
            let left = self.mid();
            if i == FILES {
                r(d.x, y, left, h)
            } else {
                r(d.x + left + GAP, y, d.w - left - GAP, h)
            }
        } else {
            let w = d.w.min(if i == FILES { 520. } else { 816. });
            r(d.x + (d.w - w) / 2., y, w, h)
        }
    }
    pub fn tick(&mut self, f: f32) -> bool {
        let mut more = false;
        for i in 0..2 {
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
        if self.tiled && i != self.front {
            self.windows[1 - i].max = false;
        }
        self.windows[i].state = State::Open;
        self.front = i;
    }
    pub fn hide(&mut self, i: usize, closed: bool) {
        let a = &mut self.windows[i];
        a.state = if closed { State::Closed } else { State::Hidden };
        if closed {
            a.max = false;
        }
        if self.open(1 - i) {
            self.front = 1 - i;
        }
    }
    pub fn desktop(&mut self) {
        if self.open(0) || self.open(1) {
            self.parked = [self.open(0), self.open(1)];
            for win in &mut self.windows {
                if win.state == State::Open {
                    win.state = State::Hidden;
                }
            }
        } else {
            for i in 0..2 {
                if self.parked[i] && self.windows[i].state == State::Hidden {
                    self.windows[i].state = State::Open;
                }
            }
            if !self.open(self.front) {
                self.show(if self.open(0) { 0 } else { 1 });
            }
        }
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
            if self.tiled {
                for win in &mut self.windows {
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
    fn manager() -> Manager {
        let mut m = Manager::new();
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
                let [a, b] = m.windows.map(|win| win.pos);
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
