//! Workspace navigation and window transfers share the window manager's layout.
use super::*;
use Action::*;
use design::*;

pub(super) const MENU: u8 = 8;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Toggle,
    Close,
    Visit(usize),
    Rename(usize),
    Select(usize),
    Focus(usize),
}
#[derive(Default)]
pub(super) struct Overview {
    pub names: [String; 3],
    pub previous: u8,
    pub editing: Option<usize>,
    input: String,
    selected: Option<usize>,
    origin: Option<(usize, f32, f32)>,
    dragging: bool,
    wallpaper: Option<tiny_skia::Pixmap>,
}
pub(super) fn clean(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(16)
        .collect()
}
impl Overview {
    pub fn name(&self, i: usize) -> String {
        if self.names[i].is_empty() {
            tr_fmt!("작업 공간 {}", "Space {}", i + 1)
        } else {
            self.names[i].clone()
        }
    }
    pub fn label(&self, a: Action, fallback: &str) -> String {
        match a {
            Visit(i) => tr_fmt!("{} 전환", "Switch to {}", self.name(i)),
            Rename(i) if self.editing == Some(i) => tr!("이름 저장", "Save name").into(),
            Rename(i) => tr_fmt!("{} 이름 변경", "Rename {}", self.name(i)),
            Select(i) => tr_fmt!("{} 이동 선택", "Choose where to move {}", app_names()[i]),
            Focus(i) => tr_fmt!("{} 창으로 이동", "Go to {}", app_names()[i]),
            _ => fallback.into(),
        }
    }
    fn moving(&self) -> Option<usize> {
        if self.dragging {
            self.origin.map(|v| v.0)
        } else {
            self.selected
        }
    }
}
struct Layout {
    wide: bool,
    area: Rect,
    cards: [Rect; 3],
}
impl Layout {
    fn new(wm: &Manager) -> Self {
        let (w, h) = (wm.w, wm.h);
        let wide = w >= 760. && w >= h * 0.9;
        let width = (w - 28.).min(if wide { 1160. } else { 574. });
        let max_apps = (0..3)
            .map(|n| {
                wm.windows
                    .iter()
                    .filter(|win| win.state != State::Closed && win.space == n)
                    .count()
            })
            .max()
            .unwrap();
        let rows = max_apps.max(1).div_ceil(3);
        let height = (h - 92.).min(if wide {
            150. + (width / 3. * 0.56).max(143.) + rows as f32 * 72.
        } else {
            780.
        });
        let area = r((w - width) / 2., (h - 76. - height) / 2., width, height);
        let gap = if wide { 16. } else { 9. };
        let top = if height >= 400. { 78. } else { 54. };
        let cards = std::array::from_fn(|i| {
            if wide {
                let cw = (width - 2. * gap) / 3.;
                r(
                    area.x + i as f32 * (cw + gap),
                    area.y + top,
                    cw,
                    height - top,
                )
            } else {
                let ch = (height - top - 2. * gap) / 3.;
                r(area.x, area.y + top + i as f32 * (ch + gap), width, ch)
            }
        });
        Self { wide, area, cards }
    }
    fn at(&self, x: f32, y: f32) -> Option<usize> {
        self.cards.iter().position(|b| b.has(x, y))
    }
}

