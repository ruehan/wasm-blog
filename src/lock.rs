//! Temporary visual cover. Only public inbox entries are drawn over the wallpaper.
use super::*;
use design::*;
use notifications::Action::Open;

#[derive(Default)]
pub(super) struct Screen {
    pub active: bool,
    pub startup: bool,
    drag: Option<(f32, f32)>,
    pull: f32,
    leaving: bool,
    progress: f32,
    pending: Option<usize>,
}

pub(super) fn padlock(c: &mut Canvas, x: f32, y: f32, color: u32) {
    let arc: [_; 13] = std::array::from_fn(|i| {
        let a = std::f32::consts::PI * i as f32 / 12.;
        (x + 4.5 * a.cos(), y - 3. - 5. * a.sin())
    });
    c.line(&arc, 1.9, color);
    c.panel(r(x - 7., y - 3.5, 14., 11.), 3., color);
}

#[wasm_bindgen]
impl Desktop {
    pub fn startup_shade(&self) -> f32 {
        if self.lock.startup {
            1. - self.lock.progress.powi(2)
        } else {
            0.
        }
    }
}

impl Desktop {
    pub(super) fn home_cover(&mut self, restored: bool) {
        if !restored {
            self.first_home();
        }
        self.lock_screen();
        self.lock.startup = true;
    }

    pub(super) fn lock_screen(&mut self) {
        self.toast = Default::default();
        self.lock = Screen {
            active: true,
            ..Default::default()
        };
        self.explorer.cancel();
        self.boot = false;
        self.wm.end(true);
        self.motion.drag = None;
        self.clear_preview();
        self.icon_drag = None;
        self.swipe = None;
        self.hover = None;
        self.focus = None;
        self.pressed = None;
        if self.menu == 3 {
            self.menu = 0;
        }
        self.invalidate();
    }

    pub(super) fn lock_click(&mut self, op: Op) {
        if self.lock.leaving {
            return;
        }
        self.lock.pending = match op {
            Op::Language => {
                self.language_change = true;
                self.invalidate();
                return;
            }
            Op::Unlock => None,
            Op::Notice(Open(i)) => Some(i),
            _ => return,
        };
        self.lock.leaving = true;
        self.lock.drag = None;
        self.pressed = None;
        self.focus = None;
        self.hover = None;
        self.invalidate();
    }

    pub(super) fn lock_pointer(&mut self, phase: u8, op: Option<Op>, x: f32, y: f32) {
        if self.lock.leaving {
            return;
        }
        let op = if self.lock.startup && op.is_none() && phase != 1 {
            Some(Op::Unlock)
        } else {
            op
        };
        if self.hover != op {
            self.hover = op;
            self.invalidate();
        }
        match phase {
            0 => {
                self.lock.drag = Some((x, y));
                self.pressed = op;
            }
            1 => {
                if let Some((sx, sy)) = self.lock.drag {
                    if (sx - x).hypot(sy - y) > 10. {
                        self.pressed = None;
                    }
                    if self.wm.motion {
                        self.lock.pull = (sy - y).clamp(0., 120.) * 0.6;
                        self.invalidate();
                    }
                }
            }
            2 | 3 => {
                let pressed = self.pressed.take();
                let Some((sx, sy)) = self.lock.drag.take() else {
                    return;
                };
                if phase == 2 && sy - y >= 48. && sy - y > (sx - x).abs() {
                    self.lock_click(Op::Unlock);
                } else {
                    self.lock.pull = 0.;
                    if phase == 2
                        && op == pressed
                        && (sx - x).hypot(sy - y) < 10.
                        && let Some(action) = op
                    {
                        self.lock_click(action);
                    }
                    self.invalidate();
                }
            }
            _ => {}
        }
    }

    pub(super) fn lock_frame(&mut self, dt: f32) -> bool {
        if self.lock.leaving {
            self.lock.progress += if self.wm.motion { dt / 255. } else { 1. };
            if self.lock.progress >= 1. {
                let pending = self.lock.pending;
                self.lock = Screen::default();
                if let Some(i) = pending {
                    self.menu = notifications::MENU;
                    self.notice_action(Open(i));
                }
                self.invalidate();
                return false;
            }
        }
        self.animating = self.lock.leaving;
        self.dirty = false;
        self.draw();
        true
    }

