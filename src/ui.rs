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
            c.panel(r(0., 0., w, h), 0., 0x121827);
            c.icon(1, w / 2., h / 2. - 19., 62.);
            c.center(r(0., h / 2. + 29., w, 32.), "갈피 OS", 21., WHITE, true);
            return;
        }
        self.canvas.clear();
        if self.dark {
            self.canvas.alpha(r(0., 0., w, h), 0., 0x070e2b, 138);
        }
        let t = Theme::new(self.dark);

        self.shortcuts();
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
                    h - 54.,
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
        c.alpha(a.inset(-1.), WINDOW_RADIUS + 1., WHITE, 175);
        c.glass(
            a,
            WINDOW_RADIUS,
            if self.dark { 0x121b29 } else { 0xf4f8ff },
            if self.dark { 204 } else { 170 },
        );
        if i == READER {
            c.panel(a, WINDOW_RADIUS, t.bg);
        }
        c.alpha(r(x + 12., y + 49., width - 24., 1.), 0., t.ink, 22);
        c.center(
            r(x + 77., y, width - 154., 50.),
            if i == READER {
                self.posts
                    .get(self.selected)
                    .and_then(|p| p.path.rsplit('/').next())
                    .unwrap_or(APPS[i])
            } else {
                APPS[i]
            },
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
            let cx = match index {
                0 => a.x + 24.,
                1 => a.right() - 24.,
                _ => a.right() - if self.wm.mobile { 24. } else { 56. },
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
            if hot || *op == Op::Close {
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
        let x = a.x;
        let y = a.y + 50.;
        let n = self.marks.iter().filter(|&&m| m).count();
        let tag = r(a.right() - 78., y + 11., 64., 30.);
        self.add(Some(FILES), tag, Op::Filter, "책갈피 필터");
        let bg = t.button(self.hot(Op::Filter), self.filter);
        let browse = r(tag.x - 59., tag.y, 53., 30.);
        let caption = if self.folder.is_none() {
            "폴더"
        } else {
            "전체"
        };
        self.add(Some(FILES), browse, Op::Browse, caption);
        let hot = self.hot(Op::Browse);
        self.canvas.panel(browse, RADIUS, t.button(hot, false));
        self.canvas.center(browse, caption, SMALL, t.accent, true);
        let mut entries = vec![];
        let mut label = if self.filter {
            "책갈피"
        } else {
            "모든 문서"
        }
        .to_string();
        let mut left = x + 20.;
        let prefix = if self.filter {
            None
        } else {
            self.folder.map(|idx| self.folders[idx].clone())
        };
        if let Some(ref path) = prefix {
            label = "홈".into();
            if !path.is_empty() {
                self.add(Some(FILES), r(x + 7., tag.y, 27., 30.), Op::Up, "상위 폴더");
                chevron(&mut self.canvas, x + 21., tag.y + 15., -1., t.accent);
                left += 15.;
                label = path
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .unwrap()
                    .into();
            }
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
            if let Some(ref path) = prefix
                && !post
                    .path
                    .strip_prefix(path)
                    .is_some_and(|s| !s.contains('/'))
            {
                continue;
            }
            entries.push(Op::Pick(i));
        }
        let c = &mut self.canvas;
        c.text(
            r(left, y, browse.x - left - 5., 51.),
            &label,
            14.,
            t.ink,
            true,
        );
        c.panel(tag, RADIUS, bg);
        bookmark(c, tag.x + 18., tag.y + 15., t.accent, self.filter);
        c.center(
            r(tag.x + 28., tag.y, 28., 30.),
            &n.to_string(),
            SMALL,
            t.accent,
            true,
        );
        if entries.is_empty() {
            c.center(
                r(x, y + 72., a.w, 40.),
                if self.filter {
                    "저장한 글이 없습니다"
                } else {
                    "아직 글이 없습니다"
                },
                14.,
                t.muted,
                false,
            );
        }
        let grid = r(x + 10., y + 51., a.w - 20., a.h - 96. - 50.);
        let cols = ((grid.w / 128.) as usize).clamp(1, 8);
        let rows = ((grid.h / 114.) as usize).max(1);
        let capacity = cols * rows;
        let pages = entries.len().div_ceil(capacity).max(1);
        if self.page >= pages {
            self.dispatch(FILES, abi::LIMIT, (pages - 1) as i32);
        }
        let cw = grid.w / cols as f32;
        let ch = (grid.h / rows as f32).min(127.);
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
                c.alpha(cell, 12., t.accent, if hot { 45 } else { 32 });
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
            let cx = cell.x + cell.w / 2.;
            c.icon(icon, cx, cell.y + 34., 51.);
            c.center(
                r(cell.x + 3., cell.y + 62., cell.w - 6., 22.),
                name,
                14.,
                t.ink,
                true,
            );
            c.center(
                r(cell.x + 3., cell.y + 84., cell.w - 6., 21.),
                sub,
                12.,
                t.muted,
                false,
            );
            if let Op::Pick(idx) = op
                && self.marks[idx]
            {
                bookmark(c, cx + 24., cell.y + 17., t.accent, true);
            }
        }
        let c = &mut self.canvas;
        c.panel(r(x + 16., a.bottom() - 38., a.w - 32., 1.), 0., t.line);
        c.text(
            r(x + 20., a.bottom() - 37., a.w - 44., 34.),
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
        c.alpha(area.inset(-1.), radius + 1., WHITE, 98);
        c.glass(
            area,
            radius,
            if self.dark { 0x182338 } else { 0xf7fbff },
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
        c.panel(r(a.x, a.y + 50., a.w, a.h - 50.), WINDOW_RADIUS, 0x101827);
        c.panel(r(a.x, a.y + 50., a.w, 24.), 0., 0x101827);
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
            0x74e7c9,
            true,
        );
    }
    fn preferences(&mut self, a: Rect, t: Theme) {
        let height = ((a.h - 72.) / 4.).min(75.);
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
                a.y + 60. + i as f32 * height,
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
