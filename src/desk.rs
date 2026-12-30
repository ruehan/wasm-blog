//! Desktop widgets are laid out in logical pixels, independently of dashboard pages.
use super::*;
use Action::*;
use design::*;
use serde::{Deserialize, Serialize};

pub(super) const EDIT: u8 = 9;
const KEY: &str = "galpi:desktop-widgets:v1";
fn names() -> [&'static str; 8] {
    [
        tr!("시계", "Clock"),
        tr!("달력", "Calendar"),
        tr!("사진", "Photos"),
        tr!("개발 노트", "Dev Notes"),
        tr!("음악", "Music"),
        tr!("시스템 모니터", "System monitor"),
        tr!("집중 타이머", "Focus timer"),
        tr!("최신 활동", "Latest activity"),
    ]
}
const ICONS: [usize; 8] = [17, 12, GALLERY, READER, MUSIC, MONITOR, 17, TIMELINE];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Edit,
    Done,
    Choose,
    Add(usize),
    Select(usize),
    Size,
    Place(usize, usize),
    Visibility,
    Remove,
    Page(usize),
    Clock,
    Play,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Item {
    kind: usize,
    x: u8,
    y: u8,
    size: u8,
}
impl Item {
    fn new(kind: usize) -> Self {
        Self {
            kind,
            x: 100,
            y: 0,
            size: 0,
        }
    }
}
#[derive(Serialize, Deserialize)]
struct Layout {
    items: Vec<Item>,
    analog: bool,
    #[serde(default)]
    split_clock: bool,
    #[serde(default)]
    hidden: bool,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            items: vec![Item::new(0), Item::new(3)],
            analog: false,
            split_clock: false,
            hidden: false,
        }
    }
}
impl Layout {
    fn parse(s: &str) -> Option<Self> {
        let value: Self = serde_json::from_str(s).ok()?;
        let mut used = [false; 8];
        for item in &value.items {
            if item.kind >= names().len()
                || used[item.kind]
                || item.x > 100
                || item.y > 100
                || item.size > 3
            {
                return None;
            }
            used[item.kind] = true;
        }
        Some(value)
    }
}

#[derive(Default)]
pub(super) struct Desk {
    layout: Layout,
    page: usize,
    selected: Option<usize>,
    picker: bool,
    failed: bool,
    drag: Option<(usize, f32, f32)>,
    preview: Option<(usize, u8, u8)>,
    pub monitor: bool,
    pub photo: bool,
    pub music: bool,
    pub conceal: f32,
}

#[derive(Clone, Copy)]
struct Grid {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    cols: usize,
    rows: usize,
}
impl Grid {
    fn new(w: f32, h: f32, icons: bool, paged: bool) -> Self {
        let left = if icons { 108. } else { 8. };
        let y = if paged { 56. } else { 8. };
        let width = w - left - 8.;
        let height = h - y - 76.;
        let cols = ((width / 204.) as usize).max(1);
        let rows = ((height / 160.) as usize).max(1);
        let cw = width / cols as f32;
        Self {
            x: w - 8. - cw * cols as f32,
            y,
            w: cw,
            h: (height / rows as f32).min(216.),
            cols,
            rows,
        }
    }
    fn span(self, item: Item) -> (usize, usize) {
        let (cols, rows) = match item.size {
            1 if self.cols > 1 => (2, 1),
            1 | 3 => (1, 2),
            2 => (2, 2),
            _ => (1, 1),
        };
        (cols.min(self.cols), rows.min(self.rows))
    }
    fn position(self, item: Item, x: f32, y: f32) -> (u8, u8) {
        let (cols, rows) = self.span(item);
        let axis = |v: f32, n: usize| {
            if n == 0 {
                0
            } else {
                (100. * v.round() / n as f32).clamp(0., 100.).round() as u8
            }
        };
        (
            axis((x - self.x) / self.w, self.cols - cols),
            axis((y - self.y) / self.h, self.rows - rows),
        )
    }
    fn place(self, items: &[Item]) -> Vec<(usize, Rect)> {
        let mut out: Vec<(usize, Rect)> = Vec::new();
        for &item in items {
            let (cw, ch) = self.span(item);
            let x = (self.cols - cw) as f32 * item.x as f32 / 100.;
            let y = (self.rows - ch) as f32 * item.y as f32 / 100.;
            for page in 0..=items.len() {
                let mut best = None;
                let mut distance = f32::INFINITY;
                for row in 0..=self.rows - ch {
                    for col in 0..=self.cols - cw {
                        let d = (x - col as f32).powi(2) + (y - row as f32).powi(2);
                        if d >= distance {
                            continue;
                        }
                        let b = r(
                            self.x + col as f32 * self.w,
                            self.y + row as f32 * self.h,
                            self.w * cw as f32,
                            self.h * ch as f32,
                        )
                        .inset(6.);
                        if !out.iter().any(|(p, a)| *p == page && overlaps(*a, b)) {
                            best = Some(b);
                            distance = d;
                        }
                    }
                }
                if let Some(b) = best {
                    out.push((page, b));
                    break;
                }
            }
        }
        out
    }
}
fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.right() && a.right() > b.x && a.y < b.bottom() && a.bottom() > b.y
}

