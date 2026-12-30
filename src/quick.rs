use super::*;
use design::*;

fn brightness_at(a: Rect, x: f32) -> u8 {
    (25. + 75. * ((x - a.x - 10.) / (a.w - 20.)).clamp(0., 1.)).round() as u8
}

impl Desktop {
    pub(super) fn brightness_pointer(&mut self, phase: u8, hit: Option<Hit>, x: f32) -> bool {
        if phase == 0 && hit.is_some_and(|b| b.op == Op::Brightness) {
            self.pressed = Some(Op::Brightness);
        }
        if self.pressed != Some(Op::Brightness) {
            return false;
        }
        if phase <= 2
            && let Some(b) = self.hits.iter().find(|b| b.op == Op::Brightness)
        {
            self.brightness = brightness_at(b.area, x);
        }
        if phase >= 2 {
            self.pressed = None;
        }
        self.invalidate();
        true
    }

    pub(super) fn brightness_key(&mut self, key: &str) -> bool {
        self.brightness = match key {
            "ArrowLeft" | "ArrowDown" => (self.brightness - 5).max(25),
            "ArrowRight" | "ArrowUp" => (self.brightness + 5).min(100),
            "Home" => 25,
            "End" => 100,
            _ => return false,
        };
        self.invalidate();
        true
    }

    pub(super) fn quick_button(&mut self, panel: Rect, step: f32, t: Theme) {
        let x = panel.right() - step * 0.68;
        let y = panel.y + panel.h / 2.;
        let op = Op::Menu(2);
        let b = r(x - step / 2., panel.y, step, panel.h);
        let d = (step * 0.86).min(44.);
        let active = self.menu == 2;
        let color = if active { t.accent } else { t.ink };
        let hot = self.hot_at(op, b);
        let c = &mut self.canvas;
        c.alpha(
            r(x - d / 2., y - d / 2., d, d),
            d * 0.34,
            if active { t.selected } else { t.bg },
            if hot || active { 225 } else { 120 },
        );
        for sign in [-1., 1.] {
            let cy = y + sign * d * 0.1;
            c.panel(
                r(x - d * 0.24, cy - d * 0.065, d * 0.48, d * 0.13),
                d * 0.065,
                color,
            );
            c.circle(x + sign * d * 0.16, cy, d * 0.045, t.bg);
        }
        if self.focus_start.is_some() {
            c.circle(x + d * 0.38, y - d * 0.38, 3.5, t.accent);
        }
        self.add(
            None,
            b,
            op,
            tr!("빠른 설정 열기/닫기", "Toggle quick settings"),
        );
    }

