use super::*;
use design::*;
use tiny_skia::Pixmap;
pub(super) fn days(year: i32, month: u8) -> i32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
pub(super) fn cover(c: &mut Canvas, image: &Pixmap, a: Rect, rad: f32) {
    let s = (a.w / image.width() as f32).max(a.h / image.height() as f32);
    let (w, h) = (image.width() as f32 * s, image.height() as f32 * s);
    c.picture(
        image,
        r(a.x + (a.w - w) * 0.5, a.y + (a.h - h) * 0.5, w, h),
        a,
        rad,
    );
}
fn picture(post: &Post) -> Option<&Pixmap> {
    post.blocks.iter().find_map(|b| {
        if let Style::Image(pic) = &b.style {
            Some(pic)
        } else {
            None
        }
    })
}
fn card(c: &mut Canvas, a: Rect, t: Theme) {
    let dark = t.bg < 0x808080;
    let radius = if a.h < 65. { 10. } else { 16. };
    c.alpha(a, radius, t.bg, if dark { 150 } else { 132 });
    c.reflection(a, radius, dark);
}
fn title(c: &mut Canvas, a: Rect, t: Theme, name: &str) {
    c.text(
        r(a.x + 15., a.y + 6., a.w - 25., 32.),
        name,
        14.,
        t.ink,
        true,
    );
}
pub(super) fn dashboard_bounds(w: f32, h: f32) -> Rect {
    let width = (w - 24.).min((w * 0.66).clamp(920., 1350.));
    let height = if width >= 890. {
        (width * 0.378).max(374.)
    } else if width >= 575. {
        629.
    } else {
        565.
    };
    let height = height.min(h - 95.);
    r((w - width) / 2., h - 78. - height, width, height)
}
impl Desktop {
    pub(super) fn icon_area(&self, id: usize) -> Rect {
        let (x, y) = self.icons[id].unwrap_or((15., 18. + id as f32 * 94.));
        r(
            x.clamp(0., self.wm.w - 94.),
            y.clamp(0., self.wm.h - 158.),
            94.,
            82.,
        )
    }
    pub(super) fn desktop_icons(&mut self) {
        for (id, name) in ["홈 폴더", "문서 뷰어", "터미널"].into_iter().enumerate() {
            let b = self.icon_area(id);
            self.canvas.icon(id, b.x + 47., b.y + 26., 45.);
            self.canvas
                .center(r(b.x, b.y + 52., b.w, 24.), name, 13., WHITE, false);
            self.add(None, b, Op::DeskIcon(id), name);
        }
    }
    pub(super) fn dock(&mut self, t: Theme) {
        let (w, h) = (self.wm.w, self.wm.h);
        let step = dock_step(w);
        let size = step * 0.82;
        let y = h - 35.;
        let menu = dock_x(w, 0);
        let left = if w >= 680. {
            menu - step * 5.43
        } else if w >= 575. {
            menu - step * 2.61
        } else {
            menu - step * 0.56
        };
        let right = menu + step * 0.56;
        for panel in [
            r(left, y - 34., right - left, 88.),
            r(dock_x(w, 5) - step * 0.56, y - 34., step * 6.14, 88.),
        ] {
            self.frosted(panel, DOCK_RADIUS);
        }
        if w >= 575. {
            let b = r(left + 9., y - size / 2., step * 1.85, size);
            card(&mut self.canvas, b, t);
            let c = &mut self.canvas;
            c.text(
                r(b.x + 11., b.y + 5., b.w - 28., size / 2. - 3.),
                &self.time,
                13.,
                t.ink,
                false,
            );
            c.text(
                r(b.x + 11., y, b.w - 24., size / 2. - 3.),
                &format!("{}월 {}일", self.calendar.1, self.calendar.2),
                11.,
                t.ink,
                false,
            );
            let x = b.right() - 18.;
            let ring: Vec<_> = (0..=24)
                .map(|j| {
                    let a = j as f32 * std::f32::consts::TAU / 24.;
                    (x + 8. * a.cos(), y + 8. * a.sin())
                })
                .collect();
            c.line(&ring, 1.4, t.ink);
            c.line(&[(x, y - 5.), (x, y), (x + 4., y)], 1.3, t.ink);
            self.add(None, b, Op::Calendar, "달력");
            if w >= 680. {
                let b = r(
                    b.right() + 9.,
                    b.y,
                    menu - size * 0.5 - b.right() - 18.,
                    size,
                );
                cover(&mut self.canvas, &self.photos[2], b, 10.);
                self.canvas.alpha(b, 10., 0xe0f5ff, 173);
                self.canvas.text(
                    r(b.x + 10., b.y + 4., b.w - 14., size / 2. - 4.),
                    "최근 글",
                    11.,
                    0x243c46,
                    false,
                );
                let text = self
                    .posts
                    .get(self.preview)
                    .map_or("문서 보기", |p| p.title.as_str());
                self.canvas.text(
                    r(b.x + 10., y - 1., b.w - 14., size / 2. - 2.),
                    text,
                    12.,
                    0x142233,
                    false,
                );
                self.add(None, b, Op::Resume, "최근 문서 열기");
            }
        }
        if matches!(self.menu, 0 | 5 | 6) {
            self.scene.dock = Some(compositor::Patch::capture(
                &self.canvas,
                r(menu - step * 1.5, h - 104., step * 8.5, 104.),
            ));
        }
        self.dock_icons(t);
    }
    pub(super) fn dock_icons(&mut self, t: Theme) {
        let (w, h) = (self.wm.w, self.wm.h);
        let step = dock_step(w);
        let size = step * 0.82;
        let y = h - 35.;
        for (i, op) in DOCK.into_iter().enumerate() {
            let x = dock_x(w, i);
            let a = r(x - step / 2., y - 32., step, 64.);
            let active = match op {
                Op::Dock(n) => self.wm.visible(n) && self.wm.front == n,
                Op::Search => self.menu == 1,
                _ => matches!(self.menu, 5 | 6),
            };
            let lift = self.lift[i];
            let down = self.pressed == Some(op);
            let size = if down {
                size * 0.91
            } else {
                size * (1. + 0.15 * lift)
            };
            let y = if down { y + 1. } else { y - lift * 7. };
            let b = r(x - size / 2., y - size / 2., size, size);
            if lift > 0.02 {
                self.canvas.alpha(
                    r(x - size * 0.4, y + size * 0.45, size * 0.8, 7.),
                    3.5,
                    0x1e4565,
                    (lift * 50.) as u8,
                );
            }
            if i == 0 {
                card(&mut self.canvas, b, t);
                for n in [-5., 0., 5.] {
                    self.canvas
                        .line(&[(x - 8., y + n), (x + 8., y + n)], 1.6, t.ink);
                }
            } else {
                self.canvas.icon([8, 0, 1, 2, 3, 4, 7][i], x, y, size);
            }
            if active || self.hot_at(op, a) {
                self.canvas
                    .alpha(b, 10., ACCENTS[self.accent], if active { 55 } else { 26 });
            }
            if !down && self.hot_at(op, a) && (!self.wm.motion || lift > 0.91) {
                let label = match op {
                    Op::Dock(id) => APPS[id],
                    Op::Search => "검색",
                    _ => "대시보드",
                };
                let width = label.chars().count() as f32 * 12. + 22.;
                let tooltip = r(
                    (x - width / 2.).clamp(4., w - width - 4.),
                    h - 99.,
                    width,
                    26.,
                );
                self.canvas.alpha(tooltip, 9., 0x11273c, 221);
                self.canvas.center(tooltip, label, 12., WHITE, false);
            }
            if let Op::Dock(n) = op
                && self.kernel.info(n).is_some()
            {
                self.canvas.circle(x, h - 5., 2., t.accent);
            }
            self.add(
                None,
                a,
                op,
                [
                    "대시보드",
                    "파일 열기",
                    "문서 뷰어 열기",
                    "터미널 열기",
                    "작업 관리자 열기",
                    "시스템 설정 열기",
                    "앱 및 문서 검색",
                ][i],
            );
        }
    }
    pub(super) fn dashboard(&mut self, t: Theme) {
        let a = dashboard_bounds(self.wm.w, self.wm.h);
        self.frosted(a, 28.);
        self.add(None, a, Op::Body, "");
        let pad = if a.w >= 890. { 24. } else { 12. };
        let x = a.x + pad;
        let y = a.y + 53.;
        let w = a.w - 2. * pad;
        let h = a.bottom() - y - pad;
        self.canvas
            .text(r(x, a.y + 9., w - 90., 40.), "대시보드", 18., t.ink, true);
        for (i, (op, name)) in [(Op::None, "대시보드 닫기"), (Op::Menu(2), "빠른 설정")]
            .into_iter()
            .enumerate()
        {
            let cx = a.right() - pad - 8. - i as f32 * 44.;
            let cy = a.y + 29.;
            let b = r(cx - 21., cy - 21., 42., 42.);
            if self.hot(op) {
                self.canvas.alpha(b, 12., t.ink, 14);
            }
            let c = &mut self.canvas;
            let d = if i == 0 { 5.5 } else { 0. };
            c.line(&[(cx - 6., cy - d), (cx + 6., cy + d)], 1.6, t.ink);
            c.line(&[(cx + d, cy - 6.), (cx - d, cy + 6.)], 1.6, t.ink);
            self.add(None, b, op, name);
        }
        if w >= 340. {
            let bar = r(x + w * 0.5 - 72., a.y + 10., 144., 35.);
            self.canvas.alpha(bar, 17.5, t.ink, 23);
            self.canvas.alpha(
                r(bar.x + 48. * self.motion.space, bar.y, 48., 35.).inset(2.5),
                15.,
                t.bg,
                215,
            );
            for i in 0..3 {
                let cell = r(bar.x + i as f32 * 48., bar.y, 48., 35.);
                let active = i == self.wm.space;
                if !active && self.hot(Op::Space(i)) {
                    self.canvas.alpha(cell.inset(2.5), 15., t.bg, 87);
                }
                self.canvas.center(
                    cell,
                    &format!("{:02}", i + 1),
                    12.,
                    if active { t.accent } else { t.ink },
                    active,
                );
                self.add(
                    None,
                    r(cell.x, cell.y - 4., cell.w, 43.),
                    Op::Space(i),
                    ["작업 공간 1", "작업 공간 2", "작업 공간 3"][i],
                );
            }
        }
        let gap = 12.;
        if a.w >= 890. {
            let usable = w - 3. * gap;
            let apps = usable * 0.287;
            let recent = usable * 0.273;
            let column = (usable - apps - recent) * 0.5;
            self.app_panel(r(x, y, apps, h), t);
            self.recent_panel(r(x + apps + gap, y, recent, h), t);
            self.photo_panel(r(x + w - column * 2. - gap, y, column, h));
            self.status_panel(r(x + w - column, y, column, h), t);
        } else if a.w >= 575. {
            let b = (w - gap) * 0.5;
            if h < 465. {
                self.app_panel(r(x, y, b, h), t);
                self.recent_panel(r(x + b + gap, y, b, h), t);
                return;
            }
            let row = (h - gap) * 0.5;
            self.app_panel(r(x, y, b, row), t);
            self.recent_panel(r(x + b + gap, y, b, row), t);
            self.photo_panel(r(x, y + row + gap, b, row));
            self.status_panel(r(x + b + gap, y + row + gap, b, row), t);
        } else {
            let row = (h - gap) * 0.52;
            self.app_panel(r(x, y, w, row), t);
            self.recent_panel(r(x, y + row + gap, w, h - row - gap), t);
        }
    }
    fn recent_panel(&mut self, a: Rect, t: Theme) {
        card(&mut self.canvas, a, t);
        title(&mut self.canvas, a, t, "최근 글");
        let n = self.posts.len().min(if a.h < 167. { 2 } else { 3 });
        if n == 0 {
            self.canvas
                .center(a, "문서가 없습니다", 13., t.muted, false);
        }
        let bottom = if a.h > 227. { 54. } else { 5. };
        let dy = (a.h - 43. - bottom) / n.max(1) as f32;
        for i in 0..n {
            let p = &self.posts[i];
            let b = r(a.x + 8., a.y + 41. + i as f32 * dy, a.w - 16., dy);
            let z = (dy - 10.).min(41.);
            let cx = b.right() - 14.;
            let cy = b.y + dy * 0.5;
            if self.hot(Op::Result(i)) {
                self.canvas.alpha(b, 8., t.selected, 145);
            }
            let c = &mut self.canvas;
            if let Some(img) = picture(p) {
                cover(c, img, r(b.x + 4., cy - z * 0.5, z, z), 6.);
            }
            let tx = b.x + z + 11.;
            let tw = cx - tx - 12.;
            c.text(
                r(tx, cy - if dy > 50. { 20. } else { 12. }, tw, 24.),
                &p.title,
                12.,
                t.ink,
                false,
            );
            if dy > 50. {
                c.text(
                    r(tx, cy + 2., tw, 18.),
                    p.meta.split('·').next_back().unwrap_or("").trim(),
                    10.5,
                    t.muted,
                    false,
                );
            }
            let pulse = self
                .motion
                .bookmark
                .filter(|(idx, _)| *idx == i)
                .map_or(0., |(_, phase)| (phase * std::f32::consts::PI).sin());
            if pulse > 0. {
                c.alpha(
                    r(cx - 12., cy - 12., 24., 24.),
                    12.,
                    t.accent,
                    (pulse * 56.) as u8,
                );
            }

            let cy = cy - 4. * pulse;
            c.line(
                &[
                    (cx - 5., cy + 7.),
                    (cx - 5., cy - 6.),
                    (cx + 5., cy - 6.),
                    (cx + 5., cy + 7.),
                    (cx, cy + 3.),
                    (cx - 5., cy + 7.),
                ],
                1.4,
                if self.marks[i] { t.accent } else { t.muted },
            );
            if self.marks[i] {
                c.panel(r(cx - 5., cy - 6., 10., 10.), 1., t.accent);
            }
            c.alpha(r(b.x + 4., b.bottom() - 1., b.w - 8., 1.), 0., t.ink, 18);
            self.add(None, r(b.x, b.y, b.w - 32., dy), Op::Result(i), "글 열기");
            self.add(None, r(cx - 18., b.y, 38., dy), Op::Save(i), "책갈피");
        }
        if bottom > 10. {
            let b = r(a.x + 12., a.bottom() - 43., a.w - 24., 32.);
            card(&mut self.canvas, b, t);
            self.canvas.center(b, "모든 문서 보기", 12., t.ink, false);
            self.add(None, b, Op::Documents, "모든 문서 보기");
        }
    }
    fn app_panel(&mut self, a: Rect, t: Theme) {
        card(&mut self.canvas, a, t);
        title(&mut self.canvas, a, t, "앱");
        let list = self.motion.list;
        for i in 0..2 {
            let b = r(a.right() - 135. + i as f32 * 61., a.y + 10., 57., 27.);
            let name = ["고정됨", "앱 목록"][i];
            self.canvas
                .panel(b, 6., if (i == 1) == list { t.selected } else { t.head });
            self.canvas.center(b, name, 11., t.ink, false);
            self.add(
                None,
                r(b.x - 2., b.y - 7., b.w + 4., 41.),
                Op::DashboardTab(5 + i as u8),
                name,
            );
        }
        if matches!(self.menu, 5 | 6) {
            self.scene.apps = Some(compositor::Patch::capture(&self.canvas, a));
        }
        self.app_icons(a, t);
    }
    pub(super) fn app_icons(&mut self, a: Rect, t: Theme) {
        let list = self.motion.list;
        let apps = [
            (4, Op::Launch(PREFS), "설정"),
            (0, Op::Launch(FILES), "파일"),
            (7, Op::Search, "검색"),
            (1, Op::Launch(READER), "뷰어"),
            (2, Op::Launch(TERM), "터미널"),
            (3, Op::Launch(MONITOR), "작업 관리"),
            (11, Op::Saved, "책갈피"),
            (12, Op::Calendar, "캘린더"),
            (9, Op::Focus, "집중"),
        ];
        let cols = if list {
            if a.h >= 268. { 1 } else { 2 }
        } else if a.h >= 253. {
            3
        } else {
            5
        };
        let count = if list { N } else { apps.len() };
        let rows = count.div_ceil(cols);
        let dy = ((a.h - 53.) / rows as f32).min(if list { 68. } else { 110. });
        let dx = (a.w - 12.) / cols as f32;
        for i in 0..count {
            let (id, op, name) = if list {
                (i, Op::Launch(i), APPS[i])
            } else {
                apps[i]
            };
            let b = r(
                a.x + 6. + (i % cols) as f32 * dx,
                a.y + 48. + (i / cols) as f32 * dy,
                dx,
                dy,
            );
            let label = name;
            let remaining;
            let name = if let (Op::Focus, Some(start)) = (op, self.focus_start) {
                remaining = format!("{}분 남음", 25 - (self.minutes + 1440 - start) % 1440);
                &remaining
            } else {
                name
            };
            let hot = self.hot_at(op, b);
            let target = if hot && self.wm.motion { 1. } else { 0. };
            self.animating |= animate(&mut self.motion.apps[i], target, self.motion.rate);
            let hover = self.motion.apps[i];
            let down = self.pressed == Some(op);
            if hot || down || hover > 0. {
                self.canvas.alpha(
                    b.inset(2.),
                    11.,
                    t.selected,
                    if down {
                        225
                    } else if self.wm.motion {
                        (hover * 158.) as u8
                    } else {
                        145
                    },
                );
            }
            if list {
                self.canvas
                    .icon(id, b.x + 18., b.y + dy / 2., (dy - 5.).min(30.));
                self.canvas
                    .text(r(b.x + 38., b.y, dx - 40., dy), name, 12., t.ink, false);
            } else {
                let size = (dx - 13.).min(48.).min(dy - 25.).max(13.);
                let offset = (dy - size - 22.).max(0.) * 0.5;
                let zoom = if down { 0.88 } else { 1. + hover * 0.085 };
                let rise = if down { -1. } else { hover * 3. };
                self.canvas.icon(
                    id,
                    b.x + dx / 2.,
                    b.y + offset + size / 2. + 1. - rise,
                    size * zoom,
                );
                self.canvas.center(
                    r(b.x, b.y + offset + size + 5., dx, 17.),
                    name,
                    11.,
                    t.ink,
                    false,
                );
            }
            self.add(None, b, op, label);
        }
    }