    fn draw_home_cover(&mut self, all: Rect) {
        let (w, h) = (all.w, all.h);
        let cx = w * 0.5;
        let t = self.lock.progress;
        let dy = self.lock.pull + h * t * t;
        let size = (h * 0.132).min(w * 0.245).min(128.);
        let y = h * 0.182 - dy;
        let bottom = h - (h * 0.106).clamp(48., 115.) - dy;
        let hot = self.hot(Op::Unlock);
        let shade = if self.live_circuit && self.circuit_state() != 0 {
            94.
        } else {
            157.
        };
        let c = &mut self.canvas;
        c.alpha(all, 0., 0x061931, (shade * (1. - t * t)) as u8);
        padlock(c, cx, y - size * 0.59 - 16., 0xcdeef6);
        c.center(
            r(0., y - size * 0.55, w, size * 1.1),
            &self.time,
            size,
            WHITE,
            true,
        );
        c.center(
            r(0., y + size * 0.52, w, 30.),
            &self.date,
            17.,
            WHITE,
            false,
        );
        let button = r(cx - 22., bottom - 28., 44., 44.);
        c.alpha(button, 22., WHITE, if hot { 85 } else { 38 });
        c.reflection(button, 22., true);
        c.line(
            &[
                (cx - 7., bottom - 3.),
                (cx, bottom - 10.),
                (cx + 7., bottom - 3.),
            ],
            2.1,
            WHITE,
        );
        c.center(
            r(0., bottom + 21., w, 26.),
            if w < 600. {
                tr!("탭하거나 위로 쓸어 올려 시작", "Tap or swipe up to start")
            } else {
                tr!(
                    "클릭하거나 Enter를 눌러 시작",
                    "Click or press Enter to start"
                )
            },
            14.,
            WHITE,
            true,
        );
        self.add(
            None,
            r(cx - 115., bottom - 30., 230., 78.),
            Op::Unlock,
            tr!("잠금 해제", "Unlock"),
        );
        let language = r(w - 108., 20., 88., 40.);
        let label = tr!("English", "한국어");
        let hot = self.hot(Op::Language);
        self.canvas
            .alpha(language, 20., WHITE, if hot { 88 } else { 42 });
        self.canvas.center(language, label, 15., WHITE, true);
        self.add(None, language, Op::Language, label);
    }
    pub(super) fn draw_lock(&mut self) {
        let (w, h) = (self.wm.w, self.wm.h);
        let all = r(0., 0., w, h);
        self.gpu_layer(N + 3, all);
        if self.lock.startup {
            self.draw_home_cover(all);
            return;
        }
        let p = self.lock.progress.powi(3);
        let dy = self.lock.pull + p * h;
        let cx = w * 0.5;
        let c = &mut self.canvas;
        c.glass(all, 0., 0x081c37, ((1. - p) * 102.) as u8);
        let size = (h * 0.134).min(w * 0.25).min(120.);
        let top = h * 0.22 - dy;
        padlock(c, cx, top - size * 0.55 - 22., WHITE);
        c.center(
            r(0., top - size * 0.55, w, size * 1.1),
            &self.time,
            size,
            WHITE,
            true,
        );
        c.center(
            r(0., top + size * 0.55, w, 32.),
            &self.date,
            18.,
            WHITE,
            false,
        );
        let bottom = h - (h * 0.08).clamp(36., 85.) - 46. - dy;
        let button = r(cx - 82., bottom, 164., 46.);
        let hot = self.hot(Op::Unlock);
        let c = &mut self.canvas;
        c.alpha(button, 23., WHITE, if hot { 255 } else { 222 });
        let ink = 0x142e49;
        c.line(
            &[
                (cx - 52., bottom + 25.),
                (cx - 46., bottom + 19.),
                (cx - 40., bottom + 25.),
            ],
            2.,
            ink,
        );
        c.center(
            r(cx - 34., bottom, 96., 46.),
            tr!("잠금 해제", "Unlock"),
            15.,
            ink,
            true,
        );
        c.center(
            r(0., bottom + 49., w, 25.),
            tr!("위로 쓸어 올리거나 Enter", "Swipe up or press Enter"),
            12.,
            WHITE,
            false,
        );
        self.add(None, button, Op::Unlock, tr!("잠금 해제", "Unlock"));

        let width = (w - 32.).min(424.);
        let left = cx - width / 2.;
        let count = if h >= 540. && self.inbox.preview(1).is_some() {
            2
        } else {
            1
        };
        let start = bottom - 68. * count as f32 - (h * 0.09).clamp(16., 96.);
        for i in 0..count {
            let Some((icon, kind, title, unread)) = self.inbox.preview(i) else {
                break;
            };
            let op = Op::Notice(Open(i));
            let y = start + i as f32 * 68.;
            let a = r(left, y, width, 61.);
            if a.bottom() < 0. {
                continue;
            }
            let hot = self.hot(op);
            let c = &mut self.canvas;
            if i == 0 {
                c.text(
                    r(left + 9., y - 32., width, 28.),
                    tr!("최근 업데이트", "Latest updates"),
                    13.,
                    WHITE,
                    true,
                );
            }
            c.alpha(a, 18., WHITE, if hot { 242 } else { 201 });
            c.icon(icon, left + 31., y + 30., 34.);
            c.text(
                r(left + 59., y + 7., width - 85., 20.),
                kind,
                12.,
                0x36516b,
                false,
            );
            c.title_line(
                r(left + 59., y + 25., width - 85., 25.),
                title,
                15.,
                ink,
                true,
            );
            if unread {
                c.circle(a.right() - 17., y + 30., 4., 0x0078ec);
            }
            self.add(None, a, op, tr!("최근 업데이트 열기", "Open update"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_cover_does_not_launch_the_item_under_the_pointer() {
        for reduced in [true, false] {
            let mut os = Desktop::new("/", &[], reduced);
            os.resize(1280., 800., 1.);
            os.clock(2026, 12, 30, 9, 41, 3);
            os.home_cover(false);
            os.circuit_ready(true);
            os.frame(1.);
            assert_eq!(os.count(), 2);
            assert_eq!(os.label(0), "잠금 해제");
            assert_eq!(os.label(1), "English");
            os.touch(0, 1210., 40.);
            os.touch(2, 1210., 40.);
            assert!(os.take_language_change());
            assert!(!os.take_language_change());
            assert!(os.lock.active && !os.lock.leaving);
            assert_eq!(os.circuit_state() >> 2, if reduced { 0 } else { 30 });
            os.touch(0, 70., 350.);
            os.touch(2, 70., 350.);
            for n in 1..24 {
                os.frame(16. * n as f64);
            }
            assert!(!os.lock.active);
            assert_eq!(os.startup_shade(), 0.);
            assert_eq!(os.address(), "/");
            assert!(os.count() > 1);
        }
    }
    #[test]
    fn restored_home_unlocks_to_the_existing_window() {
        let mut os = Desktop::new("/profile/", &[], true);
        os.resize(900., 700., 1.);
        os.home_cover(true);
        os.frame(1.);
        os.key("Enter", false);
        os.frame(20.);
        assert_eq!(os.address(), "/profile/");
        assert!(!os.lock.active);
    }

    #[test]
    fn cover_blocks_background_commands_and_preserves_app() {
        let mut os = Desktop::new("/dev/", &[], true);
        os.resize(300., 440., 1.);
        os.clock(2026, 12, 28, 10, 15, 1);
        let address = os.address();
        let front = os.wm.front;
        os.key("L", true);
        os.frame(1.);
        assert_eq!(os.label(0), "잠금 해제");
        assert!(os.description().contains("10:15"));
        assert!(!os.accepts_text());
        assert!(!os.key("Tab", false));
        os.toggle_search();
        os.context_menu(50., 30.);
        os.key("W", true);
        os.key("Escape", false);
        assert_eq!(os.menu, 0);
        os.pointer(0, 120., 340.);
        os.pointer(3, 120., 200.);
        assert!(os.lock.active);
        os.pointer(0, 120., 340.);
        os.pointer(2, 120., 200.);
        os.frame(17.);
        assert!(!os.lock.active);
        assert_eq!(os.address(), address);
        assert_eq!(os.wm.front, front);
    }

    #[test]
    fn keyboard_opens_selected_update_after_animation() {
        let mut os = Desktop::new("/", b"\x0a\0\0\0posts/a.md\x03\0\0\0# A", false);
        os.resize(400., 660., 1.);
        os.key("L", true);
        os.frame(0.);
        assert!(!os.pending());
        os.highlight(1);
        os.key("Enter", false);
        os.frame(16.);
        assert!(os.lock.active && os.pending());
        for n in 2..22 {
            os.frame(16. * n as f64);
        }
        assert!(!os.lock.active);
        assert_eq!(os.address(), "/posts/a/");
    }
}