    pub(super) fn quick_panel(&mut self, t: Theme) {
        let (w, h) = (self.wm.w, self.wm.h);
        let width = (w - 20.).min(354.);
        let height = (h - 86.).min(396.);
        let right = w - dock_x(w, 0) + dock_step(w) * 0.68;
        let a = r(
            (right - width).clamp(10., w - width - 10.),
            h - height - 76.,
            width,
            height,
        );
        self.popup_surface(a, t, Self::paint_quick_panel);
    }
    fn paint_quick_panel(&mut self, a: Rect, t: Theme) {
        let height = a.h;
        self.frosted(a, WINDOW_RADIUS, t);
        self.add(None, a, Op::Body, "");
        let x = a.x + 14.;
        let width = a.w - 28.;
        let c = &mut self.canvas;
        c.text(
            r(x + 6., a.y + 7., width - 94., 44.),
            tr!("빠른 설정", "Quick settings"),
            18.,
            t.ink,
            true,
        );
        let lock = r(a.right() - 99., a.y + 6., 44., 44.);
        let prefs = r(a.right() - 55., a.y + 6., 44., 44.);
        lock::padlock(c, lock.x + 22., lock.y + 22., t.ink);
        c.icon(PREFS, prefs.x + 22., prefs.y + 22., 28.);
        let language = r(a.right() - 165., a.y + 6., 66., 44.);
        let label = tr!("English", "한국어");
        c.center(language, label, 14., t.ink, true);
        self.add(None, language, Op::Language, label);
        self.add(None, lock, Op::Lock, tr!("화면 잠금", "Lock screen"));
        self.add(
            None,
            prefs,
            Op::Launch(PREFS),
            tr!("시스템 설정", "Settings"),
        );
        let row = (height - 204.) / 2.;
        let col = (width + 8.) / 2.;
        for (i, (op, name, on)) in [
            (Op::Dark, tr!("다크 모드", "Dark mode"), self.dark),
            (
                Op::Focus,
                tr!("집중 타이머", "Focus timer"),
                self.focus_start.is_some(),
            ),
            (Op::Motion, tr!("애니메이션", "Motion"), self.wm.motion),
            (Op::Tile, tr!("자동 타일링", "Auto tile"), self.wm.tiled),
        ]
        .into_iter()
        .enumerate()
        {
            let b = r(
                x + (i % 2) as f32 * col,
                a.y + 53. + (i / 2) as f32 * row,
                col - 8.,
                row - 8.,
            );
            self.control_surface(b, op, Tone::toggle(on), t);
            let c = &mut self.canvas;
            let cy = b.y + b.h / 2.;
            let cx = b.x + 24.;
            c.circle(cx, cy, 16., if on { t.accent } else { t.line });
            let ink = if on { t.on_accent() } else { t.ink };
            if op == Op::Focus {
                c.circle(cx, cy, 8., ink);
                c.circle(cx, cy, 6., if on { t.accent } else { t.line });
                c.line(&[(cx, cy - 4.), (cx, cy), (cx + 3., cy + 2.)], 1.6, ink);
            } else {
                c.quick_symbol(op, cx, cy, ink);
            }
            let status = if op == Op::Focus {
                self.focus_start.map_or_else(
                    || tr!("25분", "25 min").to_owned(),
                    |s| {
                        tr_fmt!(
                            "{}분 남음",
                            "{} min left",
                            25 - (self.minutes + 1440 - s) % 1440
                        )
                    },
                )
            } else if on {
                tr!("켜짐", "On").into()
            } else {
                tr!("꺼짐", "Off").into()
            };
            c.text(
                r(b.x + 47., cy - 22., b.w - 49., 23.),
                name,
                13.,
                t.ink,
                true,
            );
            c.text(
                r(b.x + 47., cy + 1., b.w - 49., 21.),
                &status,
                12.,
                t.muted,
                false,
            );
            self.add(None, b, op, name);
        }
        let bar = r(x, a.bottom() - 150., width, 62.);
        let cy = bar.y + 31.;
        let c = &mut self.canvas;
        c.alpha(bar, 18., t.bg, 185);
        c.circle(x + 25., cy, 5., t.ink);
        for i in 0..8 {
            let angle = i as f32 * std::f32::consts::FRAC_PI_4;
            let point = |d: f32| (x + 25. + d * angle.cos(), cy + d * angle.sin());
            c.line(&[point(7.), point(10.)], 1.6, t.ink);
        }
        let track = r(x + 40., cy - 24., width - 94., 48.);
        let length = track.w - 20.;
        let fill = (self.brightness - 25) as f32 / 75. * length;
        let start = track.x + 10.;
        c.alpha(r(start, cy - 4., length, 8.), 4., t.ink, 36);
        if fill > 0. {
            c.panel(r(start, cy - 4., fill, 8.), 4., t.accent);
        }
        c.circle(start + fill, cy, 11., t.accent);
        c.circle(start + fill, cy, 8., t.on_accent());
        c.center(
            r(bar.right() - 55., bar.y, 51., bar.h),
            &format!("{}%", self.brightness),
            13.,
            t.ink,
            true,
        );
        self.add(None, track, Op::Brightness, tr!("화면 밝기", "Brightness"));
        for (i, (op, title)) in [
            (Op::Wallpaper, tr!("배경 변경", "Wallpaper")),
            (Op::Calendar, tr!("달력", "Calendar")),
            (Op::Launch(MONITOR), tr!("작업 관리자", "Task Manager")),
            (Op::Reboot, tr!("다시 시작", "Restart")),
        ]
        .into_iter()
        .enumerate()
        {
            let b = r(x + width * i as f32 / 4., a.bottom() - 81., width / 4., 72.);
            let cx = b.x + b.w / 2.;
            let cy = b.y + 23.;
            let icon = r(cx - 20., cy - 20., 40., 40.);
            self.control_surface(icon, op, Tone::toggle(self.hot_at(op, b)), t);
            let c = &mut self.canvas;
            match op {
                Op::Calendar => c.icon(12, cx, cy, 23.),
                Op::Launch(id) => c.icon(id, cx, cy, 23.),
                _ => c.quick_symbol(op, cx, cy, t.ink),
            }
            c.center(r(b.x, b.y + 44., b.w, 24.), title, 11., t.ink, false);
            self.add(None, b, op, title);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_drag_clamps_and_stops_on_release() {
        let mut os = Desktop::new("/", &[], true);
        os.resize(300., 440., 1.);
        os.frame(0.);
        os.key("Q", true);
        os.frame(16.);
        let index = os
            .controls
            .iter()
            .position(|b| b.op == Op::Brightness)
            .unwrap();
        let a = os.controls[index].area;
        os.pointer(0, a.x + 10., a.y + 22.);
        assert_eq!(os.brightness(), 25);
        os.pointer(1, 400., 30.);
        assert_eq!(os.brightness(), 100);
        os.pointer(2, -1., 30.);
        os.pointer(1, 299., 30.);
        assert_eq!(os.brightness(), 25);
        os.highlight(index as i32);
        os.key("ArrowRight", false);
        assert_eq!(os.brightness(), 30);
        os.key("End", false);
        assert_eq!(os.brightness(), 100);
        os.key("Escape", false);
        assert_eq!(os.menu, 0);
    }

    #[test]
    fn focus_crosses_midnight_without_closing_controls() {
        let mut os = Desktop::new("/", &[], true);
        os.resize(768., 1024., 1.);
        os.frame(0.);
        os.clock(2026, 12, 28, 23, 50, 1);
        os.key("Q", true);
        os.frame(16.);
        let index = os.controls.iter().position(|b| b.op == Op::Focus).unwrap();
        os.activate(index);
        assert_eq!(os.menu, 2);
        os.clock(2026, 12, 29, 0, 14, 2);
        assert!(os.focus_start.is_some());
        os.frame(32.);
        os.clock(2026, 12, 29, 0, 15, 2);
        assert!(os.focus_start.is_none());
    }
}
