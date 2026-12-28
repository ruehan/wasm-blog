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
pub(super) fn card(c: &mut Canvas, a: Rect, t: Theme) {
    let dark = t.dark;
    let radius = if a.h < 65. { RADIUS } else { CARD_RADIUS };
    c.alpha(a, radius, t.bg, if dark { 150 } else { 132 });
    c.reflection(a, radius, dark);
}
pub(super) fn dashboard_bounds(w: f32, h: f32) -> Rect {
    let width = (w - 24.).min((w * 0.74).clamp(960., 1300.));
    let height = if width >= 890. {
        (width * 0.46).max(460.)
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
        for (id, name) in ["홈 폴더", "개발 노트", "터미널"].into_iter().enumerate() {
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
        let left = menu - step * 0.68;
        let panel = r(left, y - 31., w - 2. * left, 62.);
        self.frosted(panel, WINDOW_RADIUS, t);
        self.quick_button(panel, step, t);
        if w >= 575. {
            let b = r(
                panel.right() - step * 3.05,
                y - size / 2.,
                step * 1.85,
                size,
            );
            let c = &mut self.canvas;
            c.center(
                r(b.x, b.y + 2., b.w, size / 2.),
                &self.time,
                14.,
                t.ink,
                true,
            );
            c.center(
                r(b.x, y, b.w, size / 2. - 1.),
                &format!("{}월 {}일", self.calendar.1, self.calendar.2),
                11.,
                t.muted,
                false,
            );
            self.add(None, b, Op::Calendar, "달력");
            let divider = dock_x(w, DOCK.len() - 1) + step * 0.52;
            self.canvas
                .alpha(r(divider, y - 15., 1., 30.), 0., t.ink, 48);
            if w >= 680. {
                let b = r(divider + 9., b.y, b.x - divider - 9., size);
                if !self.player.names.is_empty() {
                    self.mini_player(b, t);
                } else {
                    let text = self
                        .posts
                        .get(self.selected)
                        .map_or("문서 보기", |p| p.title.as_str());
                    self.canvas.text(
                        r(b.x + 4., b.y + 1., b.w - 6., size / 2.),
                        "최근 글",
                        11.,
                        t.accent,
                        true,
                    );
                    self.canvas.title_line(
                        r(b.x + 4., y - 1., b.w - 6., size / 2.),
                        text,
                        12.,
                        t.ink,
                        false,
                    );
                    self.add(None, b, Op::Resume, "최근 문서 열기");
                }
            }
        }
        if self.canvas.gpu.is_none() && matches!(self.menu, 0 | 5) {
            self.scene.dock = Some(compositor::Patch::capture(
                &self.canvas,
                r(
                    menu - step * 1.5,
                    h - 104.,
                    step * (DOCK.len() as f32 + 2.),
                    104.,
                ),
            ));
        }
        self.dock_icons(t);
        self.draw_preview(t);
        if !self.preview_visible() && w < 680. && !self.player.names.is_empty() && self.menu == 0 {
            let b = r((w - 216.) / 2., h - 111., 216., 39.);
            self.canvas.panel(b, 13., t.head);
            self.mini_player(b, t);
        }
    }
    pub(super) fn dock_icons(&mut self, t: Theme) {
        let (w, h) = (self.wm.w, self.wm.h);
        let step = dock_step(w);
        let size = step * 0.82;
        let y = h - 35.;
        for (i, op) in self.dock_order().into_iter().enumerate() {
            let x = dock_x(w, i);
            let a = r(x - step / 2., y - 32., step, 64.);
            let active = match op {
                Op::Dock(n) => self.wm.visible(n) && self.wm.front == n,
                _ => self.menu == 5,
            };
            let lift = self.lift[i];
            let down = self.pressed_at(op, a);
            if self.explorer.dragging()
                && let Some((px, py)) = self.motion.pointer
                && a.has(px, py)
            {
                let color = if self.dock_accepts_file(op, a) {
                    t.accent
                } else {
                    t.danger()
                };
                self.canvas.alpha(
                    r(x - step * 0.48, y - step * 0.48, step * 0.96, step * 0.96),
                    12.,
                    color,
                    108,
                );
            }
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
            self.canvas.icon(
                match op {
                    Op::Dock(id) => id,
                    _ => 14,
                },
                x,
                y,
                size,
            );
            if active || self.hot_at(op, a) {
                self.canvas.alpha(
                    b,
                    size * ICON_CURVE,
                    if down { t.ink } else { WHITE },
                    if down { 45 } else { 24 },
                );
            }
            if active {
                self.canvas.panel(r(x - 7., h - 9., 14., 3.), 1.5, t.accent);
            }
            if !self.preview_visible()
                && !down
                && self.hot_at(op, a)
                && (!self.wm.motion || lift > 0.91)
            {
                let label = match op {
                    Op::Dock(id) => APPS[id],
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
                && !active
                && self.kernel.info(n).is_some()
            {
                self.canvas.circle(x, h - 7.5, 1.8, t.muted);
            }
            self.add(
                None,
                a,
                op,
                [
                    "대시보드",
                    "파일 열기",
                    "개발 노트 열기",
                    "터미널 열기",
                    "작업 관리자 열기",
                    "시스템 설정 열기",
                    "갤러리 열기",
                    "음악 큐레이션 열기",
                    "프로필 열기",
                    "포트폴리오 열기",
                ][if let Op::Dock(id) = op { id + 1 } else { i }],
            );
        }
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