    fn photo_panel(&mut self, a: Rect) {
        let dy = (a.h * 0.32).clamp(78., 116.);
        let b = r(a.x, a.y, a.w, dy);
        cover(&mut self.canvas, &self.photos[2], b, 12.);
        self.canvas.alpha(b, 12., 0xcbf4ff, 106);
        self.canvas.text(
            r(b.x + 14., b.y + 6., b.w - 26., dy * 0.55),
            &self.time,
            21.,
            0x172f3d,
            false,
        );
        self.canvas.text(
            r(b.x + 14., b.y + dy * 0.5, b.w - 25., dy * 0.45),
            &self.date,
            12.,
            0x172f3d,
            false,
        );
        self.add(None, b, Op::Calendar, "오늘 날짜");
        let b = r(a.x, a.y + dy + 12., a.w, a.h - dy - 12.);
        let fade = self.motion.fade;
        let mix = fade * fade * (3. - 2. * fade);
        let offset = self.motion.offset;
        for (id, shift, opacity) in [
            (
                self.motion.previous,
                -self.motion.direction * mix * 34. + offset,
                1.,
            ),
            (
                self.preview,
                self.motion.direction * (1. - mix) * 34. + offset,
                mix,
            ),
        ]
        .into_iter()
        .skip(usize::from(fade >= 1.))
        {
            let img = self
                .posts
                .get(id)
                .and_then(picture)
                .unwrap_or(&self.photos[0]);
            let zoom =
                ((b.w + 2. * shift.abs()) / img.width() as f32).max(b.h / img.height() as f32);
            let (iw, ih) = (img.width() as f32 * zoom, img.height() as f32 * zoom);
            self.canvas.blend_picture(
                img,
                r(
                    b.x + (b.w - iw) * 0.5 + shift,
                    b.y + (b.h - ih) * 0.5,
                    iw,
                    ih,
                ),
                b,
                12.,
                opacity,
            );
        }
        self.canvas.alpha(b, 12., 0x0d2238, 22);
        let controls = r(b.x + 6., b.bottom() - 42., b.w - 12., 36.);
        self.canvas.glass(controls, 10., 0x102138, 135);
        self.canvas.text(
            r(b.x + 15., b.bottom() - 39., b.w - 98., 30.),
            "미리보기",
            13.,
            WHITE,
            true,
        );
        self.add(None, b, Op::Resume, "문서 열기");
        for i in 0..2 {
            let cell = r(b.right() - 86. + i as f32 * 40., b.bottom() - 45., 40., 42.);
            let op = Op::Preview(if i == 0 { -1 } else { 1 });
            if self.hot(op) || self.pressed == Some(op) {
                self.canvas.alpha(
                    cell.inset(5.),
                    8.,
                    WHITE,
                    if self.pressed == Some(op) { 85 } else { 43 },
                );
            }
            self.canvas
                .center(cell, if i == 0 { "‹" } else { "›" }, 21., WHITE, true);
            self.add(
                None,
                cell,
                Op::Preview(if i == 0 { -1 } else { 1 }),
                ["이전 미리보기", "다음 미리보기"][i],
            );
        }
    }
    fn status_panel(&mut self, a: Rect, t: Theme) {
        let b = r(a.x, a.y, a.w, (a.h * 0.32).clamp(86., 116.));
        card(&mut self.canvas, b, t);
        for (j, (op, name, on)) in [
            (Op::Dark, "다크 모드", self.dark),
            (Op::Tile, "자동 배치", self.wm.tiled),
            (Op::Motion, "동작 효과", self.wm.motion),
            (Op::Wallpaper, "배경 변경", false),
        ]
        .into_iter()
        .enumerate()
        {
            let dx = (b.w - 15.) / 2.;
            let sy = (b.h - 12.) / 2.;
            let cell = r(
                b.x + 7.5 + (j % 2) as f32 * dx,
                b.y + 6. + (j / 2) as f32 * sy,
                dx,
                sy,
            );
            self.canvas.alpha(
                cell.inset(2.),
                9.,
                if on { t.selected } else { t.bg },
                if on { 220 } else { 141 },
            );
            if self.hot(op) || self.pressed == Some(op) {
                self.canvas.alpha(
                    cell.inset(2.),
                    9.,
                    t.accent,
                    if self.pressed == Some(op) { 72 } else { 29 },
                );
            }
            self.canvas.center(cell, name, 11.5, t.ink, false);
            self.add(None, cell, op, name);
        }
        let b = r(a.x, b.bottom() + 12., a.w, a.h - b.h - 12.);
        card(&mut self.canvas, b, t);
        title(&mut self.canvas, b, t, "Wasm 시스템");
        let sample = self
            .motion
            .pointer
            .filter(|&(x, y)| b.has(x, y) && y > b.y + 36.)
            .map(|(x, _)| {
                let fraction = ((x - b.x - 14.) / (b.w - 28.)).clamp(0., 1.);
                (fraction * self.samples.len().saturating_sub(1) as f32).round() as usize
            });
        let (kb, events) = sample
            .and_then(|idx| self.samples.get(idx))
            .or_else(|| self.samples.back())
            .copied()
            .unwrap_or_default();
        let dy = (b.h - 40.) / 2.;
        for (i, (name, value, color)) in [
            (
                "선형 메모리",
                format!("{:.1} MiB", kb as f32 / 1024.),
                0x00afea,
            ),
            ("앱 이벤트", format!("{events}건"), 0x9129de),
        ]
        .into_iter()
        .enumerate()
        {
            let y = b.y + 36. + dy * i as f32;
            let c = &mut self.canvas;
            let graph = r(b.x + 12., y, b.w - 24., dy - 6.);
            c.alpha(graph, 9., t.bg, 124);
            c.text(
                r(graph.x + 6., y + 1., graph.w - 12., 20.),
                name,
                11.,
                t.ink,
                false,
            );
            c.text(
                r(graph.x + 6., y + 17., graph.w - 12., 15.),
                &value,
                10.,
                t.muted,
                false,
            );
            let values: Vec<_> = self
                .samples
                .iter()
                .map(|&(mem, ev)| if i == 0 { mem as f32 } else { ev as f32 })
                .collect();
            if values.is_empty() || graph.h < 36. {
                continue;
            }
            let max = values.iter().copied().fold(1_f32, f32::max);
            let base = graph.bottom() - 2.;
            let height = graph.h - 33.;
            let point = |j: usize| {
                let x = graph.x
                    + 2.
                    + j as f32 * (graph.w - 4.) / values.len().saturating_sub(1).max(1) as f32;
                (x, base - values[j] / max * height)
            };
            let mut trace: Vec<_> = (0..values.len()).map(point).collect();
            if trace.len() == 1 {
                trace.push((graph.right() - 2., trace[0].1));
            }
            let mut area = tiny_skia::PathBuilder::new();
            area.move_to(trace[0].0, base);
            for &(x, y) in &trace {
                area.line_to(x, y);
            }
            area.line_to(graph.right() - 2., base);
            area.close();
            if let Some(path) = area.finish() {
                c.fill(&path, color, 43);
            }
            c.line(&trace, 1.8, color);
            let (x, y) = trace[sample.unwrap_or(trace.len() - 1)];
            if sample.is_some() {
                c.alpha(r(x - 0.6, graph.y + 3., 1.2, graph.h - 6.), 0., color, 96);
                c.circle(x, y, 4.5, WHITE);
            }
            c.circle(x, y, if sample.is_some() { 3.2 } else { 2.4 }, color);
        }
        self.add(None, b, Op::Launch(MONITOR), "프로세스 보기");
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_lengths() {
        assert_eq!(days(2024, 2), 29);
        assert_eq!(days(2100, 2), 28);
    }
    #[test]
    fn dashboard_and_dock_fit() {
        for (w, h) in [
            (300., 440.),
            (375., 667.),
            (768., 1024.),
            (1024., 768.),
            (1366., 768.),
            (1920., 1080.),
        ] {
            let a = dashboard_bounds(w, h);
            assert!(a.x >= 0. && a.right() <= w && a.y >= 0. && a.bottom() <= h - 70.);
            for i in 0..DOCK.len() {
                assert!((0.0..w).contains(&dock_x(w, i)));
            }
        }
    }
}
