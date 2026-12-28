//! One-time app chooser for a fresh desktop. Direct links and restored sessions bypass it.
use super::*;
use design::{WHITE, ease};

pub(super) const MENU: u8 = 11;
const KEY: &str = "galpi:welcome:v1";
const APPS_TO_TRY: [(usize, &str, &str); 3] = [
    (READER, "개발 노트 열기", "갈피 OS를 만들며 배운 것들"),
    (GALLERY, "갤러리 열기", "앨범에 담은 풍경과 사진 이야기"),
    (MUSIC, "음악 큐레이션 열기", "노래와 함께 읽는 짧은 글"),
];

impl Desktop {
    pub(super) fn first_home(&mut self) {
        // Only show the guide when the browser can remember it.
        if storage::read(KEY).is_empty() && storage::write(KEY, "seen") {
            self.menu = MENU;
            self.boot = false;
            self.welcome_phase = if self.wm.motion { 0. } else { 1. };
        }
    }

    pub(super) fn welcome_action(&mut self, op: Op) {
        self.focus = None;
        self.hover = None;
        self.pressed = None;
        self.clear_hint();
        self.invalidate();
        match op {
            Op::Launch(READER) => self.navigate("/dev/"),
            Op::Launch(GALLERY) => self.navigate("/gallery/"),
            Op::Launch(MUSIC) => self.navigate("/music/"),
            Op::Menu(5) => self.menu = 5,
            _ => {}
        }
    }
    pub(super) fn welcome_key(&mut self, key: &str, alt: bool) -> bool {
        match (key, alt) {
            ("Escape", _) => self.welcome_action(Op::Menu(5)),
            ("2", true) => self.welcome_action(Op::Launch(READER)),
            ("6", true) => self.welcome_action(Op::Launch(GALLERY)),
            ("7", true) => self.welcome_action(Op::Launch(MUSIC)),
            ("Tab" | "Enter" | " ", false) => return false,
            _ => {}
        }
        true
    }