#[wasm_bindgen]
impl Desktop {
    pub fn swipe_desktop(&mut self, dx: f32, dy: f32) {
        if self.lock.active || self.menu != 0 {
            return;
        }
        if dx.abs() > 65. && dx.abs() > dy.abs() * 1.4 {
            self.switch_space((self.wm.space + if dx < 0. { 1 } else { 2 }) % 3);
            self.invalidate();
        } else if dy < -68. && dy.abs() > dx.abs() * 1.4 {
            self.overview_action(overview::Action::Toggle);
        }
    }
}
impl Desktop {
    pub(super) fn switch_space(&mut self, n: usize) {
        if n != self.wm.space {
            self.motion.slide = if !self.wm.motion {
                0.
            } else if n == (self.wm.space + 1) % 3 {
                1.
            } else {
                -1.
            };
            self.wm.switch(n);
        }
    }
    pub(super) fn overview_action(&mut self, action: Action) {
        self.invalidate();
        match action {
            Toggle if self.menu != MENU => {
                self.wm.end(true);
                self.overview = Overview {
                    names: std::mem::take(&mut self.overview.names),
                    previous: if self.menu == 5 { self.menu } else { 0 },
                    ..Default::default()
                };
                if !(1..=3).contains(&self.wallpaper) {
                    let mut image = tiny_skia::Pixmap::new(420, 245).unwrap();
                    wallpaper::paint(&mut image, self.wallpaper);
                    self.overview.wallpaper = Some(image);
                }
                self.menu = MENU;
            }
            Toggle | Close => self.menu = self.overview.previous,
            Rename(i) => {
                let o = &mut self.overview;
                o.selected = None;
                if o.editing == Some(i) {
                    o.names[i] = clean(&o.input);
                    o.editing = None;
                } else {
                    o.input = o.names[i].clone();
                    o.editing = Some(i);
                }
            }
            Select(i) if self.overview.selected != Some(i) => {
                self.overview.editing = None;
                self.overview.selected = Some(i);
            }
            Focus(i) | Select(i) => {
                self.switch_space(self.wm.windows[i].space);
                self.wm.show(i);
                self.menu = 0;
            }
            Visit(n) => {
                if let Some(id) = self.overview.selected.take() {
                    self.wm.transfer(id, n);
                } else {
                    self.switch_space(n);
                    self.menu = 0;
                }
            }
        }
    }
    pub(super) fn overview_key(&mut self, key: &str) -> bool {
        if let Some(i) = self.overview.editing {
            match key {
                "Enter" => self.overview_action(Rename(i)),
                "Escape" => self.overview.editing = None,
                "Backspace" => {
                    self.overview.input.pop();
                }
                _ if key.chars().count() == 1 => {
                    if self.overview.input.chars().count() < 16 {
                        self.overview.input.push_str(key);
                    }
                }
                _ => return false,
            }
        } else {
            match key {
                "Escape" => {
                    if self.overview.selected.take().is_none() {
                        self.overview_action(Close)
                    }
                }
                "1" | "2" | "3" => self.overview_action(Visit((key.as_bytes()[0] - b'1') as usize)),
                "Enter" => {
                    if let Some(i) = self.overview.selected {
                        self.overview_action(Focus(i))
                    } else {
                        self.overview_action(Visit(self.wm.space))
                    }
                }
                "ArrowLeft" | "ArrowRight" => self.overview_action(Visit(
                    (self.wm.space + if key == "ArrowLeft" { 2 } else { 1 }) % 3,
                )),
                _ => return false,
            }
        }
        self.invalidate();
        true
    }
    pub(super) fn overview_pointer(&mut self, phase: u8, op: Option<Op>, x: f32, y: f32) -> bool {
        let o = &mut self.overview;
        match phase {
            0 => {
                o.dragging = false;
                o.origin = match op {
                    Some(Op::Overview(Select(i) | Focus(i))) => Some((i, x, y)),
                    _ => None,
                };
            }
            1 => {
                if let Some((_, sx, sy)) = o.origin
                    && (o.dragging || (x - sx).abs() + (y - sy).abs() > 7.)
                {
                    o.dragging = true;
                    self.invalidate();
                    return true;
                }
            }
            2 | 3 => {
                let origin = o.origin.take();
                if std::mem::take(&mut o.dragging) {
                    if phase == 2
                        && let Some((i, _, _)) = origin
                        && let Some(n) = Layout::new(&self.wm).at(x, y)
                    {
                        self.wm.transfer(i, n);
                    }
                    o.selected = None;
                    self.pressed = None;
                    self.invalidate();
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    pub(super) fn draw_overview(&mut self, t: Theme) {
        let (w, h) = (self.wm.w, self.wm.h);
        let layout = Layout::new(&self.wm);
        let a = layout.area;
        self.canvas.alpha(r(0., 0., w, h), 0., 0x0d203c, 97);
        let moving = self.overview.moving();
        let message = if self.overview.editing.is_some() {
            tr!("이름을 입력하고 저장하세요", "Enter a name and save.").into()
        } else if let Some(id) = moving {
            tr_fmt!(
                "{} · 옮길 공간 선택",
                "{} · Choose a destination",
                app_names()[id]
            )
        } else if layout.wide {
            tr!(
                "창을 끌어 옮기거나 앱을 선택한 뒤 목적지를 누르세요",
                "Drag a window or select an app and its destination."
            )
            .into()
        } else {
            tr!(
                "앱 선택 후 옮길 공간을 누르세요",
                "Select an app and its destination."
            )
            .into()
        };
        self.canvas.text(
            r(a.x + 5., a.y, a.w - 66., 40.),
            tr!("작업 공간", "Spaces"),
            23.,
            WHITE,
            true,
        );
        if a.h >= 400. {
            self.canvas.title_line(
                r(a.x + 5., a.y + 38., a.w - 12., 28.),
                &message,
                13.,
                WHITE,
                false,
            );
        }
        let close = r(a.right() - 60., a.y + 3., 60., 36.);
        self.canvas.alpha(close, 13., WHITE, 49);
        self.canvas
            .center(close, tr!("닫기", "Close"), 13., WHITE, true);
        self.add(
            None,
            close,
            Op::Overview(Close),
            tr!("작업 공간 닫기", "Close workspaces"),
        );
        let pointer = self.motion.pointer;
        let hovered = pointer.and_then(|(x, y)| layout.at(x, y));
        for (space, b) in layout.cards.into_iter().enumerate() {
            let selected = self.wm.space == space;
            let dropping = hovered == Some(space)
                && moving.is_some_and(|id| self.wm.windows[id].space != space);
            if selected || dropping {
                self.canvas.alpha(
                    b.inset(-3.),
                    25.,
                    if dropping { 0x6df4d9 } else { WHITE },
                    if dropping { 185 } else { 98 },
                );
            }
            self.frosted(b, WINDOW_RADIUS, t);
            let small = b.h < 135.;
            let top = if small { 36. } else { 52. };
            let header = r(b.x + 9., b.y, b.w - 60., top);
            self.add(
                None,
                header,
                Op::Overview(Visit(space)),
                tr!("전환", "Switch"),
            );
            let cx = b.x + 27.;
            let cy = b.y + top / 2.;
            self.canvas
                .circle(cx, cy, 13., if selected { t.accent } else { t.bg });
            self.canvas.center(
                r(cx - 13., cy - 13., 26., 26.),
                &(space + 1).to_string(),
                13.,
                if selected { t.on_accent() } else { t.ink },
                true,
            );
            let editing = self.overview.editing == Some(space);
            let name = r(b.x + 48., cy - 16., b.w - 102., 32.);
            if editing {
                self.canvas.panel(name, 8., t.bg);
            }
            let title = if editing {
                format!(" {}│", self.overview.input)
            } else {
                self.overview.name(space)
            };
            self.canvas.title_line(name, &title, 15., t.ink, true);
            let edit = r(b.right() - 47., cy - 16., 39., 32.);
            self.canvas.alpha(edit, 10., t.bg, 160);
            if editing {
                self.canvas
                    .center(edit, tr!("저장", "Save"), 12., t.accent, true);
            } else {
                let x = edit.x + 19.;
                self.canvas.line(
                    &[
                        (x - 7., cy + 7.),
                        (x - 6., cy + 3.),
                        (x + 4., cy - 7.),
                        (x + 7., cy - 4.),
                        (x - 3., cy + 6.),
                        (x - 7., cy + 7.),
                    ],
                    1.5,
                    t.ink,
                );
            }
            self.add(
                None,
                edit,
                Op::Overview(Rename(space)),
                tr!("이름 변경", "Rename"),
            );
            let content = r(b.x + 10., b.y + top, b.w - 20., b.h - top - 9.);
            let apps: Vec<_> = self
                .wm
                .order
                .iter()
                .rev()
                .copied()
                .filter(|&i| {
                    self.wm.windows[i].space == space && self.wm.windows[i].state != State::Closed
                })
                .collect();
            self.space_contents(content, space, layout.wide, &apps, t);
        }
        if self.overview.dragging
            && let (Some(i), Some((x, y))) = (moving, pointer)
        {
            self.canvas
                .alpha(r(x - 29., y - 50., 58., 58.), 16., t.bg, 230);
            self.canvas.icon(i, x, y - 21., 43.);
        }
    }
}

impl Desktop {
    fn space_contents(&mut self, b: Rect, space: usize, wide: bool, apps: &[usize], t: Theme) {
        self.hits.push(Hit {
            win: None,
            area: b,
            op: Op::Overview(Visit(space)),
            name: "",
        });
        let draw_preview = if wide {
            b.h >= 180.
        } else {
            b.h >= 103. && b.w >= 395.
        };
        let mut grid = b;
        let mut wm = self.wm.clone();
        wm.switch(space);
        wm.tick(1.);
        if draw_preview {
            let preview = if wide {
                let rows = apps.len().max(1).div_ceil(3) as f32;
                let h = (b.h - 9. - rows * 67.).clamp((b.h * 0.42).min(b.w * 0.76), b.w * 0.76);
                grid.y += h + 9.;
                grid.h -= h + 9.;
                r(b.x, b.y, b.w, h)
            } else {
                let w = b.w * 0.43;
                grid.x += w + 6.;
                grid.w -= w + 6.;
                r(b.x, b.y, w, b.h)
            };
            let image = match self.wallpaper {
                1 => Some(&self.photos[0]),
                2 => Some(&self.photos[2]),
                3 => Some(&self.photos[1]),
                _ => self.overview.wallpaper.as_ref(),
            };
            if let Some(image) = image {
                widgets::cover(&mut self.canvas, image, preview, 14.);
            }
            self.canvas.alpha(
                preview,
                14.,
                0x0c2342,
                if apps.is_empty() { 104 } else { 38 },
            );
            let area = preview.inset(6.);
            for id in wm.order {
                if !wm.visible(id) {
                    continue;
                }
                let pos = wm.windows[id].pos;
                let tile = r(
                    area.x + (pos.x - wm.screen.x) * area.w / wm.screen.w,
                    area.y + (pos.y - wm.screen.y) * area.h / wm.screen.h,
                    pos.w * area.w / wm.screen.w,
                    pos.h * area.h / wm.screen.h,
                )
                .inset(1.);
                let op = Op::Overview(Focus(id));
                self.mini_window(tile, id, t);
                if self.overview.moving().is_none() {
                    self.add(None, tile, op, tr!("창으로 이동", "Go to window"));
                }
            }
            if !apps.iter().any(|&id| wm.visible(id)) {
                self.canvas.center(
                    preview,
                    if apps.is_empty() {
                        tr!("빈 작업 공간", "Empty workspace")
                    } else {
                        tr!("모두 최소화됨", "All windows minimized")
                    },
                    13.,
                    WHITE,
                    true,
                );
            }
        }
        if apps.is_empty() {
            let label = if self.overview.moving().is_some() {
                tr!("여기로 이동", "Move here")
            } else if draw_preview {
                tr!("공간 열기", "Open workspace")
            } else {
                tr!("빈 작업 공간", "Empty workspace")
            };
            self.canvas.alpha(grid, 13., t.bg, 96);
            self.canvas.center(grid, label, 13., t.muted, false);
            return;
        }
        let cols = if wide && grid.h >= apps.len().div_ceil(3) as f32 * 43. {
            3.min(apps.len())
        } else {
            5.min(apps.len())
        };
        let rows = apps.len().div_ceil(cols);
        let ch = (grid.h / rows as f32).min(84.);
        let cw = grid.w / cols as f32;
        for (j, &id) in apps.iter().enumerate() {
            let cell = r(
                grid.x + (j % cols) as f32 * cw,
                grid.y + (j / cols) as f32 * ch,
                cw,
                ch,
            )
            .inset(2.);
            let selected = self.overview.moving() == Some(id);
            let op = Op::Overview(Select(id));
            let hidden = self.wm.windows[id].state == State::Hidden;
            self.canvas.alpha(
                cell,
                11.,
                if selected { t.selected } else { t.bg },
                if selected || self.hot(op) { 235 } else { 115 },
            );
            if cell.w >= 140. && cell.h >= 46. {
                self.canvas
                    .icon(id, cell.x + 26., cell.y + cell.h / 2., 32.);
                self.canvas.title_line(
                    r(cell.x + 50., cell.y, cell.w - 58., cell.h),
                    app_names()[id],
                    13.,
                    t.ink,
                    true,
                );
                if hidden {
                    self.canvas
                        .circle(cell.right() - 12., cell.y + cell.h / 2., 3., t.muted);
                }
                self.add(None, cell, op, tr!("창 선택", "Select window"));
                continue;
            }
            let caption = cell.h >= 49. && cell.w >= 52.;
            let d = (cell.h - if caption { 23. } else { 6. })
                .min(cell.w - 6.)
                .min(36.);
            let x = cell.x + cell.w / 2.;
            let y = cell.y + cell.h / 2. - if caption { 9. } else { 0. };
            self.canvas.icon(id, x, y, d);
            if hidden {
                self.canvas.circle(x + d * 0.37, y + d * 0.37, 6., t.muted);
                self.canvas.line(
                    &[
                        (x + d * 0.37 - 3., y + d * 0.37),
                        (x + d * 0.37 + 3., y + d * 0.37),
                    ],
                    1.6,
                    t.bg,
                );
            }
            if caption {
                self.canvas.centered_title(
                    r(cell.x + 2., cell.bottom() - 21., cell.w - 4., 18.),
                    app_names()[id],
                    11.,
                    if hidden { t.muted } else { t.ink },
                    false,
                );
            }
            self.add(None, cell, op, tr!("창 선택", "Select window"));
        }
    }
}

impl Desktop {
    pub(super) fn mini_window(&mut self, b: Rect, id: usize, t: Theme) {
        let hot = self.hot(Op::Overview(Focus(id)));
        let c = &mut self.canvas;
        if hot {
            c.panel(b.inset(-1.5), 8., WHITE);
        }
        c.alpha(b, 7., if id == TERM { 0x121c33 } else { t.bg }, 237);
        if b.w < 72. || b.h < 52. {
            c.icon(
                id,
                b.x + b.w / 2.,
                b.y + b.h / 2.,
                (b.h.min(b.w) * 0.62).min(31.),
            );
            return;
        }
        let title = match id {
            READER if !self.notes.index => self.posts.get(self.selected).map(|p| p.title.as_str()),
            MUSIC => self.music.selected.map(|i| self.music.published_title(i)),
            GALLERY => self
                .gallery
                .album
                .map(|a| self.gallery.albums[a].title.as_str()),
            PROJECTS => self
                .projects
                .selected
                .map(|i| self.profile.projects()[i].title.as_str()),
            PROFILE => Some(self.profile.summary().0),
            _ => None,
        }
        .unwrap_or(app_names()[id]);
        c.icon(id, b.x + 13., b.y + 13., 15.);
        c.title_line(
            r(b.x + 25., b.y + 2., b.w - 31., 22.),
            title,
            10.5,
            if id == TERM { WHITE } else { t.ink },
            true,
        );
        let a = r(b.x + 7., b.y + 26., b.w - 14., b.h - 33.);
        let picture = match id {
            GALLERY => self
                .gallery
                .album
                .and_then(|i| {
                    self.gallery.albums[i]
                        .photos
                        .get(self.gallery.photo.unwrap_or_default())
                })
                .and_then(|p| p.preview()),
            PROJECTS => self
                .projects
                .selected
                .and_then(|i| self.profile.projects()[i].image.as_ref()),
            PROFILE => self.profile.summary().2,
            _ => None,
        };
        if let Some(image) = picture {
            widgets::cover(c, image, a, 5.);
        } else if id == GALLERY && self.gallery.album.is_none() && !self.gallery.albums.is_empty() {
            let count = self
                .gallery
                .albums
                .len()
                .min(if a.w >= 140. { 2 } else { 1 });
            let step = (a.w + 4.) / count as f32;
            for (i, album) in self.gallery.albums.iter().take(count).enumerate() {
                let tile = r(a.x + i as f32 * step, a.y, step - 4., a.h);
                if let Some(image) = album.photos.first().and_then(|photo| photo.preview()) {
                    widgets::cover(c, image, tile, 5.);
                } else {
                    c.title_line(tile, &album.title, 10., t.ink, true);
                }
            }
        } else if id == PREFS && a.w >= 100. && a.h >= 40. {
            let step = a.w / 4.;
            let row = (a.h / 3.).min(32.);
            for (i, &(_, top, base, _)) in PALETTES.iter().enumerate() {
                let swatch = r(
                    a.x + (i % 4) as f32 * step,
                    a.y + (i / 4) as f32 * row,
                    step,
                    row,
                )
                .inset(2.);
                if i == self.palette {
                    c.panel(swatch.inset(-1.5), 5., t.accent);
                }
                c.enamel(swatch, 4., top, base);
            }
        } else if id == PROJECTS && self.projects.selected.is_none() {
            for (i, item) in self
                .profile
                .projects()
                .iter()
                .take((a.h / 18.) as usize)
                .enumerate()
            {
                c.title_line(
                    r(a.x, a.y + i as f32 * 18., a.w, 18.),
                    &item.title,
                    11.,
                    t.ink,
                    true,
                );
            }
        } else if id == MONITOR && a.h >= 18. {
            let mut y = a.y;
            for (i, name) in app_names().iter().enumerate() {
                if let Some((_, bytes, _)) = self.kernel.info(i) {
                    c.title_line(
                        r(a.x, y, a.w, 17.),
                        &format!("{}   {} KiB", name, bytes / 1024),
                        10.,
                        t.ink,
                        true,
                    );
                    y += 17.;
                    if y + 17. > a.bottom() {
                        break;
                    }
                }
            }
        } else if id == TERM {
            c.title_line(
                r(a.x + 2., a.y, a.w - 4., 17.),
                &self.terminal.prompt(),
                10.,
                0x84ead1,
                false,
            );
        } else if id == MUSIC && a.h >= 38. {
            let d = a.h.min(a.w).min(84.);
            music::sleeve(
                c,
                r(a.x + (a.w - d) / 2., a.y + (a.h - d) / 2., d, d),
                self.music.selected.unwrap_or_default(),
            );
        } else if id == FILES
            && !self.filter
            && let Some(folder) = self.folder
        {
            let cols = (a.w / 31.).floor().max(1.) as usize;
            let rows = (a.h / 30.).floor().max(1.) as usize;
            for (j, op) in self.vfs.children(folder).take(cols * rows).enumerate() {
                let icon = if let Op::Pick(i) = op {
                    self.vfs.files[i].icon
                } else {
                    FILES
                };
                c.icon(
                    icon,
                    a.x + (j % cols) as f32 * 31. + 15.,
                    a.y + (j / cols) as f32 * 30. + 13.,
                    a.h.min(21.),
                );
            }
        } else if id == READER {
            let lines = (a.h / 17.) as usize;
            if self.notes.index {
                for (j, p) in self.posts.iter().filter(|p| p.dev).take(lines).enumerate() {
                    c.title_line(
                        r(a.x, a.y + 17. * j as f32, a.w, 17.),
                        &p.title,
                        10.,
                        t.muted,
                        false,
                    );
                }
            } else if let Some(p) = self.posts.get(self.selected) {
                for (j, block) in p
                    .blocks
                    .iter()
                    .filter(|b| !b.text.is_empty())
                    .take(lines)
                    .enumerate()
                {
                    c.title_line(
                        r(a.x, a.y + 17. * j as f32, a.w, 17.),
                        block.text.lines().next().unwrap_or_default(),
                        10.,
                        t.muted,
                        false,
                    );
                }
            }
        } else {
            c.icon(id, a.x + a.w / 2., a.y + a.h / 2., a.h.min(42.));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn workspace_gesture_thresholds_and_wrap() {
        let mut os = Desktop::new("/", &[], true);
        os.menu = 0;
        os.switch_space(2);
        os.swipe_desktop(-50., 0.);
        assert_eq!(os.wm.space, 2);
        os.swipe_desktop(-100., 0.);
        assert_eq!(os.wm.space, 0);
        os.swipe_desktop(100., 0.);
        assert_eq!(os.wm.space, 2);
        os.swipe_desktop(0., -100.);
        assert_eq!(os.menu, MENU);
    }

    use super::*;
    #[test]
    fn transfers_keep_guest_and_minimized_state() {
        let mut os = Desktop::new("/", &[], false);
        os.wm.size(1280., 800.);
        os.launch(FILES);
        os.launch(TERM);
        let pid = os.kernel.info(TERM).unwrap().0;
        os.terminal.line = "pending".into();
        os.overview_action(Toggle);
        os.overview_action(Select(TERM));
        os.overview_action(Visit(2));
        assert_eq!(os.wm.space, 1);
        assert_eq!(os.wm.front, FILES);
        assert!(!os.wm.visible(TERM));
        assert_eq!(os.wm.windows[TERM].space, 2);
        os.overview_action(Focus(TERM));
        assert!(os.wm.visible(TERM));
        assert_eq!(os.terminal.line, "pending");
        assert_eq!(os.kernel.info(TERM).unwrap().0, pid);
        os.wm.hide(TERM, false);
        os.wm.transfer(TERM, 0);
        assert_eq!(os.wm.windows[TERM].state, State::Hidden);
        os.wm.transfer(READER, 0);
        assert_eq!(os.wm.windows[READER].state, State::Closed);
    }
    #[test]
    fn rename_cancel_and_restore() {
        let mut os = Desktop::new("/", &[], true);
        os.wm.size(800., 600.);
        os.key("W", true);
        os.overview_action(Rename(1));
        assert!(os.accepts_text());
        for key in ["개", "발", "Enter"] {
            os.key(key, false);
        }
        os.overview_action(Rename(1));
        os.key("Backspace", false);
        os.key("Escape", false);
        assert_eq!(os.overview.names[1], "개발");
        assert!(!os.accepts_text());
        os.store_session();
        let mut fresh = Desktop::new("/", &[], true);
        assert!(fresh.restore_session(&os.saved_session, true));
        assert_eq!(fresh.overview.name(1), "개발");
        assert_eq!(fresh.menu, 5);
        assert_eq!(clean("   a\nb  "), "ab");
    }
    #[test]
    fn card_geometry_and_drag_cancel() {
        let mut os = Desktop::new("/", &[], true);
        os.launch(FILES);
        os.overview_action(Toggle);
        for (w, h) in [(300., 440.), (375., 660.), (768., 1024.), (1366., 768.)] {
            os.wm.size(w, h);
            let layout = Layout::new(&os.wm);
            for (id, b) in layout.cards.iter().enumerate() {
                assert!(b.x >= 0. && b.y >= 0. && b.right() <= w && b.bottom() <= h - 76.);
                assert_eq!(layout.at(b.x + 10., b.y + 10.), Some(id));
            }
            let dst = layout.cards[0];
            os.overview_pointer(0, Some(Op::Overview(Select(FILES))), 200., 300.);
            os.overview_pointer(1, None, dst.x, dst.y);
            os.overview_pointer(3, None, dst.x, dst.y);
            assert_eq!(os.wm.windows[FILES].space, 1);
        }
    }
}
