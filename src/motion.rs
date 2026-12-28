use super::*;
use design::transition;

#[derive(Default)]
pub(super) struct Motion {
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
    fn only_horizontal_swipes_turn_pages() {
        assert_eq!(swipe(-40., 3.), Some(1));
        assert_eq!(swipe(44., -12.), Some(-1));
        assert_eq!(swipe(12., 0.), None);
        assert_eq!(swipe(-56., 78.), None);
    }
}