    pub(super) fn draw_welcome(&mut self) {
        let (w, h) = (self.wm.w, self.wm.h);
        self.add(None, r(0., 0., w, h), Op::Body, "");
        let cx = w / 2.;
        let compact = h < 590.;
        let small = w < 440.;
        let width = (w - 32.).min(478.);
        let row = if compact { 70. } else { 88. };
        let head = if compact { 130. } else { 196. };
        let top = ((h - head - 3. * row - if compact { 80. } else { 112. }) / 2.).round();
        let progress = self.welcome_phase;
        let entry = ease((progress / 0.65).min(1.));
        let settle = ease(((progress - 0.65) / 0.35).clamp(0., 1.));
        let offset = ((1. - settle) * if compact { 6. } else { 14. }).round();
        let panel = r((w - width) / 2., top + head + offset, width, 3. * row + 16.);
        let icon = if compact { 48. } else { 72. };
        let logo_y = top + icon * 0.5 + 6.;
        let c = &mut self.canvas;
        c.alpha(r(0., 0., w, h), 0., 0x071c3b, (170. - 48. * entry) as u8);
        c.icon(
            14,
            cx,
            logo_y + (h * 0.5 - logo_y) * (1. - entry),
            icon * (0.82 + entry * 0.18),
        );
        if progress < 0.65 {
            return;
        }
        let heading = "갈피 OS에 오신 걸 환영해요";
        let title_y = top + offset + if compact { 60. } else { 95. };
        c.center(
            r(0., title_y, w, if compact { 32. } else { 50. }),
            heading,
            if small {
                20.
            } else if compact {
                25.
            } else {
                32.
            },
            WHITE,
            true,
        );
        c.center(
            r(0., title_y + if compact { 32. } else { 50. }, w, 30.),
            "먼저 열어 볼 앱을 선택하세요",
            if small { 14. } else { 16. },
            WHITE,
            false,
        );
        c.shadow(panel, 26.);
        c.glass(panel, 26., 0xe5f4ff, 184);
        c.alpha(panel, 26., 0xf4fbff, 123);
        for (i, (id, name, description)) in APPS_TO_TRY.into_iter().enumerate() {
            let op = Op::Launch(id);
            let b = r(
                panel.x + 8.,
                panel.y + 8. + row * i as f32,
                panel.w - 16.,
                row,
            );
            let y = b.y + row / 2.;
            let down = self.pressed_at(op, b);
            let highlight = self.hover_strength(op, b);
            let c = &mut self.canvas;
            if i > 0 {
                c.alpha(r(b.x + 14., b.y - 0.5, b.w - 28., 1.), 0., 0x20436a, 31);
            }
            if down || highlight > 0. {
                c.alpha(
                    b.inset(if down { 4. } else { 2. }),
                    17.,
                    if down { 0x94d4fc } else { WHITE },
                    if down { 170 } else { (180. * highlight) as u8 },
                );
            }
            let d = if small || compact { 40. } else { 50. };
            let pad = if small { 8. } else { 16. };
            c.icon(
                id,
                b.x + pad + d / 2.,
                y,
                if down && self.wm.motion { d - 3. } else { d },
            );
            let x = b.x + pad + d + if small { 10. } else { 18. };
            let right = b.right() - if small { 28. } else { 98. };
            c.title_line(
                r(x, y - 24., right - x, 26.),
                APPS[id],
                if small { 16. } else { 18. },
                0x102840,
                true,
            );
            c.title_line(
                r(x, y + 2., right - x, 23.),
                description,
                if small { 12. } else { 14. },
                0x415c72,
                false,
            );
            if !small {
                let badge = r(b.right() - 94., y - 13., 56., 26.);
                c.alpha(badge, 8., WHITE, 172);
                c.center(badge, hints::app_key(id), 12., 0x365772, true);
            }
            let arrow = b.right() - if small { 15. } else { 20. };
            c.line(
                &[(arrow - 2., y - 5.), (arrow + 3., y), (arrow - 2., y + 5.)],
                1.8,
                0x456785,
            );
            self.add(None, b, op, name);
        }
        let skip = r(
            cx - 107.,
            panel.bottom() + if compact { 10. } else { 23. },
            214.,
            44.,
        );
        let op = Op::Menu(5);
        let down = self.pressed_at(op, skip);
        let hover = self.hover_strength(op, skip);
        self.canvas.alpha(
            skip,
            22.,
            0x0b2343,
            if down {
                205
            } else {
                (110. + hover * 65.) as u8
            },
        );
        self.canvas
            .center(skip, "건너뛰고 다시 보지 않기", 14., WHITE, true);
        self.add(None, skip, op, "건너뛰고 다시 보지 않기");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(reduced: bool) -> Desktop {
        let mut os = Desktop::new("/", &[], reduced);
        os.first_home();
        os.resize(1024., 768., 1.);
        os.frame(0.);
        os
    }
    #[test]
    fn background_does_not_dismiss_or_persist_a_transient_session() {
        let mut os = fresh(true);
        assert_eq!(os.controls.len(), 4);
        os.pointer(0, 12., 12.);
        os.pointer(2, 12., 12.);
        os.context_menu(12., 12.);
        os.toggle_search();
        os.save_session();
        assert_eq!(os.menu, MENU);
        assert!(os.saved_session.is_empty());
        os.key("Escape", false);
        assert_eq!(os.menu, 5);
        os.save_session();
        assert!(!os.saved_session.is_empty());
    }
    #[test]
    fn chooser_fits_small_screens_and_stops_animating() {
        let mut os = fresh(false);
        assert!(os.pending());
        for (w, h) in [(300., 440.), (768., 1024.), (1440., 900.)] {
            os.resize(w, h, 1.);
            for i in 1..35 {
                os.frame(i as f64 * 17.);
            }
            assert!(!os.pending());
            assert_eq!(os.controls.len(), 4);
            for hit in &os.controls {
                let a = hit.area;
                assert!(a.x >= 0. && a.y >= 0. && a.right() <= w && a.bottom() <= h && a.h >= 44.);
            }
        }
    }
    #[test]
    fn keyboard_can_skip_boot_and_open_the_selected_app() {
        for (id, _, _) in APPS_TO_TRY {
            let mut os = fresh(false);
            os.key(hints::app_key(id).strip_prefix("Alt+").unwrap(), true);
            assert_eq!(os.menu, 0);
            assert!(os.wm.visible(id));
            assert!(!os.boot);
        }
    }
}