impl Desk {
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub fn load() -> Self {
        let layout = Layout::parse(&storage::read(KEY)).unwrap_or_default();
        Self {
            conceal: f32::from(layout.hidden),
            layout,
            ..Self::default()
        }
    }
    pub fn visibility_label(&self) -> &'static str {
        if self.layout.hidden {
            tr!("위젯 표시", "Show widgets")
        } else {
            tr!("위젯 숨기기", "Hide widgets")
        }
    }
    pub fn tick(&mut self, dt: f32, motion: bool) -> bool {
        design::transition(
            &mut self.conceal,
            self.layout.hidden,
            if motion { dt } else { 200. },
        )
    }
    fn persist(&mut self) {
        self.failed = !storage::write(KEY, &serde_json::to_string(&self.layout).unwrap());
    }
    fn index(&self, k: usize) -> Option<usize> {
        self.layout.items.iter().position(|item| item.kind == k)
    }
}

#[wasm_bindgen]
impl Desktop {
    pub fn desktop_hold(&mut self, x: f32, y: f32) -> bool {
        if let Some(Op::Dock(id)) = self.at(x, y).map(|b| b.op)
            && self.start_preview(id, true)
        {
            self.pressed = None;
            return true;
        }
        if !self.lock.active && self.file_context(x, y) {
            return true;
        }
        if self.hold_hint(x, y) {
            return true;
        }
        if self.lock.active
            || self.menu != 0
            || y >= self.wm.h - 72.
            || self
                .at(x, y)
                .is_some_and(|b| b.win.is_some() || matches!(b.op, Op::DeskIcon(_)))
        {
            return false;
        }
        self.desk_action(Edit);
        true
    }
}
impl Desktop {
    fn grid(&self) -> (Grid, Vec<(usize, Rect)>) {
        self.grid_for(&self.desk.layout.items)
    }
    fn grid_for(&self, items: &[Item]) -> (Grid, Vec<(usize, Rect)>) {
        for paged in [false, true] {
            let grid = Grid::new(self.wm.w, self.wm.h, self.shortcuts, paged);
            let cells = grid.place(items);
            if paged || cells.iter().all(|(p, _)| *p == 0) {
                return (grid, cells);
            }
        }
        unreachable!()
    }
    pub(super) fn desk_action(&mut self, a: Action) {
        self.invalidate();
        let d = &mut self.desk;
        match a {
            Edit | Done => {
                self.menu = if a == Edit { EDIT } else { 0 };
                d.drag = None;
                d.preview = None;
                d.picker = false;
                d.selected = None;
                self.pressed = None;
                self.focus = None;
                self.swipe = None;
                self.wm.end(true);
                return;
            }
            Choose => {
                d.picker = !d.picker;
                return;
            }
            Add(k) => {
                d.layout.hidden = false;
                if d.index(k).is_none() {
                    d.layout.items.push(Item::new(k));
                }
                d.selected = Some(k);
                d.picker = false;
            }
            Select(k) => {
                d.selected = Some(k);
                return;
            }
            Page(p) => {
                d.page = p;
                d.selected = None;
                return;
            }
            Clock => {
                (d.layout.analog, d.layout.split_clock) =
                    match (d.layout.analog, d.layout.split_clock) {
                        (true, _) => (false, true),
                        (false, true) => (false, false),
                        _ => (true, false),
                    };
            }
            Visibility => {
                d.layout.hidden = !d.layout.hidden;
                d.persist();
                self.menu = 0;
                return;
            }
            Place(col, row) => {
                let Some(i) = d.selected.and_then(|k| d.index(k)) else {
                    return;
                };
                let (grid, cells) = self.grid();
                let item = self.desk.layout.items[i];
                let (px, py) = grid.position(
                    item,
                    grid.x + col as f32 * grid.w,
                    grid.y + row as f32 * grid.h,
                );
                self.move_widget(i, px, py, grid, &cells);
                return;
            }
            Play => {
                if let Some(url) = self.music.featured_link() {
                    self.link = url;
                }
                return;
            }
            Size | Remove => {
                let Some(i) = d.selected.and_then(|k| d.index(k)) else {
                    return;
                };
                if a == Remove {
                    d.layout.items.remove(i);
                    d.selected = None;
                } else {
                    let grid = self.grid().0;
                    let item = &mut self.desk.layout.items[i];
                    let old = grid.span(*item);
                    for _ in 0..4 {
                        item.size = (item.size + 1) % 4;
                        if grid.span(*item) != old {
                            break;
                        }
                    }
                }
            }
        }
        self.desk.persist();
        if let Some(i) = self.desk.selected.and_then(|k| self.desk.index(k)) {
            self.desk.page = self.grid().1[i].0;
        }
    }

