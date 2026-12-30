//! A first-visit notification above the desktop, never a separate menu.
use super::*;
use design::Theme;

const KEY: &str = "galpi:welcome:v1";
fn apps_to_try() -> [(usize, &'static str); 3] {
    [
        (
            READER,
            tr!(
                "시작 안내에서 개발 노트 열기",
                "Open Dev Notes from welcome"
            ),
        ),
        (
            GALLERY,
            tr!("시작 안내에서 갤러리 열기", "Open Gallery from welcome"),
        ),
        (
            MUSIC,
            tr!(
                "시작 안내에서 음악 큐레이션 열기",
                "Open Music from welcome"
            ),
        ),
    ]
}

impl Desktop {
    pub(super) fn first_home(&mut self) {
        self.menu = 0;
        self.motion.panel = 0.;
        if storage::read(KEY).is_empty() && storage::write(KEY, "seen") {
            self.welcome = true;
            self.boot = false;
        }
    }

    pub(super) fn dismiss_welcome(&mut self) {
        if std::mem::take(&mut self.welcome) {
            if matches!(self.focus, Some(Op::Welcome(_))) {
                self.focus = None;
            }
            self.invalidate();
        }
    }

    pub(super) fn draw_welcome(&mut self, t: Theme) {
        let compact = self.dashboard_area().y < 152.;
        let margin = if compact { 10. } else { 18. };
        let w = (self.wm.w - 2. * margin).min(368.);
        let b = r(
            self.wm.w - margin - w,
            margin,
            w,
            if compact { 64. } else { 120. },
        );
        self.gpu_layer(N * 2 + 10, b.inset(-24.));
        self.frosted(b, 20., t);
        self.canvas.alpha(b, 20., t.bg, 166);
        self.add(None, b, Op::Body, "");
        let narrow = w < 326.;
        let size = if narrow { 32. } else { 40. };
        self.canvas.icon(14, b.x + 14. + size / 2., b.y + 32., size);
        let x = b.x + size + if narrow { 24. } else { 28. };
        let width = b.right() - x - 45.;
        self.canvas.title_line(
            r(x, b.y + 9., width, 25.),
            tr!("갈피 OS에 오신 걸 환영해요", "Welcome to Galpi OS"),
            if narrow { 14. } else { 16. },
            t.ink,
            true,
        );
        self.canvas.title_line(
            r(x, b.y + 33., width, 22.),
            if narrow {
                tr!(
                    "아래 독에서 앱을 열 수 있어요",
                    "Open apps from the dock below."
                )
            } else {
                tr!(
                    "아래 독에서 언제든 앱을 열 수 있어요",
                    "Open your apps from the dock below."
                )
            },
            if narrow { 11. } else { 13. },
            t.muted,
            false,
        );
        let close = r(b.right() - 46., b.y + 10., 44., 44.);
        let op = Op::Welcome(None);
        if self.hot(op) || self.pressed == Some(op) {
            self.canvas.alpha(close.inset(6.), 12., t.ink, 24);
        }
        self.canvas
            .close_mark(close.x + 22., close.y + 22., t.muted);
        self.add(None, close, op, tr!("시작 안내 닫기", "Dismiss welcome"));
        if compact {
            return;
        }
        let step = (b.w - 20.) / 3.;
        for (i, (id, name)) in apps_to_try().into_iter().enumerate() {
            let area = r(b.x + 10. + step * i as f32, b.y + 64., step, 46.);
            let op = Op::Welcome(Some(id));
            let down = self.pressed_at(op, area);
            let hot = self.hover_strength(op, area);
            self.canvas.alpha(
                area.inset(if down { 3. } else { 1.5 }),
                12.,
                if down || hot > 0. { t.selected } else { t.bg },
                if down { 255 } else { (165. + hot * 90.) as u8 },
            );
            let label = match id {
                READER => tr!("개발 노트", "Dev Notes"),
                GALLERY => tr!("갤러리", "Gallery"),
                _ => tr!("음악", "Music"),
            };
            let icon = if narrow { 18. } else { 22. };
            let size = if narrow { 11. } else { 13. };
            let start = area.x + (step - icon - 6. - label.chars().count() as f32 * size) / 2.;
            self.canvas.icon(id, start + icon / 2., area.y + 23., icon);
            self.canvas.text(
                r(
                    start + icon + 6.,
                    area.y,
                    area.right() - start - icon - 6.,
                    area.h,
                ),
                label,
                size,
                t.ink,
                true,
            );
            self.add(None, area, op, name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> Desktop {
        let mut os = Desktop::new("/", &[], true);
        os.first_home();
        os.resize(1440., 900., 1.);
        os.frame(0.);
        assert!(os.welcome);
        os
    }

    fn tap(os: &mut Desktop, op: Op) {
        let a = os.controls.iter().find(|h| h.op == op).unwrap().area;
        for phase in [0, 2] {
            os.pointer(phase, a.x + a.w / 2., a.y + a.h / 2.);
        }
    }

    #[test]
    fn first_tap_opens_dock_app_or_shortcut() {
        for (id, _) in apps_to_try() {
            for op in [Op::Dock(id), Op::Welcome(Some(id))] {
                let mut os = fresh();
                tap(&mut os, op);
                assert!(!os.welcome);
                assert_eq!(os.menu, 0);
                assert!(os.wm.visible(id));
            }
        }
    }

    #[test]
    fn dismiss_keeps_desktop_and_session() {
        let mut os = fresh();
        os.save_session();
        assert!(!os.saved_session.is_empty());
        os.key("Escape", false);
        assert!(!os.welcome);
        assert_eq!(os.menu, 0);
        let mut os = fresh();
        tap(&mut os, Op::Welcome(None));
        assert!(!os.welcome);
        assert_eq!(os.menu, 0);
    }

    #[test]
    fn timeout_waits_for_hover_to_end() {
        let mut os = fresh();
        os.hover = Some(Op::Welcome(None));
        os.dashboard_tick();
        assert!(os.welcome);
        os.hover = None;
        assert!(os.dashboard_tick());
        assert!(!os.welcome);
        assert_eq!(os.menu, 0);
    }

    #[test]
    fn popup_stays_above_dashboard() {
        let mut os = fresh();
        for (w, h) in [(300., 440.), (375., 667.), (768., 1024.), (1440., 900.)] {
            os.resize(w, h, 1.);
            os.frame(17.);
            let hits: Vec<_> = os
                .controls
                .iter()
                .filter(|h| matches!(h.op, Op::Welcome(_)))
                .collect();
            assert!(matches!(hits.len(), 1 | 4));
            for hit in hits {
                let a = hit.area;
                assert!(
                    a.x >= 0. && a.y >= 0. && a.right() <= w && a.bottom() <= os.dashboard_area().y
                );
            }
        }
    }
}
