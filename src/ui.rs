use super::*;
use design::*;
fn stroke(c: &mut Canvas, x: f32, y: f32, points: &[(f32, f32)], col: u32) {
    c.line(
        &points
            .iter()
            .map(|(a, b)| (x + a, y + b))
            .collect::<Vec<_>>(),
        1.7,
        col,
    )
}
fn bookmark(c: &mut Canvas, x: f32, y: f32, m: u32, active: bool) {
    if active {
        c.panel(r(x - 5., y - 7., 10., 11.), 1., m);
    }
    stroke(
        c,
        x,
        y,
        &[
            (-5., 7.),
            (-5., -7.),
            (5., -7.),
            (5., 7.),
            (0., 3.),
            (-5., 7.),
        ],
        m,
    );
}
fn chevron(c: &mut Canvas, x: f32, y: f32, n: f32, col: u32) {
    stroke(c, x, y, &[(-2. * n, -5.), (3. * n, 0.), (-2. * n, 5.)], col);
}
impl Desktop {
    pub(super) fn add(&mut self, win: Option<usize>, a: Rect, op: Op, name: &'static str) {
        self.hits.push(Hit {
            area: a,
            op,
            win,
            name,
        });
    }
    pub(super) fn hot(&self, op: Op) -> bool {
        self.hover == Some(op) || self.focus == Some(op)
    }
    pub(super) fn draw(&mut self) {
        self.hits.clear();
        self.controls.clear();
        let (w, h) = (self.wm.w, self.wm.h);
        if let Some(g) = &mut self.canvas.gpu {
            g.begin(self.canvas.scale);
            self.gpu_layer(N + 1, r(0., 0., w, h));
        }
        if self.boot {
            let c = &mut self.canvas;
            c.panel(r(0., 0., w, h), 0., 0x408fba);
            c.icon(14, w / 2., h / 2. - 19., 62.);
            c.center(r(0., h / 2. + 29., w, 32.), "갈피 OS", 21., WHITE, true);
            return;
        }
        self.canvas.clear();
        if self.wallpaper != 0 {
            self.canvas.alpha(
                r(0., 0., w, h),
                0.,
                0x070e2b,
                if self.dark { 145 } else { 80 },
            );
        }
        self.canvas.day = self.calendar.2;
        let mut t = Theme::new(self.dark);
        let accent = ACCENTS[self.accent];
        t.selected = graphics::mix(t.bg, accent, 0.27);
        t.accent = graphics::mix(accent, t.ink, 0.34);
        if self.palette > 0 {
            let tint = PALETTES[self.palette].2;
            t.bg = graphics::mix(t.bg, tint, 0.29);
            t.head = graphics::mix(t.head, tint, 0.42);
        }
        self.reset_scene(t);
        if self.lock.active {
            self.scene.panel = None;
            self.draw_lock();
            self.refresh_controls();
            return;
        }
        if self.menu == overview::MENU {
            self.shell(t);
            self.refresh_controls();
            return;
        }
        self.desk_widgets(t);
        if self.menu == desk::EDIT {
            self.refresh_controls();
            return;
        }
        if self.shortcuts {
            self.desktop_icons();
        }
        for i in self.wm.order {
            if self.wm.windows[i].pos.w <= 0. {
                continue;
            }
            let phase = self.reveal[i];
            let progress = phase * phase * (3. - 2. * phase);
            if self.canvas.gpu.is_some() && progress > 0. {
                self.gpu_layer(i, self.wm.windows[i].pos.inset(-32.));
                let start = self.hits.len();
                self.window(i, t);
                if progress < 1. {
                    self.hits.truncate(start);
                }
            } else if progress == 1. {
                self.window(i, t);
            } else if progress > 0. {
                // Composite the whole window so text and controls scale together.
                let start = self.hits.len();
                self.canvas.begin_layer();
                self.window(i, t);
                self.retain_layer(i, self.wm.windows[i].pos, start);
            }
        }
        if self.wm.split() && (0..N).all(|i| !self.wm.visible(i) || self.reveal[i] == 1.) {
            for (idx, divider) in self.wm.dividers().into_iter().enumerate() {
                let Some(div) = divider else {
                    continue;
                };
                let g = div.area;
                let op = Op::Split(idx, div.vertical);
                self.gpu_layer(N + 4 + idx, g);
                let touch = if div.vertical {
                    r(g.x - 4., g.y, g.w + 8., g.h)
                } else {
                    r(g.x, g.y - 4., g.w, g.h + 8.)
                };
                self.add(Some(self.wm.front), touch, op, "");
                let active = self.hot(op) || self.pressed == Some(op);
                let length = if active { 64. } else { 40. };
                let bar = if div.vertical {
                    r(g.x + 5., g.y + (g.h - length) * 0.5, 4., length)
                } else {
                    r(g.x + (g.w - length) * 0.5, g.y + 5., length, 4.)
                };
                self.canvas
                    .alpha(bar, 2., WHITE, if active { 255 } else { 142 });
            }
        }
        if let Some((source, target)) = self.wm.swap_preview() {
            let area = self.wm.windows[target].pos;
            self.gpu_layer(N * 2 + 4, area);
            let frame = area.inset(3.);
            let accent = ACCENTS[self.accent];
            let c = &mut self.canvas;
            c.alpha(frame, WINDOW_RADIUS, accent, 52);
            for (dx, dy) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)] {
                let x = if dx < 0. { frame.x } else { frame.right() };
                let y = if dy < 0. { frame.y } else { frame.bottom() };
                c.line(
                    &[
                        (x - dx * 32., y),
                        (x - dx * 12., y),
                        (x - dx * 5., y - dy * 3.),
                        (x, y - dy * 12.),
                        (x, y - dy * 32.),
                    ],
                    3.,
                    WHITE,
                );
            }
            let x = area.x + area.w * 0.5;
            let y = area.y + area.h * 0.5;
            c.alpha(r(x - 98., y - 25., 196., 50.), 20., 0x10243c, 235);
            c.icon(source, x - 72., y, 30.);
            c.icon(target, x + 72., y, 30.);
            c.center(
                r(x - 53., y - 20., 106., 40.),
                "위치 맞바꾸기",
                13.,
                WHITE,
                true,
            );
        }
        self.shell(t);
        self.scene.base_hits = self.hits.len();
        self.panel_hits();
        self.refresh_controls();
    }
    pub(super) fn refresh_controls(&mut self) {
        self.controls.clear();
        let menu = self.menu;
        for b in &self.hits {
            let a = b.area;
            if b.name.is_empty() || (menu != 0 && b.win.is_some()) {
                continue;
            }
            if self.at(a.x + a.w / 2., a.y + a.h / 2.).map(|h| h.op) != Some(b.op) {
                continue;
            }
            self.controls.push(*b);
            if self.focus == Some(b.op) {
                self.canvas.alpha(a, 7., 0x498fff, 54);
                self.canvas
                    .panel(r(a.x + 3., a.bottom() - 3., a.w - 6., 2.), 1., 0x58a3fb);
            }
        }
    }
    fn window(&mut self, i: usize, t: Theme) {
        let a = self.wm.windows[i].pos;
        let active = self.wm.front == i;
        let x = a.x;
        let y = a.y;
        let width = a.w;
        self.add(Some(i), a, Op::Body, "");
        let header = r(x, y, width, 50.);
        self.add(Some(i), header, Op::Move, "");
        let frame = r(x, y + 46., width, a.h - 46.);
        if active {
            self.canvas.shadow(frame, WINDOW_RADIUS);
        }
        let overlap = self.wm.order.iter().take_while(|&&j| j != i).any(|&j| {
            let b = self.wm.windows[j].pos;
            self.wm.visible(j)
                && header.y < b.bottom()
                && header.bottom() > b.y
                && header.x < b.right()
                && header.right() > b.x
        });
        let c = &mut self.canvas;
        if overlap {
            c.glass(r(x, y + 4., width, 40.), 17., 0x274860, 209);
        }
        c.glass(
            frame,
            WINDOW_RADIUS,
            t.head,
            if self.dark { 188 } else { 138 },
        );

        if i == FILES || i == READER {
            c.alpha(
                frame,
                WINDOW_RADIUS,
                t.bg,
                if i == READER { 160 } else { 74 },
            );
        }
        c.icon(i, x + 28., y + 26., 22.);
        let title = if i == READER && !self.notes.index {
            self.posts
                .get(self.selected)
                .and_then(|p| p.path.rsplit('/').next())
                .unwrap_or(APPS[i])
        } else {
            APPS[i]
        };
        c.text(
            r(x + 46., y + 2., width - 180., 48.),
            title,
            14.,
            WHITE,
            false,
        );
        for (index, (op, name)) in [
            (
                Op::Close,
                [
                    "파일 닫기",
                    "개발 노트 닫기",
                    "터미널 닫기",
                    "작업 관리자 닫기",
                    "설정 닫기",
                    "갤러리 닫기",
                    "음악 큐레이션 닫기",
                    "프로필 닫기",
                    "포트폴리오 닫기",
                ],
            ),
            (
                Op::Max,
                [
                    "파일 최대화",
                    "개발 노트 최대화",
                    "터미널 최대화",
                    "작업 관리자 최대화",
                    "설정 최대화",
                    "갤러리 최대화",
                    "음악 큐레이션 최대화",
                    "프로필 최대화",
                    "포트폴리오 최대화",
                ],
            ),
            (
                Op::Min,
                [
                    "파일 최소화",
                    "개발 노트 최소화",
                    "터미널 최소화",
                    "작업 관리자 최소화",
                    "설정 최소화",
                    "갤러리 최소화",
                    "음악 큐레이션 최소화",
                    "프로필 최소화",
                    "포트폴리오 최소화",
                ],
            ),
        ]
        .iter()
        .enumerate()
        {
            if self.wm.mobile && *op == Op::Max {
                continue;
            }
            let cx = a.right()
                - 21.
                - if self.wm.mobile && index == 2 {
                    42.
                } else {
                    index as f32 * 42.
                };
            let cy = y + 25.;
            self.add(Some(i), r(cx - 20., cy - 20., 40., 40.), *op, name[i]);
            let hot = self.hot(*op) && active;
            let fg = if hot && *op != Op::Close {
                t.ink
            } else {
                WHITE
            };
            let c = &mut self.canvas;
            if hot {
                c.circle(
                    cx,
                    cy,
                    12.,
                    if hot && *op == Op::Close {
                        0xda4857
                    } else {
                        t.hover
                    },
                );
            }
            match op {
                Op::Min => stroke(c, cx, cy, &[(-4., 3.), (4., 3.)], fg),
                Op::Max => {
                    for dx in [-1., 1.] {
                        for dy in [-1., 1.] {
                            stroke(
                                c,
                                cx,
                                cy,
                                &[(dx * 2., dy * 6.), (dx * 6., dy * 6.), (dx * 6., dy * 2.)],
                                fg,
                            );
                            stroke(c, cx, cy, &[(dx * 2., dy * 2.), (dx * 6., dy * 6.)], fg);
                        }
                    }
                }
                _ => {
                    stroke(c, cx, cy, &[(-3.5, -3.5), (3.5, 3.5)], fg);
                    stroke(c, cx, cy, &[(-3.5, 3.5), (3.5, -3.5)], fg);
                }
            }
        }
        if self.kernel.failed[i] {
            self.canvas.center(
                a,
                "앱 실행 오류 · 작업 관리자에서 다시 실행",
                14.,
                t.ink,
                true,
            );
        } else {
            match i {
                FILES => self.files(a, t),
                READER => self.article(a, t),
                TERM => self.console(a),
                GALLERY => self.gallery_window(a, t),
                MUSIC => self.music_window(a, t),
                PROFILE => self.profile_window(a, t),
                PROJECTS => self.projects_window(a, t),
                _ => self.settings_window(i, frame, t),
            }
        }
        if !self.wm.tiled && !self.wm.mobile && !self.wm.windows[i].max {
            let u = a.right();
            let v = a.bottom();
            for (rect, side) in [
                (r(x - 3., y + 7., 8., a.h - 14.), LEFT),
                (r(u - 5., y + 7., 8., a.h - 14.), RIGHT),
                (r(x + 7., y - 3., width - 14., 8.), TOP),
                (r(x + 7., v - 5., width - 14., 8.), BOTTOM),
                (r(x - 2., y - 2., 14., 14.), LEFT | TOP),
                (r(u - 12., y - 2., 14., 14.), RIGHT | TOP),
                (r(x - 2., v - 12., 14., 14.), LEFT | BOTTOM),
                (r(u - 15., v - 15., 17., 17.), RIGHT | BOTTOM),
            ] {
                self.add(Some(i), rect, Op::Size(side), "");
            }
        }
    }
    fn files(&mut self, a: Rect, t: Theme) {
        let side = if a.w >= 610. {
            (a.w * 0.215).min(202.)
        } else {
            0.
        };
        let x = a.x + side;
        let w = a.w - side;
        let y = a.y + 45.;
        let compact = side == 0.;
        let label = if self.filter {
            "책갈피".to_owned()
        } else if let Some(idx) = self.folder {
            if idx == 0 {
                "홈".to_owned()
            } else {
                format!(
                    "홈   /   {}",
                    self.vfs.folders[idx]
                        .trim_end_matches('/')
                        .replace('/', "   /   ")
                )
            }
        } else {
            "모든 파일".to_owned()
        };
        let c = &mut self.canvas;
        if !compact {
            c.alpha(r(x, a.y, 1., a.h), 0., t.ink, 20);
            c.text(
                r(a.x + 19., y + 3., side - 30., 31.),
                "빠른 접근",
                12.,
                t.muted,
                true,
            );
            for (i, (op, name, active)) in [
                (Op::Home, "홈 폴더", self.folder == Some(0) && !self.filter),
                (
                    Op::Documents,
                    "모든 파일",
                    self.folder.is_none() && !self.filter,
                ),
                (Op::Filter, "책갈피", self.filter),
            ]
            .into_iter()
            .enumerate()
            {
                let row = r(a.x + 10., y + 39. + i as f32 * 39., side - 20., 35.);
                self.add(
                    Some(FILES),
                    row,
                    op,
                    if i == 2 { "책갈피 필터" } else { name },
                );
                let hot = self.hot(op);
                let c = &mut self.canvas;
                if active {
                    c.panel(row, 8., 0x178db8);
                } else if hot {
                    c.alpha(row, 8., t.ink, 17);
                }
                let color = if active { WHITE } else { t.ink };
                let cx = row.x + 19.;
                let cy = row.y + 17.;
                match i {
                    0 => stroke(
                        c,
                        cx,
                        cy,
                        &[
                            (-7., -1.),
                            (0., -7.),
                            (7., -1.),
                            (5., -2.),
                            (5., 6.),
                            (-5., 6.),
                            (-5., -2.),
                        ],
                        color,
                    ),
                    1 => {
                        stroke(
                            c,
                            cx,
                            cy,
                            &[
                                (-5., -7.),
                                (2., -7.),
                                (5., -4.),
                                (5., 7.),
                                (-5., 7.),
                                (-5., -7.),
                            ],
                            color,
                        );
                        stroke(c, cx, cy, &[(-2., 1.), (2., 1.)], color);
                    }
                    _ => bookmark(c, cx, cy, color, false),
                }
                c.text(
                    r(row.x + 38., row.y, row.w - 46., row.h),
                    name,
                    14.,
                    color,
                    active,
                );
            }
            if a.h > 325. {
                let group_y = y + 174.;
                self.canvas
                    .alpha(r(a.x + 16., group_y, side - 32., 1.), 0., t.ink, 24);
                self.canvas.text(
                    r(a.x + 19., group_y + 6., side - 30., 33.),
                    "폴더",
                    12.,
                    t.muted,
                    true,
                );
                for (idx, path) in self
                    .vfs
                    .folders
                    .iter()
                    .enumerate()
                    .skip(1)
                    .filter(|(_, p)| p.matches('/').count() == 1)
                    .take(((a.h - 262.) / 37.) as usize)
                    .enumerate()
                {
                    let (id, path) = path;
                    let row = r(a.x + 10., group_y + 40. + idx as f32 * 37., side - 20., 34.);
                    let active = !self.filter
                        && self
                            .folder
                            .is_some_and(|i| self.vfs.folders[i].starts_with(path));
                    if active {
                        self.canvas.panel(row, 8., 0x178db8);
                    } else if self.hover == Some(Op::Folder(id)) {
                        self.canvas.alpha(row, 8., t.ink, 15);
                    }
                    self.canvas.icon(0, row.x + 19., row.y + 17., 19.);
                    self.canvas.text(
                        r(row.x + 38., row.y, row.w - 42., 34.),
                        path.trim_end_matches('/'),
                        14.,
                        if active { WHITE } else { t.ink },
                        false,
                    );
                    self.hits.push(Hit {
                        win: Some(FILES),
                        area: row,
                        op: Op::Folder(id),
                        name: "폴더",
                    });
                }
            }
        }
        let up = self.folder.is_some_and(|idx| idx != 0) && !self.filter;
        if up {
            self.add(Some(FILES), r(x + 6., y, 33., 38.), Op::Up, "상위 폴더");
        }
        chevron(
            &mut self.canvas,
            x + 21.,
            y + 19.,
            -1.,
            if up { t.ink } else { t.line },
        );
        let right = a.right() - 12.;
        let offset = if compact { 64. } else { 0. };
        if compact {
            self.add(
                Some(FILES),
                r(right - 128., y + 2., 32., 34.),
                Op::Browse,
                "폴더 전환",
            );
            self.canvas.icon(0, right - 112., y + 19., 19.);
            self.add(
                Some(FILES),
                r(right - 96., y + 2., 32., 34.),
                Op::Filter,
                "책갈피 필터",
            );
            bookmark(
                &mut self.canvas,
                right - 80.,
                y + 19.,
                if self.filter { t.accent } else { t.muted },
                self.filter,
            );
        }
        self.canvas.text(
            r(x + 41., y, w - 124. - offset, 38.),
            &label,
            14.,
            t.accent,
            true,
        );
        for j in 0..2 {
            let list = j == 1;
            let b = r(right - 64. + j as f32 * 32., y + 4., 31., 30.);
            self.add(
                Some(FILES),
                b,
                Op::Grid(list),
                if list {
                    "목록 보기"
                } else {
                    "아이콘 보기"
                },
            );
            let selected = self.list_view == list;
            let fg = if selected { t.accent } else { t.muted };
            if selected {
                self.canvas.panel(b, 7., t.selected);
            }
            for k in 0..if list { 3 } else { 2 } {
                let v = b.y + 9. + k as f32 * if list { 5. } else { 7. };
                let size = if list { 2. } else { 5. };
                self.canvas.panel(r(b.x + 9., v, size, size), 0.7, fg);
                self.canvas.panel(
                    r(
                        b.x + if list { 13. } else { 16. },
                        v,
                        if list { 9. } else { 5. },
                        size,
                    ),
                    0.7,
                    fg,
                );
            }
        }
        self.canvas.panel(r(x, y + 42., w, 1.), 0., t.line);
        let entries: Vec<_> = if self.filter {
            self.marks
                .iter()
                .enumerate()
                .filter_map(|(i, &marked)| marked.then_some(Op::Pick(i)))
                .collect()
        } else if let Some(id) = self.folder {
            self.vfs.children(id).collect()
        } else {
            (0..self.vfs.files.len()).map(Op::Pick).collect()
        };
        let grid = r(x + 10., y + 52., w - 20., a.h - 134.);
        if entries.is_empty() {
            self.canvas.center(
                grid,
                if self.filter {
                    "저장한 문서가 없습니다"
                } else {
                    "빈 폴더입니다"
                },
                14.,
                t.muted,
                false,
            );
        }
        let cols = if self.list_view {
            1
        } else {
            ((grid.w / 120.) as usize).clamp(1, 8)
        };
        let rows = ((grid.h / if self.list_view { 43. } else { 112. }) as usize).max(1);
        let capacity = cols * rows;
        let pages = entries.len().div_ceil(capacity).max(1);
        if self.page >= pages {
            self.dispatch(FILES, abi::LIMIT, (pages - 1) as i32);
        }
        let cw = grid.w / cols as f32;
        let ch = if self.list_view {
            43.
        } else {
            (grid.h / rows as f32).min(125.)
        };
        for (slot, &op) in entries
            .iter()
            .skip(self.page * capacity)
            .take(capacity)
            .enumerate()
        {
            let cell = r(
                grid.x + (slot % cols) as f32 * cw + 2.,
                grid.y + (slot / cols) as f32 * ch,
                cw - 4.,
                ch - 3.,
            );
            self.add(Some(FILES), cell, op, "항목");
            let hot = self.hot(op);
            let c = &mut self.canvas;
            let selected =
                op == Op::Pick(self.selected) && !self.posts.is_empty() && self.wm.open(READER);
            if hot || selected {
                c.alpha(cell, 9., t.accent, if hot { 39 } else { 28 });
            } else if self.list_view && slot % 2 == 0 {
                c.alpha(cell, 7., t.ink, 10);
            }
            let (icon, sub) = match op {
                Op::Folder(id) => {
                    let path = &self.vfs.folders[id];
                    let label = self
                        .vfs
                        .find(&format!("{path}album.txt"))
                        .map_or("폴더", |idx| self.vfs.files[idx].title.as_str());
                    (FILES, label)
                }
                Op::Pick(idx) => {
                    let f = &self.vfs.files[idx];
                    (f.icon, f.title.as_str())
                }
                _ => continue,
            };
            let name = self.vfs.name(op).trim_end_matches('/');
            if self.list_view {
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
                    r(start + cell.w * 0.46, cell.y, cell.w * 0.54 - 43., 40.),
                    sub,
                    13.,
                    t.muted,
                    false,
                );
                continue;
            }
            let cx = cell.x + cell.w * 0.5;
            let target = if let Op::Pick(idx) = op {
                Some(self.vfs.files[idx].target)
            } else {
                None
            };
            let picture = match target {
                Some(Op::Result(i)) => self.posts[i].blocks.iter().find_map(|b| match &b.style {
                    Style::Image(pic) => Some(pic),
                    _ => None,
                }),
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
                c.icon(icon, cx + 35., frame.bottom() - 4., 20.);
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
            if let Op::Pick(idx) = op
                && self.marks.get(idx) == Some(&true)
            {
                bookmark(c, cx - 39., cell.y + 13., t.accent, true);
            }
        }

        let c = &mut self.canvas;
        c.panel(r(x + 16., a.bottom() - 36., w - 32., 1.), 0., t.line);
        c.text(
            r(x + 20., a.bottom() - 35., w - 44., 34.),
            &format!("{}개 항목", entries.len()),
            12.,
            t.muted,
            false,
        );
        if pages > 1 {
            let cy = a.bottom() - 19.;
            c.center(
                r(a.right() - 102., cy - 15., 60., 30.),
                &format!("{} / {}", self.page + 1, pages),
                12.,
                t.muted,
                true,
            );
            for d in [-1, 1] {
                let cx = a.right() - 72. + d as f32 * 42.;
                let enabled = if d < 0 {
                    self.page > 0
                } else {
                    self.page + 1 < pages
                };
                if enabled {
                    self.add(
                        Some(FILES),
                        r(cx - 15., cy - 15., 30., 30.),
                        Op::Page(d),
                        if d < 0 {
                            "이전 목록"
                        } else {
                            "다음 목록"
                        },
                    );
                }
                chevron(
                    &mut self.canvas,
                    cx,
                    cy,
                    d as f32,
                    if enabled { t.accent } else { t.line },
                );
            }
        }
    }
    fn article(&mut self, a: Rect, t: Theme) {
        if self.notes.index {
            return self.note_index(a, t);
        }
        let i = self.selected;
        if self.posts.is_empty() {
            self.canvas
                .center(a, "아직 글이 없습니다", 16., t.muted, false);
            return;
        }
        let toc = self.posts[i]
            .blocks
            .iter()
            .any(|b| matches!(b.style, Style::Heading));
        let sidebar = toc && a.w >= 700. && a.h >= 330.;
        let pad = if sidebar {
            28.
        } else {
            (a.w * 0.064).clamp(19., 50.)
        };
        let rail = if sidebar {
            (a.w * 0.28).clamp(204., 264.)
        } else {
            0.
        };
        let gap = if sidebar { 32. } else { 0. };
        let inner = (a.w - 2. * pad - rail - gap).min(735.);
        let x = a.x + (a.w - inner - rail - gap) * 0.5;
        if sidebar {
            self.notes.choosing = false;
        }
        let y = a.y + if a.h < 420. { 60. } else { 74. };
        let pinned = self.marks[i];
        let b = r(x + inner - 34., y - 4., 36., 36.);
        self.add(
            Some(READER),
            b,
            Op::Pin(i),
            if pinned {
                "책갈피 해제"
            } else {
                "책갈피 추가"
            },
        );
        if self.hot(Op::Pin(i)) {
            self.canvas.panel(b, 10., t.hover);
        }
        if toc && !sidebar {
            let button = r(b.x - 77., b.y, 74., 36.);
            let fill = if self.hot(Op::Outline) || self.notes.choosing {
                t.selected
            } else {
                t.head
            };
            self.canvas.panel(button, 11., fill);
            for d in [-5., 0., 5.] {
                let y = button.y + 18. + d;
                self.canvas
                    .line(&[(button.x + 12., y), (button.x + 25., y)], 1.5, t.ink);
            }
            self.canvas.center(
                r(button.x + 26., button.y, 44., 36.),
                if self.notes.choosing {
                    "닫기"
                } else {
                    "목차"
                },
                13.,
                t.ink,
                true,
            );
            self.add(
                Some(READER),
                button,
                Op::Outline,
                if self.notes.choosing {
                    "목차 닫기"
                } else {
                    "목차"
                },
            );
        }
        let c = &mut self.canvas;
        bookmark(
            c,
            b.x + 18.,
            b.y + 18.,
            if pinned { t.accent } else { t.muted },
            pinned,
        );
        c.title_line(
            r(x, y, inner - if toc && !sidebar { 116. } else { 40. }, 25.),
            &self.posts[i].meta,
            SMALL,
            t.accent,
            true,
        );
        self.notes.headings.clear();
        let size = (inner / 12.).clamp(18., 30.);
        c.title_line(
            r(x, y + 26., inner, 43.),
            &self.posts[i].title,
            size,
            t.ink,
            true,
        );
        let top = y + 79.;
        let footer = a.bottom() - 52.;
        let available = (footer - top - 10.).max(1.);
        let fs = if inner < 380. { 15. } else { 16. };
        let mut used = 0.;
        for (idx, block) in self.posts[i].blocks.iter().enumerate() {
            if matches!(block.style, Style::Heading) {
                self.notes.headings.push((idx, used));
            }
            let offset = self.scroll[i] - used;
            let mut area = r(x, top, inner, available);
            let height = match &block.style {
                Style::Image(image) => {
                    let height = inner * image.height() as f32 / image.width() as f32;
                    let region = r(x, top - offset, inner, height);
                    let start = top.max(region.y);
                    let end = area.bottom().min(region.bottom());
                    if end > start + 0.5 {
                        c.picture(
                            image,
                            region,
                            r(x, start, inner, end - start),
                            if start == region.y && end == region.bottom() {
                                RADIUS
                            } else {
                                0.
                            },
                        );
                    }
                    height
                }
                style => {
                    let (size, color, bold) = match style {
                        Style::Heading => (
                            fs + 4.,
                            if self.notes.highlight == Some(idx) {
                                t.accent
                            } else {
                                t.ink
                            },
                            true,
                        ),
                        Style::Code => {
                            area.x += 14.;
                            area.w -= 20.;
                            (fs - 1., t.accent, false)
                        }
                        Style::Link(_) => (fs, t.accent, true),
                        _ => (fs, t.ink, false),
                    };
                    let height = c.body(area, block.text.trim_end(), size, color, bold, offset);
                    let start = top + (-offset).max(0.);
                    let end = top + (height - offset).min(available);
                    if end > start {
                        match style {
                            Style::Link(_) => {
                                self.hits.push(Hit {
                                    win: Some(READER),
                                    area: r(x, start, inner, end - start),
                                    op: Op::Link(idx),
                                    name: "링크",
                                });
                                if self.hover == Some(Op::Link(idx)) {
                                    c.panel(r(x, end - 1., inner, 1.), 0., t.accent);
                                }
                            }
                            Style::Code => c.panel(r(x, start, 3., end - start), 1., t.accent),
                            _ => {}
                        }
                    }
                    height
                }
            };
            used += height + BLOCK_GAP;
        }
        self.limit = (used - available).max(0.);
        // Re-anchor after a resize, including while the outline was open.
        let target = self
            .notes
            .highlight
            .and_then(|id| self.notes.headings.iter().find(|(idx, _)| *idx == id))
            .map_or(self.scroll[i], |(_, y)| *y)
            .min(self.limit);
        if self.scroll[i] != target {
            self.scroll[i] = target;
            self.dirty = true;
        }
        if self.limit > 0. {
            let handle = available * available / used;
            let offset = (available - handle) * self.scroll[i] / self.limit;
            let track = if sidebar {
                x + inner + 12.
            } else {
                a.right() - 11.
            };
            c.panel(r(track, top, 4., available), 2., t.line);
            c.panel(r(track, top + offset, 4., handle), 2., t.muted);
        }
        c.panel(r(x, footer, inner, 1.), 0., t.line);
        if self.limit > 0. && self.scroll[i] > 0. {
            c.panel(
                r(x, footer - 1., inner * self.scroll[i] / self.limit, 3.),
                1.5,
                t.accent,
            );
        }
        let back = r(x + inner * 0.5 - 40., footer + 6., 80., 36.);
        self.add(Some(READER), back, Op::Notes, "개발 글 목록");
        let fill = if self.hot(Op::Notes) {
            t.selected
        } else {
            t.head
        };
        self.canvas.panel(back, 12., fill);
        self.canvas.center(back, "글 목록", SMALL, t.ink, true);
        for n in [-1, 1] {
            let prev = n < 0;
            let label = if prev { "이전 글" } else { "다음 글" };
            let a = r(
                if prev { x - 6. } else { x + inner - 80. },
                footer + 7.,
                86.,
                34.,
            );
            self.add(Some(READER), a, Op::Cycle(n), label);
            if self.hot(Op::Cycle(n)) {
                self.canvas.panel(a, 8., t.hover);
            }
            chevron(
                &mut self.canvas,
                a.x + if prev { 14. } else { 72. },
                a.y + 17.,
                n as f32,
                t.muted,
            );
            self.canvas.center(a, label, SMALL, t.ink, true);
        }
        if sidebar || self.notes.choosing {
            let rows = (self.notes.headings.len() + 1) as f32;
            let w = if sidebar { rail } else { inner.min(284.) };
            let left = if sidebar {
                x + inner + gap
            } else {
                x + inner - w
            };
            let start = if sidebar { y } else { y + 38. };
            let header = if sidebar { 44. } else { 8. };
            let h = (header + rows * 44. + 10.).min(a.bottom() - start - 14.);
            let panel = r(left, start, w, h);
            if sidebar {
                self.canvas.alpha(panel, 16., t.bg, 175);
                self.canvas.text(
                    r(left + 19., start + 5., w - 36., 36.),
                    "목차",
                    14.,
                    t.ink,
                    true,
                );
            } else {
                self.add(
                    Some(READER),
                    r(x, start, inner, a.bottom() - start),
                    Op::Outline,
                    "",
                );
                self.canvas.shadow(panel, 16.);
                self.canvas.panel(panel, 16., t.bg);
            }
            self.add(Some(READER), panel, Op::None, "");
            self.note_choices(r(left + 8., start + header, w - 16., h - header - 8.), t);
        }
    }

    pub(super) fn frosted(&mut self, area: Rect, radius: f32) {
        let c = &mut self.canvas;
        c.shadow(area, radius);
        c.glass(
            area,
            radius,
            if self.dark { 0x102135 } else { 0xe8f5ff },
            if self.dark { 172 } else { 108 },
        );
    }
}
impl Desktop {
    fn console(&mut self, a: Rect) {
        let c = &mut self.canvas;
        c.panel(r(a.x, a.y + 50., a.w, a.h - 50.), WINDOW_RADIUS, 0x14142b);
        c.panel(r(a.x, a.y + 50., a.w, 24.), 0., 0x14142b);
        let sh = &mut self.terminal;
        let view = r(a.x + 17., a.y + 62., a.w - 34., a.h - 118.);
        let text = sh.lines.join("\n");
        let size = 14.;
        let measure = c.body(view, &text, size, 0xd4e3f8, false, f32::MAX);
        sh.limit = (measure - view.h).max(0.);
        sh.offset = sh.offset.min(sh.limit);
        c.body(view, &text, size, 0xd4e3f8, false, sh.limit - sh.offset);
        let line = format!("{}{}▏", sh.prompt(), sh.line);
        let count = (view.w / 10.) as usize;
        let start = line.chars().count().saturating_sub(count);
        c.text(
            r(view.x, a.bottom() - 47., view.w, 34.),
            &line.chars().skip(start).collect::<String>(),
            15.,
            0xadadff,
            true,
        );
    }
    pub(super) fn readable(&self) -> String {
        if self.lock.active {
            return format!("잠금 화면 · {} {}", self.date, self.time);
        }
        if matches!(self.menu, 5 | 6) {
            return "갈피 OS · 대시보드".into();
        }
        if self.menu == desk::EDIT {
            return "바탕화면 위젯 편집".into();
        }
        if self.menu == overview::MENU {
            return format!(
                "작업 공간 한눈에 보기 · {}",
                self.overview.name(self.wm.space)
            );
        }
        if self.menu == notifications::MENU {
            return format!("알림 센터 · 읽지 않은 알림 {}개", self.inbox.unread());
        }
        if self.menu == 1 {
            return self.search.summary();
        }
        if !self.wm.open(self.wm.front) {
            return format!("갈피 OS · {}", self.overview.name(self.wm.space));
        }
        match self.wm.front {
            READER if self.notes.index => self
                .dev_posts()
                .iter()
                .map(|&i| self.posts[i].title.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            READER => self
                .posts
                .get(self.selected)
                .map(|p| p.source.clone())
                .unwrap_or_else(|| "문서 없음".into()),
            PROJECTS => self.projects_description(),
            PROFILE => self.profile.description(),
            MUSIC => self.music.description(),
            TERM => format!(
                "{}\n{}{}",
                self.terminal.lines.join("\n"),
                self.terminal.prompt(),
                self.terminal.line
            ),
            MONITOR => (0..N)
                .filter_map(|i| {
                    self.kernel
                        .info(i)
                        .map(|(pid, _, _)| format!("{} PID {pid}", APPS[i]))
                })
                .collect::<Vec<_>>()
                .join("\n"),
            id => APPS[id].into(),
        }
    }
}