    pub(super) fn desk_pointer(&mut self, phase: u8, hit: Option<Hit>, x: f32, y: f32) -> bool {
        if phase == 0
            && let Some(Hit {
                op: Op::Widget(Select(k)),
                area,
                ..
            }) = hit
        {
            self.desk.drag = Some((k, x - area.x, y - area.y));
            self.desk.selected = Some(k);
            self.invalidate();
            return true;
        }
        let Some((k, dx, dy)) = self.desk.drag else {
            return false;
        };
        let Some(i) = self.desk.index(k) else {
            return false;
        };
        let (grid, cells) = self.grid();
        let origin = cells[i].1;
        let (left, top) = (x - dx, y - dy);
        if phase != 3 && (left - origin.x).hypot(top - origin.y) > 6. {
            let (px, py) = grid.position(self.desk.layout.items[i], left - 6., top - 6.);
            self.desk.preview = Some((i, px, py));
        } else {
            self.desk.preview = None;
        }
        if phase >= 2 {
            if let Some((_, px, py)) = self.desk.preview.take() {
                self.move_widget(i, px, py, grid, &cells);
            }
            self.desk.drag = None;
        }
        self.invalidate();
        true
    }
    fn move_widget(&mut self, i: usize, px: u8, py: u8, grid: Grid, cells: &[(usize, Rect)]) {
        let origin = cells[i].1;
        // Freeze the current page's resolved positions before moving its
        // first-priority tile. Otherwise every auto-placed tile follows it.
        let page = cells[i].0;
        let first = cells.iter().position(|c| c.0 == page).unwrap();
        let items = &mut self.desk.layout.items;
        let mut moving = items[i];
        moving.x = px;
        moving.y = py;
        items[i] = moving;
        let target = grid.place(&[moving])[0].1;
        for (j, (p, b)) in cells.iter().enumerate() {
            if *p != page || j == i {
                continue;
            }
            let at = if overlaps(target, *b) { origin } else { *b };
            let item = &mut items[j];
            (item.x, item.y) = grid.position(*item, at.x - 6., at.y - 6.);
        }
        items[first..=i].rotate_right(1);
        self.desk.page = self.grid().1[first].0;
        self.desk.persist();
    }
    fn desk_button(&mut self, b: Rect, action: Action, label: &'static str, on: bool, t: Theme) {
        let op = Op::Widget(action);
        self.control_face(b, op, label, Tone::toggle(on), t);
        self.add(None, b, op, label);
    }

