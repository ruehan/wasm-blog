use super::*;
use design::*;
const INK: u32 = 0x101727;
const SHORTCUTS: [&str; 3] = ["홈 폴더", "문서", "터미널"];
const SPACES: [&str; 3] = ["작업 공간 1", "작업 공간 2", "작업 공간 3"];
impl Desktop {
    pub(super) fn icon_area(&self, id: usize) -> Rect {
        let (x, y) = self.icons[id].unwrap_or((
            13.,
            if self.wm.w >= 670. { 15. } else { 48. } + id as f32 * 98.,
        ));
        r(
            x.clamp(0., self.wm.w - 88.),
            y.clamp(if self.wm.w >= 670. { 4. } else { 38. }, self.wm.h - 176.),
            88.,
            86.,
        )
    }
    pub(super) fn shortcuts(&mut self) {
        for (id, name) in SHORTCUTS.into_iter().enumerate() {
            let area = self.icon_area(id);
            let op = Op::DeskIcon(id);
            self.add(None, area, op, name);
            if self.selection == Some(id) || self.hot(op) {
                self.canvas.alpha(
                    area,
                    10.,
                    0xbadfff,
                    if self.selection == Some(id) { 66 } else { 31 },
                );
            }
            let c = &mut self.canvas;
            c.icon([0, 6, 2][id], area.x + 44., area.y + 29., 51.);
            c.center(r(area.x, area.y + 58., 88., 24.), name, 13., 0x283d6a, true);
            c.center(r(area.x, area.y + 57., 88., 24.), name, 13., WHITE, true);
        }
    }
    pub(super) fn shell(&mut self, t: Theme) {
        let (w, h) = (self.wm.w, self.wm.h);
        let wide = w >= 670.;
        let bw = if wide { w - 28. } else { (w - 12.).min(390.) };
        let bar = r((w - bw) * 0.5, h - 77., bw, 64.);
        self.frosted(bar, DOCK_RADIUS);
        let cy = bar.y + 32.;
        let (sx, sy) = if wide { (110., cy) } else { (58., 24.) };
        if !wide {
            self.frosted(r(12., 7., 92., 34.), 16.);
            self.frosted(r(w - 116., 7., 104., 34.), 16.);
        } else {
            self.canvas.alpha(r(81., cy - 15., 1., 30.), 0., t.ink, 40);
        }
        for (id, name) in SPACES.into_iter().enumerate() {
            let x = sx
                + if wide {
                    id as f32 * 29.
                } else {
                    (id as f32 - 1.) * 28.
                };
            let active = self.wm.space == id;
            let used = self
                .wm
                .windows
                .iter()
                .any(|win| win.space == id && win.state == State::Open);
            let fill = if active { 0x237df2 } else { t.ink };
            self.canvas.alpha(
                r(x - 11., sy - 8., 22., 16.),
                4.,
                fill,
                if active {
                    240
                } else if self.hot(Op::Space(id)) {
                    90
                } else {
                    40
                },
            );
            if active || used {
                self.canvas.alpha(
                    r(x - 7., sy - 4., 10., 8.),
                    2.,
                    if active { WHITE } else { fill },
                    190,
                );
            }
            self.add(None, r(x - 13., sy - 15., 26., 30.), Op::Space(id), name);
        }
        let (tx, ty) = if wide { (w - 126., cy) } else { (w - 91., 24.) };
        let c = &mut self.canvas;
        if wide {
            c.alpha(r(tx + 26., ty - 15., 1., 30.), 0., t.ink, 39);
            let short = self.date.split("  ").next().unwrap_or_default();
            c.center(
                r(tx + 32., ty - 19., 70., 20.),
                &self.time,
                14.,
                t.ink,
                true,
            );
            c.center(r(tx + 32., ty, 70., 19.), short, 11., t.ink, false);
        } else {
            c.center(
                r(tx + 14., ty - 13., 61., 26.),
                &self.time,
                14.,
                t.ink,
                true,
            );
        }
        for j in 0..2 {
            let y = ty - 4. + 8. * j as f32;
            c.line(&[(tx - 8., y), (tx + 8., y)], 1.7, t.ink);
            c.circle(tx + if j == 0 { -3. } else { 3. }, y, 2.8, t.ink);
        }
        self.add(
            None,
            r(tx - 16., ty - 18., if wide { 116. } else { 88. }, 36.),
            Op::Menu(2),
            "제어 센터",
        );
        if wide && w > 740. {
            let x = tx - 43.;
            self.canvas.circle(x, ty, 4.4, t.ink);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                self.canvas
                    .circle(x + 8. * a.cos(), ty + 8. * a.sin(), 1.15, t.ink);
            }
            self.add(None, r(x - 17., ty - 18., 34., 36.), Op::Dark, "테마 전환");
        }
        let labels = [
            "모든 앱",
            "파일 열기",
            "문서 뷰어 열기",
            "터미널 열기",
            "작업 관리자 열기",
            "시스템 설정 열기",
        ];
        let step = (w / 6.65).min(61.);
        for (i, op) in DOCK.into_iter().enumerate() {
            let x = dock_x(w, i);
            let lift = if self.wm.motion { self.lift[i] } else { 0. };
            let size = step * if i == 0 { 0.65 } else { 0.76 } + lift * 9.;
            let y = bar.y + 30. - lift * 10.;
            self.canvas.icon([7, 0, 1, 2, 3, 4][i], x, y, size);
            if i > 0 && self.kernel.info(i - 1).is_some() {
                let focused = self.wm.front == i - 1 && self.wm.open(i - 1);
                let width = if focused { 13. } else { 4. };
                self.canvas.panel(
                    r(x - width * 0.5, bar.bottom() - 8., width, 3.5),
                    2.,
                    if focused { 0x1370e8 } else { t.muted },
                );
            }
            if self.hot(op) && self.menu == 0 && !self.wm.mobile {
                let tip = r((x - 53.).clamp(3., w - 109.), bar.y - 46., 106., 29.);
                self.canvas.alpha(tip, 9., INK, 240);
                self.canvas.center(
                    tip,
                    if i == 0 { "모든 앱" } else { APPS[i - 1] },
                    13.,
                    WHITE,
                    true,
                );
            }
            self.add(None, r(x - step * 0.5, bar.y, step, bar.h), op, labels[i]);
        }
        if self.menu == 0 {
            return;
        }
        self.hits.clear();
        self.add(None, r(0., 0., w, h), Op::None, "");
        if self.menu == 1 {
            let width = 420_f32.min(w - 16.);
            let a = r(
                if wide { 14. } else { (w - width) * 0.5 },
                h - 347.,
                width,
                258.,
            );
            self.frosted(a, 22.);
            self.canvas.text(
                r(a.x + 21., a.y + 4., 180., 43.),
                "애플리케이션",
                15.,
                t.ink,
                true,
            );
            self.canvas
                .alpha(r(a.x + 16., a.y + 46., width - 32., 1.), 0., t.ink, 45);
            for (idx, name) in APPS.into_iter().chain(["바탕화면 보기"]).enumerate() {
                let op = if idx == N {
                    Op::Desktop
                } else {
                    Op::Launch(idx)
                };
                let cell = (width - 20.) / 3.;
                let area = r(
                    a.x + 10. + cell * (idx % 3) as f32,
                    a.y + 54. + (idx / 3) as f32 * 96.,
                    cell,
                    94.,
                );
                if self.hot(op) {
                    self.canvas.alpha(area, 12., t.ink, 20);
                }
                self.canvas.icon(
                    if idx == N { 8 } else { idx },
                    area.x + cell * 0.5,
                    area.y + 32.,
                    44.,
                );
                self.canvas
                    .center(r(area.x, area.y + 57., cell, 26.), name, 13., t.ink, true);
                self.add(None, area, op, name);
            }
            return;
        }
        let quick = self.menu == 2;
        let entries = if quick {
            vec![
                (Op::Dark, "다크 모드", Some(self.dark)),
                (Op::Motion, "애니메이션", Some(self.wm.motion)),
                (Op::Tile, "자동 타일링", Some(self.wm.tiled)),
                (Op::Launch(PREFS), "시스템 설정", None),
                (Op::Launch(MONITOR), "작업 관리자", None),
                (Op::Reboot, "다시 시작", None),
            ]
        } else {
            vec![
                (Op::Documents, "문서 폴더 열기", None),
                (Op::Launch(TERM), "터미널 열기", None),
                (Op::Align, "아이콘 정렬", None),
                (Op::Reset, "창 정돈", None),
                (Op::Wallpaper, "배경화면 변경", None),
                (Op::Launch(PREFS), "시스템 설정", None),
            ]
        };
        let (x, y) = if quick {
            (w - 249., if wide { h - 344. } else { 51. })
        } else {
            (self.context.0.min(w - 245.), self.context.1.min(h - 265.))
        };
        self.frosted(r(x, y, 235., 254.), 17.);
        for (idx, (op, title, on)) in entries.into_iter().enumerate() {
            let a = r(x + 8., y + 7. + idx as f32 * 40., 219., 39.);
            if self.hot(op) {
                self.canvas.alpha(a, 9., t.ink, 20);
            }
            self.canvas
                .text(r(a.x + 12., a.y, 159., a.h), title, 14., t.ink, true);
            if let Some(v) = on {
                self.canvas.toggle(a.right() - 31., a.y + 19., v);
            }
            self.add(None, a, op, title);
        }
    }
}
