use super::*;
use design::transition;

#[derive(Default)]
pub(super) struct Motion {
    pub activation: [f32; N],
    pub release: Option<(Op, Rect, f32)>,
    pub release_drawn: bool,
    pub preview: Option<preview::Preview>,
    pub pointer: Option<(f32, f32)>,
    pub panel: f32,
    pub quick: f32,
    pub slide: f32,
    pub drag: Option<(f32, f32)>,
    pub bookmark: Option<(usize, f32)>,
}

impl Desktop {
    pub(super) fn hot_at(&self, op: Op, area: Rect) -> bool {
        self.focus == Some(op)
            || (self.hover == Some(op) && self.motion.pointer.is_some_and(|(x, y)| area.has(x, y)))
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
    pub(super) fn tick_shell(&mut self, dt: f32) {
        let visible = self.menu == 5;
        let ms = if self.wm.motion { dt } else { 200. };
        let m = &mut self.motion;
        self.animating |= transition(&mut m.panel, visible, ms);
        if self.menu == 2 {
            self.animating |= transition(&mut m.quick, true, ms);
        } else {
            m.quick = 0.;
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
    fn only_horizontal_swipes_turn_pages() {
        assert_eq!(swipe(-40., 3.), Some(1));
        assert_eq!(swipe(44., -12.), Some(-1));
        assert_eq!(swipe(12., 0.), None);
        assert_eq!(swipe(-56., 78.), None);
    }
}