    pub(super) fn desk_widgets(&mut self, t: Theme) {
        let editing = self.menu == EDIT;
        let (w, h) = (self.wm.w, self.wm.h);
        let visible = self.dashboard_widgets();
        let items: Vec<_> = self
            .desk
            .layout
            .items
            .iter()
            .copied()
            .filter(|item| {
                editing
                    || match item.kind {
                        2 => visible[0],
                        3 => visible[2],
                        4 => visible[3] || !self.player.names.is_empty(),
                        7 => !self.timeline.items.is_empty(),
                        _ => true,
                    }
            })
            .collect();
        let (grid, cells) = self.grid_for(&items);
        let pages = 1 + cells.iter().map(|c| c.0).max().unwrap_or(0);
        self.desk.page = self.desk.page.min(pages - 1);
        self.desk.photo = false;
        self.desk.music = false;
        self.desk.monitor = false;
        if self.menu == 5
            || ((self.desk.layout.items.is_empty() || self.desk.conceal == 1.) && !editing)
        {
            return;
        }
        self.gpu_layer(N + 2, r(0., 0., w, h));
        if editing {
            self.hits.clear();
            self.add(None, r(0., 0., w, h), Op::Body, "");
            self.canvas.alpha(r(0., 0., w, h), 0., 0x102237, 65);
            for row in 0..grid.rows {
                for col in 0..grid.cols {
                    let b = r(
                        grid.x + grid.w * col as f32,
                        grid.y + grid.h * row as f32,
                        grid.w,
                        grid.h,
                    )
                    .inset(6.);
                    self.canvas.alpha(b, 22., WHITE, 23);
                    if let Some(index) = self.desk.selected.and_then(|k| self.desk.index(k)) {
                        let (cw, ch) = grid.span(self.desk.layout.items[index]);
                        let target =
                            r(b.x, b.y, grid.w * cw as f32 - 12., grid.h * ch as f32 - 12.);
                        if col + cw <= grid.cols
                            && row + ch <= grid.rows
                            && !cells.iter().enumerate().any(|(j, (p, a))| {
                                *p == self.desk.page && j != index && overlaps(*a, target)
                            })
                            && !overlaps(b, cells[index].1)
                        {
                            let op = Op::Widget(Place(col, row));
                            if self.hot(op) {
                                self.canvas.alpha(target, 22., t.selected, 135);
                            }
                            let (x, y) = (b.x + b.w / 2., b.y + b.h / 2.);
                            self.canvas
                                .alpha(r(x - 13., y - 13., 26., 26.), 13., 0x132e46, 95);
                            for dir in [true, false] {
                                let (dx, dy) = if dir { (6., 0.) } else { (0., 6.) };
                                self.canvas
                                    .line(&[(x - dx, y - dy), (x + dx, y + dy)], 1.6, WHITE);
                            }
                            self.add(None, b, op, tr!("빈 칸으로 이동", "Move to empty space"));
                        }
                    }
                }
            }
        }
        if pages > 1 && (editing || self.desk.conceal == 0.) {
            let p = self.desk.page;
            let bar = r(w / 2. - 78., 7., 156., 44.);
            self.frosted(bar, CARD_RADIUS, t);
            self.canvas
                .center(bar, &format!("{} / {pages}", p + 1), 13., t.ink, true);
            self.desk_button(
                r(bar.x, bar.y, 44., 44.),
                Page((p + pages - 1) % pages),
                "‹",
                false,
                t,
            );
            self.desk_button(
                r(bar.right() - 44., bar.y, 44., 44.),
                Page((p + 1) % pages),
                "›",
                false,
                t,
            );
        }
        for (i, (p, b)) in cells.into_iter().enumerate() {
            if p != self.desk.page || (!editing && self.wm.overlaps_window(b)) {
                continue;
            }
            let light = self.widget_light(b);
            let mut b = b;
            if !editing {
                let v = self.desk.conceal;
                b.x += (w - b.x + 24.) * design::ease(v);
            }
            let k = items[i].kind;
            let start = self.hits.len();
            if editing && self.desk.selected == Some(k) {
                self.canvas.panel(b.inset(-4.), 24., t.accent);
                self.canvas.panel(b, 21., t.bg);
            }
            if k != 2 {
                self.frosted(b, WINDOW_RADIUS, t);
                let boost = if t.dark { light } else { 1. - light };
                self.canvas
                    .alpha(b, WINDOW_RADIUS, t.bg, (52. + 116. * boost) as u8);
            }
            let cx = b.x + b.w / 2.;
            let cy = b.y + b.h / 2.;
            match k {
                0 => {
                    if self.desk.layout.analog {
                        let wide = b.w > b.h * 1.9;
                        let tall = b.h > b.w + 48.;
                        let dial_x = if wide { b.x + b.h / 2. } else { cx };
                        self.canvas.dial(
                            dial_x,
                            cy - if tall { 18. } else { 0. },
                            self.minutes,
                            b.h.min(b.w) - 24.,
                            t,
                        );
                        if wide {
                            self.canvas.center(
                                r(b.x + b.h, cy - 34., b.w - b.h - 10., 42.),
                                &self.time,
                                30.,
                                t.ink,
                                true,
                            );
                            self.canvas.center(
                                r(b.x + b.h, cy + 10., b.w - b.h - 10., 24.),
                                &self.date,
                                13.,
                                t.muted,
                                false,
                            );
                        } else if tall {
                            self.canvas.center(
                                r(b.x, cy + b.w / 2. - 16., b.w, 26.),
                                &self.date,
                                14.,
                                t.ink,
                                true,
                            );
                        }
                    } else if self.desk.layout.split_clock {
                        let stacked = b.h > b.w * 1.2;
                        let d = if stacked {
                            (b.w * 0.72).min((b.h - 66.) / 2.).min(152.)
                        } else {
                            (b.w * 0.42).min(b.h * 0.59).min(152.)
                        };
                        let height = if stacked { 2. * d + 8. } else { d };
                        let y = cy - height * 0.5 - 13.;
                        for (i, value) in [self.minutes / 60, self.minutes % 60]
                            .into_iter()
                            .enumerate()
                        {
                            let x = if stacked {
                                cx - d / 2.
                            } else if i == 0 {
                                cx - d - 4.
                            } else {
                                cx + 4.
                            };
                            let y = if stacked && i == 1 { y + d + 8. } else { y };
                            let face = r(x, y, d, d);
                            self.canvas.enamel(face, d * 0.16, 0x354862, 0x152339);
                            self.canvas
                                .center(face, &format!("{value:02}"), d * 0.62, WHITE, true);
                            self.canvas
                                .alpha(r(x, y + d / 2., d, 1.5), 0., 0x0b1424, 184);
                        }
                        self.canvas.center(
                            r(b.x, y + height + 6., b.w, 24.),
                            &self.date,
                            13.,
                            t.ink,
                            true,
                        );
                    } else {
                        let size = (b.w * 0.29).min(b.h * 0.44).min(105.);
                        self.canvas.center(
                            r(b.x, cy - size * 0.65 - 10., b.w, size * 1.3),
                            &self.time,
                            size,
                            t.ink,
                            true,
                        );
                        self.canvas.center(
                            r(b.x, cy + size * 0.54 - 3., b.w, 26.),
                            &self.date,
                            14.,
                            t.muted,
                            false,
                        );
                    }
                    self.add(
                        None,
                        b,
                        Op::Widget(Clock),
                        tr!("시계 형식 전환", "Change clock format"),
                    );
                }
                1 => self.month_widget(b, t),
                2 => {
                    self.desk.photo = true;
                    self.gallery_tile(b, t);
                }
                3 => self.notes_tile(b, t),
                4 => {
                    if !self.player.names.is_empty() {
                        self.desk.music = !editing;
                        self.player_widget(b, t);
                    } else {
                        self.music_tile(b, t);
                        if self.music.featured_link().is_some() {
                            let a = r(b.x + 14., cy - 20., 40., 40.);
                            self.canvas.alpha(a, 20., 0x09162a, 188);
                            self.canvas.line(
                                &[
                                    (a.x + 17., cy - 7.),
                                    (a.x + 27., cy),
                                    (a.x + 17., cy + 7.),
                                    (a.x + 17., cy - 7.),
                                ],
                                2.,
                                WHITE,
                            );
                            self.add(
                                None,
                                a,
                                Op::Widget(Play),
                                tr!("YouTube에서 첫 곡 재생", "Play first track on YouTube"),
                            );
                        }
                    }
                }
                5 => {
                    self.desk.monitor = true;
                    let kb = monitor::memory_kib();
                    self.canvas.text(
                        r(b.x + 16., cy - 60., b.w - 30., 28.),
                        tr!("시스템 모니터", "System monitor"),
                        15.,
                        t.ink,
                        true,
                    );
                    for (i, (name, value)) in [
                        ("Wasm", format!("{:.1} MiB", kb as f32 / 1024.)),
                        (tr!("렌더링", "Render"), format!("{} FPS", self.monitor.fps)),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let y = cy - 21. + i as f32 * 43.;
                        self.canvas
                            .text(r(b.x + 16., y, 54., 32.), name, 13., t.muted, false);
                        self.canvas.centered_title(
                            r(b.x + 68., y, b.w - 78., 32.),
                            &value,
                            17.,
                            t.ink,
                            true,
                        );
                    }
                    self.add(
                        None,
                        b,
                        Op::Launch(MONITOR),
                        tr!("작업 관리자 열기", "Open Task Manager"),
                    );
                }
                7 => self.latest_widget(b, t),
                _ => {
                    let remaining = self
                        .focus_start
                        .map(|s| 25 - (self.minutes + 1440 - s) % 1440);
                    self.canvas.center(
                        r(b.x, cy - 61., b.w, 26.),
                        tr!("집중 타이머", "Focus timer"),
                        14.,
                        t.muted,
                        true,
                    );
                    self.canvas.center(
                        r(b.x, cy - 34., b.w, 57.),
                        &tr_fmt!("{}분", "{} min", remaining.unwrap_or(25)),
                        36.,
                        t.ink,
                        true,
                    );
                    let label = if remaining.is_some() {
                        tr!("집중 중지", "End focus")
                    } else {
                        tr!("집중 시작", "Start focus")
                    };
                    let pill = r(cx - 60., cy + 28., 120., 36.);
                    self.canvas.panel(pill, 18., t.selected);
                    self.canvas.center(pill, label, 14., t.ink, true);
                    self.add(None, b, Op::Focus, label);
                }
            }
            if !editing && self.desk.conceal > 0. {
                self.hits.truncate(start);
            }
            if editing {
                self.hits.truncate(start);
                self.add(None, b, Op::Widget(Select(k)), names()[k]);
            }
        }
        if !editing {
            return;
        }
        if let Some((i, x, y)) = self.desk.preview {
            let mut item = self.desk.layout.items[i];
            item.x = x;
            item.y = y;
            let target = grid.place(&[item])[0].1;
            self.canvas.alpha(target, WINDOW_RADIUS, t.accent, 226);
            self.canvas
                .center(target, names()[item.kind], 16., t.on_accent(), true);
        }
        let width = (w - 20.).min(392.);
        let bar = r((w - width) / 2., h - 70., width, 60.);
        self.frosted(bar, WINDOW_RADIUS, t);
        let selected = self.desk.selected.is_some();
        let actions = if selected {
            vec![
                (Choose, tr!("＋ 추가", "＋ Add")),
                (Size, tr!("크기", "Size")),
                (Remove, tr!("삭제", "Delete")),
                (Done, tr!("완료", "Done")),
            ]
        } else {
            vec![
                (Choose, tr!("＋ 위젯 추가", "＋ Add widget")),
                (Visibility, self.desk.visibility_label()),
                (Done, tr!("완료", "Done")),
            ]
        };
        let step = (width - 10.) / actions.len() as f32;
        for (i, (action, name)) in actions.into_iter().enumerate() {
            self.desk_button(
                r(bar.x + 8. + step * i as f32, bar.y + 8., step - 6., 44.),
                action,
                name,
                action == Done,
                t,
            );
        }
        if self.desk.failed {
            self.canvas.center(
                r(0., h - 99., w, 24.),
                tr!("배치 저장 실패", "Layout not saved"),
                13.,
                WHITE,
                true,
            );
        }
        if self.desk.picker {
            self.hits.clear();
            self.add(None, r(0., 0., w, h), Op::Widget(Choose), "");
            self.canvas.alpha(r(0., 0., w, h), 0., 0x081627, 100);
            let width = (w - 22.).min(438.);
            let panel = r((w - width) / 2., (h - 346.) / 2., width, 346.);
            self.frosted(panel, WINDOW_RADIUS, t);
            self.canvas.text(
                r(panel.x + 20., panel.y + 7., width - 80., 51.),
                tr!("위젯 추가", "Add widget"),
                18.,
                t.ink,
                true,
            );
            self.desk_button(
                r(panel.right() - 54., panel.y + 9., 42., 42.),
                Choose,
                "×",
                false,
                t,
            );
            let col = (width - 22.) / 2.;
            for (k, name) in names().into_iter().enumerate() {
                let a = r(
                    panel.x + 14. + (k % 2) as f32 * col,
                    panel.y + 62. + (k / 2) as f32 * 68.,
                    col - 6.,
                    60.,
                );
                let on = self.desk.index(k).is_some();
                self.canvas
                    .alpha(a, 15., if on { t.selected } else { t.bg }, 215);
                if k == 0 {
                    self.canvas.dial(a.x + 23., a.y + 30., self.minutes, 27., t);
                } else {
                    self.canvas.icon(ICONS[k], a.x + 23., a.y + 30., 27.);
                }
                self.canvas
                    .title_line(r(a.x + 43., a.y, a.w - 45., 60.), name, 12., t.ink, true);
                if on {
                    self.canvas.circle(a.right() - 10., a.y + 10., 3., t.accent);
                }
                self.add(None, a, Op::Widget(Add(k)), name);
            }
        }
    }

