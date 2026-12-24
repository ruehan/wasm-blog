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
        if self.boot {
            let c = &mut self.canvas;
            c.panel(r(0., 0., w, h), 0., 0x191a39);
            c.icon(1, w / 2., h / 2. - 19., 62.);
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
        self.canvas.mono = !self.dark;
        let t = Theme::new(self.dark);

        if !(0..N).any(|i| self.wm.visible(i)) {
            self.widgets();
        } else if !self.wm.mobile {
            let ink = if self.wallpaper == 0 && !self.dark {
                0x384792
            } else {
                0xb3b9ff
            };
            self.canvas
                .center(r(0., h * 0.10, w, 46.), &self.time, 35., ink, false);
            self.canvas
                .center(r(0., h * 0.10 + 46., w, 22.), &self.date, 14., ink, false);
        }
        for i in self.wm.order {
            if self.wm.windows[i].pos.w <= 0. {
                continue;
            }
            let phase = self.reveal[i];
            let progress = phase * phase * (3. - 2. * phase);
            if progress == 1. {
                self.window(i, t);
            } else if progress > 0. {
                // Composite the whole window so text and controls scale together.
                let start = self.hits.len();
                let layer = self.canvas.begin_layer();
                self.window(i, t);
                self.hits.truncate(start);
                self.canvas.end_layer(
                    layer,
                    self.wm.windows[i].pos,
                    dock_x(w, i + 1),
                    if w >= 670. { h - 24. } else { h - 39. },
                    progress,
                );
            }
        }
        if self.wm.split() && self.reveal[..2] == [1.; 2] {
            let a = self.wm.windows[FILES].pos;
            let g = r(a.right(), a.y, GAP, a.h);
            self.add(Some(FILES), g, Op::Split, "");
            self.canvas.alpha(
                r(g.x + 5., g.y + g.h / 2. - 20., 4., 40.),
                2.,
                WHITE,
                if self.hot(Op::Split) { 255 } else { 142 },
            );
        }
        self.shell(t);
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
        if active {
            self.canvas.shadow(a, WINDOW_RADIUS);
        } else {
            self.canvas.alpha(a.inset(-2.), 17., 0x192341, 65);
        }
        let c = &mut self.canvas;
        c.alpha(a.inset(-1.), WINDOW_RADIUS + 1., WHITE, 42);
        c.glass(
            a,
            WINDOW_RADIUS,
            if self.dark { 0x191a43 } else { 0xced4ee },
            if self.dark { 204 } else { 170 },
        );
        if i == FILES && width >= 610. {
            let side = (width * 0.215).min(202.);
            c.alpha(r(x + side, y, width - side, a.h), WINDOW_RADIUS, t.bg, 183);
            c.panel(r(x + side, y, 14., a.h), 0., t.bg);
        } else if i == READER || i == FILES {
            c.alpha(a, WINDOW_RADIUS, t.bg, 205);
        }
        if i != FILES {
            c.alpha(r(x + 12., y + 49., width - 24., 1.), 0., t.ink, 18);
        }
        c.icon(i, x + 23., y + 24., 24.);
        let title = if i == READER {
            self.posts
                .get(self.selected)
                .and_then(|p| p.path.rsplit('/').next())
                .unwrap_or(APPS[i])
        } else {
            APPS[i]
        };
        c.text(
            r(x + 42., y, width - 148., 48.),
            title,
            14.,
            if active { t.ink } else { t.muted },
            true,
        );
        for (index, (op, name)) in [
            (
                Op::Close,
                [
                    "파일 닫기",
                    "뷰어 닫기",
                    "터미널 닫기",
                    "작업 관리자 닫기",
                    "설정 닫기",
                ],
            ),
            (
                Op::Max,
                [
                    "파일 최대화",
                    "뷰어 최대화",
                    "터미널 최대화",
                    "작업 관리자 최대화",
                    "설정 최대화",
                ],
            ),
            (
                Op::Min,
                [
                    "파일 최소화",
                    "뷰어 최소화",
                    "터미널 최소화",
                    "작업 관리자 최소화",
                    "설정 최소화",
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
                    34.
                } else {
                    index as f32 * 34.
                };
            let cy = y + 25.;
            self.add(Some(i), r(cx - 15., cy - 18., 30., 36.), *op, name[i]);
            let hot = self.hot(*op) && active;
            let fg = if hot && *op == Op::Close {
                WHITE
            } else {
                t.ink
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
                Op::Max => stroke(
                    c,
                    cx,
                    cy,
                    &[(-4., -4.), (4., -4.), (4., 4.), (-4., 4.), (-4., -4.)],
                    fg,
                ),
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
                MONITOR => self.monitor(a, t),
                _ => self.preferences(a, t),
            }
        }
        if !self.wm.mobile && !self.wm.windows[i].max {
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
            for k in [6., 10.] {
                self.canvas
                    .line(&[(u - 6. - k, v - 6.), (u - 6., v - 6. - k)], 1.2, t.line);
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
                    self.folders[idx]
                        .trim_end_matches('/')
                        .replace('/', "   /   ")
                )
            }
        } else {
            "모든 문서".to_owned()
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
                    "모든 문서",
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
                    c.panel(row, 8., 0x525acb);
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
                    let active = self.folder == Some(id) && !self.filter;
                    if active {
                        self.canvas.panel(row, 8., 0x525acb);
                    } else if self.hover == Some(Op::Folder(id)) {
                        self.canvas.alpha(row, 8., t.ink, 15);
                    }
                    self.canvas.icon(6, row.x + 19., row.y + 17., 19.);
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
        let mut entries = vec![];
        let prefix = self
            .folder
            .filter(|_| !self.filter)
            .map(|idx| self.folders[idx].as_str());
        if let Some(path) = prefix {
            for (idx, folder) in self.folders.iter().enumerate() {
                if let Some(name) = folder.strip_prefix(path).and_then(|s| s.strip_suffix('/'))
                    && !name.contains('/')
                {
                    entries.push(Op::Folder(idx));
                }
            }
        }
        for (i, post) in self.posts.iter().enumerate() {
            if self.filter && !self.marks[i] {
                continue;
            }
            if prefix.is_none_or(|path| {
                post.path
                    .strip_prefix(path)
                    .is_some_and(|s| !s.contains('/'))
            }) {
                entries.push(Op::Pick(i));
            }
        }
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
            let selected = op == Op::Pick(self.selected) && self.wm.open(READER);
            if hot || selected {
                c.alpha(cell, 9., t.accent, if hot { 39 } else { 28 });
            } else if self.list_view && slot % 2 == 0 {
                c.alpha(cell, 7., t.ink, 10);
            }
            let (icon, name, sub) = match op {
                Op::Folder(idx) => (
                    6,
                    self.folders[idx]
                        .trim_end_matches('/')
                        .rsplit('/')
                        .next()
                        .unwrap(),
                    "폴더",
                ),
                Op::Pick(idx) => (
                    1,
                    self.posts[idx].path.rsplit('/').next().unwrap(),
                    self.posts[idx].title.as_str(),
                ),
                _ => continue,
            };
            if self.list_view {
                c.icon(icon, cell.x + 20., cell.y + 20., 26.);
                let start = cell.x + 39.;
                c.text(
                    r(start, cell.y, cell.w * 0.44, 40.),
                    name,
                    13.,
                    t.ink,
                    false,
                );
                c.text(
                    r(start + cell.w * 0.46, cell.y, cell.w * 0.54 - 43., 40.),
                    sub,
                    13.,
                    t.muted,
                    false,
                );
                continue;
            }
            let cx = cell.x + cell.w * 0.5;
            if let Op::Pick(idx) = op
                && let Some(img) = self.posts[idx].blocks.iter().find_map(|b| {
                    if let Style::Image(pic) = &b.style {
                        Some(pic)
                    } else {
                        None
                    }
                })
            {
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
                c.icon(1, cx + 35., frame.bottom() - 4., 20.);
            } else {
                c.icon(icon, cx, cell.y + 36., 51.);
            }
            c.center(
                r(cell.x + 3., cell.y + 66., cell.w - 6., 21.),
                name,
                13.,
                t.ink,
                false,
            );
            c.center(
                r(cell.x + 3., cell.y + 86., cell.w - 6., 20.),
                sub,
                11.5,
                t.muted,
                false,
            );
            if let Op::Pick(idx) = op
                && self.marks[idx]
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
        let i = self.selected;
        if self.posts.is_empty() {
            self.canvas
                .center(a, "아직 글이 없습니다", 16., t.muted, false);
            return;
        }
        let pad = (a.w * 0.064).clamp(19., 50.);
        let inner = (a.w - 2. * pad).min(735.);
        let x = a.x + (a.w - inner) * 0.5;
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
        let c = &mut self.canvas;
        bookmark(
            c,
            b.x + 18.,
            b.y + 18.,
            if pinned { t.accent } else { t.muted },
            pinned,
        );
        c.text(
            r(x, y, inner - 40., 25.),
            &self.posts[i].meta,
            SMALL,
            t.accent,
            true,
        );
        let size = (inner / 12.).clamp(21., 30.);
        c.text(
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
                        Style::Heading => (fs + 4., t.ink, true),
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
        if self.scroll[i] > self.limit {
            self.scroll[i] = self.limit;
            self.dirty = true;
        }
        if self.limit > 0. {
            let handle = available * available / used;
            let offset = (available - handle) * self.scroll[i] / self.limit;
            c.panel(r(a.right() - 11., top, 4., available), 2., t.line);
            c.panel(r(a.right() - 11., top + offset, 4., handle), 2., t.muted);
        }
        c.panel(r(x, footer, inner, 1.), 0., t.line);
        c.center(
            r(x, footer + 2., inner, 46.),
            &format!("{}   /   {}", i + 1, self.posts.len()),
            SMALL,
            t.muted,
            true,
        );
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
    }

    pub(super) fn frosted(&mut self, area: Rect, radius: f32) {
        let c = &mut self.canvas;
        c.shadow(area, radius);
        c.alpha(area.inset(-1.), radius + 1., WHITE, 45);
        c.glass(
            area,
            radius,
            if self.dark { 0x242557 } else { 0xdce1fa },
            if self.dark { 194 } else { 122 },
        );
        c.alpha(
            r(area.x + radius, area.y, area.w - radius * 2., 1.),
            0.,
            WHITE,
            145,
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
    fn preferences(&mut self, a: Rect, t: Theme) {
        let previews = if a.h >= 346. {
            (a.h * 0.27).min(118.)
        } else {
            0.
        };
        if previews > 0. {
            let slot = (a.w - 28.) / 3.;
            for (i, (name, n)) in [("알프스", 1), ("등대", 3), ("오팔", 2)]
                .into_iter()
                .enumerate()
            {
                let b = r(
                    a.x + 17. + i as f32 * slot,
                    a.y + 60.,
                    slot - 6.,
                    previews - 10.,
                );
                self.add(Some(PREFS), b, Op::WallpaperChoice(n), name);
                if self.wallpaper == n || self.hot(Op::WallpaperChoice(n)) {
                    self.canvas.panel(b.inset(-2.), 11., t.accent);
                }
                crate::widgets::cover(&mut self.canvas, &self.photos[i], b, 9.);
            }
        }
        let height = ((a.h - 72. - previews) / 4.).min(75.);
        for (i, (name, op, state)) in [
            ("다크 모드", Op::Dark, Some(self.dark)),
            ("동작 효과", Op::Motion, Some(self.wm.motion)),
            ("파일과 뷰어 자동 배치", Op::Tile, Some(self.wm.tiled)),
            ("배경화면 변경", Op::Wallpaper, None),
        ]
        .into_iter()
        .enumerate()
        {
            let row = r(
                a.x + 14.,
                a.y + 60. + previews + i as f32 * height,
                a.w - 28.,
                height - 4.,
            );
            self.add(Some(PREFS), row, op, name);
            let hot = self.hot(op);
            let c = &mut self.canvas;
            c.panel(row, 12., if hot { t.hover } else { t.head });
            c.text(
                r(row.x + 15., row.y, row.w - 83., row.h),
                name,
                14.,
                t.ink,
                true,
            );
            if let Some(enabled) = state {
                c.toggle(row.right() - 36., row.y + row.h * 0.5, enabled);
            } else {
                c.center(
                    r(row.right() - 70., row.y, 60., row.h),
                    crate::wallpaper::NAMES[self.wallpaper],
                    14.,
                    t.accent,
                    true,
                );
            }
        }
    }
    fn monitor(&mut self, a: Rect, t: Theme) {
        let height = ((a.h - 70.) / N as f32).min(80.);
        for (i, &name) in APPS.iter().enumerate() {
            let row = r(
                a.x + 14.,
                a.y + 57. + i as f32 * height,
                a.w - 28.,
                height - 1.,
            );
            let info = self.kernel.info(i);
            let c = &mut self.canvas;
            let y = row.y + row.h * 0.5;
            c.icon(i, row.x + 18., y, 29.);
            c.panel(r(row.x, row.bottom(), row.w, 1.), 0., t.line);
            let state = if self.kernel.failed[i] {
                "오류"
            } else if info.is_none() {
                "종료됨"
            } else if self.wm.visible(i) {
                "실행 중"
            } else {
                "백그라운드"
            };
            c.text(
                r(row.x + 42., y - 21., row.w - 101., 23.),
                &format!("{name}   ·   {state}"),
                13.,
                t.ink,
                true,
            );
            if let Some((pid, bytes, events)) = info {
                c.text(
                    r(row.x + 42., y, row.w - 98., 20.),
                    &format!("PID {pid}   {} KiB   이벤트 {events}", bytes / 1024),
                    11.,
                    t.muted,
                    false,
                );
            }
            let action = r(row.right() - 52., y - 15., 52., 30.);
            c.panel(action, 9., t.selected);
            c.center(
                action,
                if info.is_some() { "종료" } else { "실행" },
                13.,
                t.accent,
                true,
            );
            self.add(Some(MONITOR), action, Op::Process(i), "프로세스");
        }
    }
    pub(super) fn readable(&self) -> String {
        if self.menu == 1 {
            return "애플리케이션".into();
        }
        if !self.wm.open(self.wm.front) {
            return format!("갈피 OS · 작업 공간 {}", self.wm.space + 1);
        }
        match self.wm.front {
            READER => self
                .posts
                .get(self.selected)
                .map(|p| p.source.clone())
                .unwrap_or_else(|| "문서 없음".into()),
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
