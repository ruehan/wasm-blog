//! A dock preview reuses the workspace thumbnail without focusing the guest.
use super::*;
use design::*;

const DELAY: f32 = 280.;

#[derive(Clone, Copy)]
pub(super) struct Preview {
    pub id: usize,
    pub pinned: bool,
    elapsed: f32,
}

impl Desktop {
    pub(super) fn preview_visible(&self) -> bool {
        self.motion.preview.is_some_and(|p| p.elapsed >= DELAY)
    }

    fn preview_bounds(&self, id: usize) -> Rect {
        let w = self.wm.w;
        let x = dock_x(w, self.dock_slot(id));
        let width = (w - 24.).min(254.);
        let height = (self.wm.h - 108.).min(182.);
        r(
            (x - width / 2.).clamp(12., w - width - 12.),
            self.wm.h - 82. - height,
            width,
            height,
        )
    }

    pub(super) fn clear_preview(&mut self) {
        if self.motion.preview.take().is_some() {
            self.invalidate();
        }
    }

    pub(super) fn start_preview(&mut self, id: usize, pinned: bool) -> bool {
        if !matches!(self.menu, 0 | 5)
            || self.lock.active
            || self.wm.windows[id].state == State::Closed
            || self.kernel.info(id).is_none()
            || self.explorer.dragging()
            || self.wm.dragging()
        {
            return false;
        }
        let instant = pinned || self.preview_visible();
        self.motion.preview = Some(Preview {
            id,
            pinned,
            elapsed: if instant { DELAY } else { 0. },
        });
        self.invalidate();
        true
    }

    pub(super) fn preview_pointer(&mut self, phase: u8, op: Option<Op>, x: f32, y: f32) -> bool {
        if phase == 3 {
            self.clear_preview();
            return false;
        }
        if let Some(p) = self.motion.preview {
            if self.preview_visible() && op == Some(Op::Overview(overview::Action::Focus(p.id))) {
                return false;
            }
            if phase == 0 {
                self.clear_preview();
                if p.pinned && !matches!(op, Some(Op::Dock(_))) {
                    self.pressed = None;
                    return true;
                }
            } else if phase == 1 {
                let b = self.preview_bounds(p.id);
                if p.pinned
                    || op == Some(Op::Dock(p.id))
                    || (self.preview_visible()
                        && x >= b.x
                        && x < b.right()
                        && y >= b.y
                        && y < self.wm.h - 67.)
                {
                    return false;
                }
            }
        }
        if phase == 1 && self.pressed.is_none() && !self.moved {
            if let Some(Op::Dock(id)) = op
                && self.hover != op
                && self.start_preview(id, false)
            {
                return false;
            }
            self.clear_preview();
        }
        false
    }

    pub(super) fn tick_preview(&mut self, dt: f32) {
        let Some(p) = self.motion.preview else { return };
        if !matches!(self.menu, 0 | 5)
            || self.wm.windows[p.id].state == State::Closed
            || (self.wm.front == READER && self.reading.focus)
            || (self.wm.front == GALLERY && self.gallery.view.full)
        {
            self.clear_preview();
            return;
        }
        let end = DELAY + 120.;
        if p.elapsed < end {
            let elapsed = (p.elapsed + dt).min(end);
            let elapsed = if !self.wm.motion && elapsed >= DELAY {
                end
            } else {
                elapsed
            };
            self.motion.preview = Some(Preview { elapsed, ..p });
            self.animating |= elapsed < end;
        }
    }

    pub(super) fn draw_preview(&mut self, t: Theme) {
        let Some(p) = self.motion.preview.filter(|_| self.preview_visible()) else {
            return;
        };
        let mut b = self.preview_bounds(p.id);
        b.y += 9. * (1. - (p.elapsed - DELAY) / 120.).powi(2);
        let op = Op::Overview(overview::Action::Focus(p.id));
        self.frosted(b, CARD_RADIUS, t);
        self.canvas.alpha(b, CARD_RADIUS, t.bg, 165);
        let space = self.overview.name(self.wm.windows[p.id].space);
        let action = if self.wm.windows[p.id].state == State::Hidden {
            tr!("복원", "Restore")
        } else if self.wm.windows[p.id].space != self.wm.space {
            tr!("이동", "Move")
        } else {
            tr!("보기", "View")
        };
        self.canvas.title_line(
            r(b.x + 14., b.y + 4., b.w - 135., 32.),
            &space,
            12.,
            t.muted,
            true,
        );
        let key = r(b.right() - 116., b.y + 8., 54., 24.);
        self.canvas.alpha(key, 8., t.ink, 24);
        self.canvas
            .center(key, hints::app_key(p.id), 12., t.ink, true);
        self.canvas.center(
            r(b.right() - 62., b.y + 4., 56., 32.),
            action,
            13.,
            t.accent,
            true,
        );
        self.mini_window(r(b.x + 9., b.y + 38., b.w - 18., b.h - 47.), p.id, t);
        if self.hot_at(op, b) || self.pressed == Some(op) {
            self.canvas.alpha(
                b,
                CARD_RADIUS,
                t.accent,
                if self.pressed == Some(op) { 35 } else { 15 },
            );
        }
        self.add(None, b, op, tr!("창 미리보기", "Window preview"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hovering_does_not_move_or_restart_a_guest() {
        let mut os = Desktop::new("/", &[], false);
        os.menu = 0;
        os.resize(768., 1024., 1.);
        assert!(!os.start_preview(TERM, false));
        os.launch(TERM);
        let pid = os.kernel.info(TERM).unwrap().0;
        os.wm.hide(TERM, false);
        os.wm.transfer(TERM, 2);
        os.launch(FILES);
        assert!(os.start_preview(TERM, false));
        os.tick_preview(DELAY - 1.);
        assert!(!os.preview_visible());
        os.tick_preview(1.);
        assert!(os.preview_visible());
        assert_eq!(os.wm.front, FILES);
        assert_eq!(os.wm.windows[TERM].space, 2);
        os.leave();
        assert!(!os.preview_visible());
        assert!(os.start_preview(TERM, true));
        os.leave();
        assert!(os.preview_visible());
        os.draw_preview(Theme::new(false));
        let hit = *os.hits.last().unwrap();
        os.run(hit);
        assert_eq!(os.wm.space, 2);
        assert_eq!(os.wm.front, TERM);
        assert!(os.wm.visible(TERM));
        assert_eq!(os.kernel.info(TERM).unwrap().0, pid);
        assert!(!os.preview_visible());
    }

    #[test]
    fn pinned_preview_fits_small_screens_and_dismisses_without_a_click() {
        let mut os = Desktop::new("/", &[], true);
        os.resize(300., 440., 1.);
        os.launch(FILES);
        assert!(os.start_preview(FILES, true));
        os.tick_preview(16.);
        assert!(!os.animating);
        let b = os.preview_bounds(FILES);
        assert!(b.x >= 0. && b.y >= 0. && b.right() <= 300. && b.bottom() < 440. - 68.);
        assert!(os.preview_pointer(0, Some(Op::Close), 10., 10.));
        assert!(!os.preview_visible());
        assert!(os.wm.visible(FILES));
        assert!(os.start_preview(FILES, true));
        assert!(os.key("Escape", false));
        assert!(!os.preview_visible());
        assert_eq!(os.menu, 5);
        assert!(os.start_preview(FILES, true));
        os.lock_screen();
        assert!(!os.preview_visible());
    }
}
