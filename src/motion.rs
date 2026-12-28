use super::*;
use design::{animate, transition};

#[derive(Default)]
pub(super) struct Motion {
    pub rate: f32,
    pub pointer: Option<(f32, f32)>,
    pub panel: f32,
    pub quick: f32,
    pub list: bool,
    pub space: f32,
    pub slide: f32,
    pub apps: [f32; 12],
    pub previous: usize,
    pub direction: f32,
    pub fade: f32,
    pub drag: Option<(f32, f32)>,
    pub offset: f32,
    pub bookmark: Option<(usize, f32)>,
}

impl Desktop {
    pub(super) fn hot_at(&self, op: Op, area: Rect) -> bool {
        self.focus == Some(op)
            || (self.hover == Some(op) && self.motion.pointer.is_some_and(|(x, y)| area.has(x, y)))
    }
    pub(super) fn tick_shell(&mut self, dt: f32, rate: f32) {
        let visible = matches!(self.menu, 5 | 6);
        let ms = if self.wm.motion { dt } else { 200. };
        let m = &mut self.motion;
        m.rate = rate;
        if visible {
            m.list = self.menu == 6;
        }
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
        self.animating |= animate(&mut m.space, self.wm.space as f32, rate);
        self.animating |= transition(&mut m.fade, true, ms);
        if m.drag.is_none() {
            self.animating |= animate(&mut m.offset, 0., rate);
        }
        if let Some((_, time)) = &mut m.bookmark {
            if transition(time, true, ms) {
                self.animating = true;
            } else {
                m.bookmark = None;
            }
        }
        if !visible {
            m.apps.fill(0.);
        }
    }
    pub(super) fn turn_preview(&mut self, dir: i32) {
        if self.posts.len() < 2 {
            return;
        }
        self.motion.previous = self.preview;
        self.motion.direction = dir.signum() as f32;
        self.motion.fade = if self.wm.motion { 0. } else { 1. };
        self.preview = (self.preview as i32 + dir).rem_euclid(self.posts.len() as i32) as usize;
        self.dirty = true;
    }
    pub(super) fn finish_swipe(&mut self, x: f32, y: f32) -> bool {
        let Some((sx, sy)) = self.motion.drag.take() else {
            return false;
        };
        let dx = x - sx;
        let dy = y - sy;
        if let Some(direction) = swipe(dx, dy) {
            self.turn_preview(direction);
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
