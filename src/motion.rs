use super::*;
use design::transition;

#[derive(Default)]
pub(super) struct Motion {
    pub activation: [f32; N],
    pub origin: Option<Hit>,
    pub hover_level: f32,
    pub hover_drawn: bool,
    pub release: Option<(Op, Rect, f32)>,
    pub release_drawn: bool,
    pub preview: Option<preview::Preview>,
    pub pointer: Option<(f32, f32)>,
    pub panel: f32,
    pub popup: u8,
    pub popup_phase: f32,
    pub closing: [bool; N],
    pub slide: f32,
    pub drag: Option<(f32, f32)>,
    pub bookmark: Option<(usize, f32)>,
}

impl Desktop {
    pub(super) fn hot_at(&self, op: Op, area: Rect) -> bool {
        self.focus == Some(op)
            || (self.hover == Some(op) && self.motion.pointer.is_some_and(|(x, y)| area.has(x, y)))
    }
    pub(super) fn pressed_at(&self, op: Op, area: Rect) -> bool {
        self.pressed == Some(op)
            && self
                .motion
                .origin
                .is_some_and(|h| h.op == op && h.area == area)
            && self.motion.pointer.is_some_and(|(x, y)| area.has(x, y))
    }
    // Only animate surfaces that actually painted a hover state.
    pub(super) fn hover_strength(&mut self, op: Op, area: Rect) -> f32 {
        if !self.hot_at(op, area) {
            return 0.;
        }
        if !self.wm.motion || self.focus == Some(op) {
            return 1.;
        }
        let level = self.motion.hover_level;
        if level < 1. {
            self.animating = true;
            self.motion.hover_drawn = true;
        }
        1. - (1. - level).powi(3)
    }
    pub(super) fn button_release(&mut self, hit: Hit) {
        if self.wm.motion
            && !hit.name.is_empty()
            && hit.area.h <= 100.
            && hit.area.w <= 300.
            && !matches!(hit.op, Op::Close | Op::Min | Op::Max | Op::Dock(_))
        {
            self.motion.release_drawn = true;
            self.motion.release = Some((hit.op, hit.area, 1.));
        }
    }