    fn month_widget(&mut self, b: Rect, t: Theme) {
        let (year, month, today, weekday) = self.calendar;
        let first = (weekday + 7 - (today.max(1) as usize - 1) % 7) % 7;
        let cw = (b.w - 16.) / 7.;
        let rh = (b.h - 32.) / 7.;
        let size = (rh * 0.72).clamp(10., 14.);
        self.canvas.center(
            r(b.x, b.y + 2., b.w, 26.),
            &tr_fmt!("{year}년 {month}월", "{year} / {month}"),
            14.,
            t.ink,
            true,
        );
        self.add(None, b, Op::Calendar, tr!("달력 열기", "Open calendar"));
        for (i, name) in [
            tr!("일", "Su"),
            tr!("월", "Mo"),
            tr!("화", "Tu"),
            tr!("수", "We"),
            tr!("목", "Th"),
            tr!("금", "Fr"),
            tr!("토", "Sa"),
        ]
        .into_iter()
        .enumerate()
        {
            self.canvas.center(
                r(b.x + 8. + i as f32 * cw, b.y + 27., cw, rh),
                name,
                size,
                t.muted,
                false,
            );
        }
        for day in 1..=widgets::days(year, month) {
            let n = first + day as usize - 1;
            let cell = r(
                b.x + 8. + (n % 7) as f32 * cw,
                b.y + 27. + (1 + n / 7) as f32 * rh,
                cw,
                rh,
            );
            let current = day == i32::from(today);
            let cx = cell.x + cw / 2.;
            if current {
                self.canvas.circle(
                    cx,
                    cell.y + rh / 2.,
                    (rh.min(cw) * 0.5).min(16.),
                    t.selected,
                );
            }
            let date = format!("{year}-{month:02}-{day:02}");
            let post = self.posts.iter().position(|p| p.date == date);
            if let Some(i) = post {
                self.canvas.circle(cx, cell.bottom() - 0.5, 1.8, t.accent);
                self.add(
                    None,
                    cell,
                    Op::Result(i),
                    tr!("작성한 글 열기", "Open posts"),
                );
            }
            self.canvas.center(
                cell,
                &day.to_string(),
                size,
                if post.is_some() { t.accent } else { t.ink },
                post.is_some() || current,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_clock_and_visibility() {
        let mut os = Desktop::new("/", &[], true);
        os.desk.layout =
            Layout::parse(r#"{"items":[{"kind":0,"x":100,"y":0,"size":0}],"analog":true}"#)
                .unwrap();
        assert!(!os.desk.layout.hidden && !os.desk.layout.split_clock);
        os.desk_action(Clock);
        assert!(os.desk.layout.split_clock && !os.desk.layout.analog);
        os.desk_action(Visibility);
        assert!(os.desk.tick(100., true));
        assert_eq!(os.desk.conceal, 0.5);
        os.desk_action(Visibility);
        assert!(!os.desk.tick(1., false));
        assert_eq!(os.desk.conceal, 0.);
    }

    #[test]
    fn tap_to_place_vertical_widget() {
        let mut os = Desktop::new("/", &[], true);
        os.resize(1024., 768., 1.);
        os.desk_action(Edit);
        os.desk_action(Select(0));
        os.desk_action(Place(0, 0));
        for _ in 0..3 {
            os.desk_action(Size);
        }
        let (grid, cells) = os.grid();
        assert_eq!(grid.span(os.desk.layout.items[0]), (1, 2));
        assert_eq!(cells[0].1.x, grid.x + 6.);
        assert_eq!(cells[0].1.y, grid.y + 6.);
    }

    #[test]
    fn grid_keeps_every_widget_clear_of_dock_and_neighbors() {
        for (w, h) in [
            (300., 440.),
            (375., 667.),
            (820., 1180.),
            (1440., 900.),
            (2560., 1440.),
        ] {
            for icons in [true, false] {
                for size in 0..4 {
                    let items = (0..names().len())
                        .map(|kind| Item {
                            size,
                            ..Item::new(kind)
                        })
                        .collect::<Vec<_>>();
                    let cells = Grid::new(w, h, icons, true).place(&items);
                    assert_eq!(cells.len(), items.len());
                    for (i, (p, b)) in cells.iter().enumerate() {
                        assert!(b.x >= 0. && b.y >= 56. && b.bottom() <= h - 76. && b.right() <= w);
                        assert!(
                            !cells[..i]
                                .iter()
                                .any(|(page, a)| p == page && overlaps(*a, *b))
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn drag_to_empty_cell_keeps_neighbors_and_reload_preserves_selection_order() {
        let mut os = Desktop::new("/", &[], true);
        os.resize(1440., 900., 1.);
        os.frame(0.);
        os.desk_action(Edit);
        os.frame(20.);
        let cells = os.grid().1;
        let clock = cells[0].1;
        os.pointer(0, clock.x + 30., clock.y + 30.);
        os.pointer(1, 45., 45.);
        os.pointer(2, 45., 45.);
        assert_eq!(os.grid().1[1], cells[1]);
        assert!(os.grid().1[0].1.x < 20.);
        os.desk_action(Size);
        assert!(os.grid().1[0].1.w > clock.w);
        let saved = serde_json::to_string(&os.desk.layout).unwrap();
        assert_eq!(Layout::parse(&saved).unwrap().items[0].size, 1);
        os.desk_action(Remove);
        assert_eq!(os.desk.index(0), None);
        os.desk_action(Add(0));
        os.desk_action(Add(0));
        assert_eq!(os.desk.layout.items.len(), 2);
    }

    #[test]
    fn invalid_widgets_and_duplicates_are_ignored() {
        let mut layout = Layout::default();
        for bad in [
            Item::new(0),
            Item::new(names().len()),
            Item {
                x: 101,
                ..Item::new(2)
            },
            Item {
                size: 4,
                ..Item::new(2)
            },
        ] {
            layout.items.push(bad);
            assert!(Layout::parse(&serde_json::to_string(&layout).unwrap()).is_none());
            layout.items.pop();
        }
    }

    #[test]
    fn idle_meter_stops_after_reporting_zero() {
        let mut os = Desktop::new("/", &[], true);
        os.menu = 0;
        os.dirty = false;
        os.desk.monitor = true;
        os.monitor.frames = 30;
        assert!(os.widget_sample(1000.));
        assert_eq!(os.monitor.fps, 30);
        os.monitor.frame();
        os.dirty = false;
        assert!(os.widget_sample(2000.));
        assert_eq!(os.monitor.fps, 0);
        os.monitor.frame();
        assert!(!os.widget_sample(3000.));
    }
}