    // Interpolate only changes between already visible windows. Opening and
    // minimizing use the compositor's own transform and cached surfaces.
    pub(super) fn tick_feedback(&mut self, dt: f32) -> bool {
        let mut changed = false;
        if std::mem::take(&mut self.motion.hover_drawn) {
            changed = true;
            self.motion.hover_level = (self.motion.hover_level + dt / 125.).min(1.);
        }
        let before = self.desk.conceal;
        self.animating |= self.desk.tick(dt, self.wm.motion);
        changed |= before != self.desk.conceal;
        for i in 0..N {
            let target = f32::from(self.wm.front == i && self.wm.visible(i));
            let level = &mut self.motion.activation[i];
            if !self.wm.motion || self.reveal[i] != 1. || !self.wm.visible(i) {
                *level = target;
            } else if *level != target {
                changed = true;
                self.animating |= design::animate(level, target, 1. - (-dt / 38.).exp());
            }
        }
        if let Some((_, _, value)) = &mut self.motion.release {
            changed = true;
            *value -= dt / 145.;
            if *value <= 0. || !self.wm.motion || !self.motion.release_drawn {
                self.motion.release = None;
            } else {
                self.motion.release_drawn = false;
                self.animating = true;
            }
        }
        changed
    }
    pub(super) fn tick_windows(&mut self, dt: f32) {
        for i in 0..N {
            // Preserve the path on reversal until the window reaches an endpoint.
            if self.reveal[i] == 0. || self.reveal[i] == 1. {
                self.motion.closing[i] = self.wm.windows[i].state == State::Closed;
            }
            self.animating |= design::transition(
                &mut self.reveal[i],
                self.wm.visible(i),
                if self.wm.motion {
                    dt
                } else {
                    design::WINDOW_MS
                },
            );
        }
    }
    pub(super) fn tick_shell(&mut self, dt: f32) {
        let visible = self.menu == 5;
        let ms = if self.wm.motion {
            dt
        } else {
            design::WINDOW_MS
        };
        let m = &mut self.motion;
        self.animating |= transition(&mut m.panel, visible, ms);
        let popup_open = matches!(self.menu, 1..=4 | notifications::MENU);
        if popup_open && self.menu != m.popup {
            m.popup = self.menu;
            m.popup_phase = 0.;
        }
        self.animating |=
            design::timed_transition(&mut m.popup_phase, popup_open, ms, design::POPUP_MS);
        if m.popup_phase == 0. {
            m.popup = 0;
        }

        if m.slide != 0.
            && self
                .reveal
                .iter()
                .enumerate()
                .all(|(i, v)| *v == u8::from(self.wm.visible(i)) as f32)
        {
            m.slide = 0.;
        }
        if let Some((_, time)) = &mut m.bookmark {
            if transition(time, true, ms) {
                self.animating = true;
            } else {
                m.bookmark = None;
            }
        }
    }
    pub(super) fn finish_swipe(&mut self, x: f32, y: f32) -> bool {
        let Some((sx, sy)) = self.motion.drag.take() else {
            return false;
        };
        let dx = x - sx;
        let dy = y - sy;
        if let Some(direction) = swipe(dx, dy) {
            self.dashboard_turn(direction);
        }
        dx.abs().max(dy.abs()) > 8.
    }
}
fn swipe(dx: f32, dy: f32) -> Option<i32> {
    if dx.abs() >= 32. && dx.abs() > dy.abs() * 1.25 {
        Some(if dx < 0. { 1 } else { -1 })
    } else {
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focus_and_button_feedback_settle_and_respect_reduced_motion() {
        let mut os = Desktop::new("/", &[], false);
        os.wm.size(1280., 800.);
        os.launch(FILES);
        os.launch(TERM);
        os.tick_feedback(16.);
        os.reveal[TERM] = 1.;
        os.reveal[FILES] = 1.;
        os.wm.show(FILES);
        assert!(os.tick_feedback(16.));
        assert!((0.01..0.99).contains(&os.motion.activation[TERM]));
        for _ in 0..20 {
            os.tick_feedback(16.);
        }
        assert_eq!(os.motion.activation[TERM], 0.);
        assert_eq!(os.motion.activation[FILES], 1.);
        let hit = Hit {
            area: r(5., 5., 60., 38.),
            name: "동작 효과",
            win: None,
            op: Op::Motion,
        };
        os.button_release(hit);
        os.tick_feedback(16.);
        assert!(os.motion.release.is_some());
        os.wm.motion = false;
        os.wm.show(TERM);
        os.tick_feedback(16.);
        os.button_release(hit);
        assert!(os.motion.release.is_none());
        assert_eq!(os.motion.activation[TERM], 1.);
    }
    #[test]
    fn repeated_actions_only_respond_at_the_pressed_location() {
        let mut os = Desktop::new("/", &[], true);
        let a = r(10., 10., 60., 40.);
        let b = r(110., 10., 60., 40.);
        for rect in [a, b] {
            os.add(None, rect, Op::Dark, "다크 모드");
        }
        let old = os.dark;
        os.pointer(0, 30., 30.);
        assert!(os.pressed_at(Op::Dark, a));
        assert!(!os.pressed_at(Op::Dark, b));
        os.pointer(1, 130., 30.);
        assert!(!os.pressed_at(Op::Dark, a));
        assert!(!os.pressed_at(Op::Dark, b));
        os.pointer(2, 130., 30.);
        assert_eq!(old, os.dark);
        os.touch(0, 130., 30.);
        os.touch(2, 130., 30.);
        assert_ne!(old, os.dark);
        assert!(os.hover.is_none());
    }
    #[test]
    fn hover_settles_without_continuous_frames() {
        let mut os = Desktop::new("/", &[], false);
        let b = r(10., 10., 80., 40.);
        os.add(None, b, Op::Dark, "다크 모드");
        os.pointer(1, 30., 30.);
        let start = os.hover_strength(Op::Dark, b);
        assert!(start > 0. && start < 1.);
        os.tick_feedback(130.);
        assert_eq!(os.hover_strength(Op::Dark, b), 1.);
        assert!(!os.motion.hover_drawn);
        os.motion.hover_level = 0.;
        os.wm.motion = false;
        assert_eq!(os.hover_strength(Op::Dark, b), 1.);
    }
    #[test]
    fn popup_reverses_and_respects_reduced_motion() {
        let mut os = Desktop::new("/", &[], false);
        os.menu = 2;
        os.tick_shell(75.);
        assert_eq!(os.motion.popup_phase, 0.5);
        os.menu = 0;
        os.tick_shell(37.5);
        assert_eq!(os.motion.popup_phase, 0.25);
        os.menu = 2;
        os.tick_shell(37.5);
        assert_eq!(os.motion.popup_phase, 0.5);
        os.wm.motion = false;
        os.tick_shell(1.);
        assert_eq!(os.motion.popup_phase, 1.);
        os.menu = 0;
        os.tick_shell(1.);
        assert_eq!(os.motion.popup, 0);
    }
    #[test]
    fn only_horizontal_swipes_turn_pages() {
        assert_eq!(swipe(-40., 3.), Some(1));
        assert_eq!(swipe(44., -12.), Some(-1));
        assert_eq!(swipe(12., 0.), None);
        assert_eq!(swipe(-56., 78.), None);
    }
}
