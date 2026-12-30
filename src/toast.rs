//! Transient action feedback. The host only schedules the idle wake-up.
use super::*;
use design::{Theme, WHITE};

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Kind {
    #[default]
    Info,
    Success,
    Error,
}

#[derive(Default)]
pub(super) struct Toast {
    text: String,
    kind: Kind,
    serial: u32,
    open: bool,
    progress: f32,
}

impl Toast {
    pub fn tick(&mut self, dt: f32, motion: bool) -> bool {
        let moving = design::transition(
            &mut self.progress,
            self.open,
            if motion { dt } else { 200. },
        );
        if !self.open && !moving {
            self.text.clear();
        }
        moving
    }
    pub fn visible(&self) -> bool {
        self.progress > 0.
    }
}

#[wasm_bindgen]
impl Desktop {
    pub fn toast_id(&self) -> u32 {
        if self.toast.open {
            self.toast.serial
        } else {
            0
        }
    }
    pub fn toast_text(&self) -> String {
        self.toast.text.clone()
    }
    pub fn toast_delay(&self) -> u32 {
        if self.toast.kind == Kind::Error {
            4200
        } else {
            2400
        }
    }
    pub fn dismiss_toast(&mut self, id: u32) {
        if id != 0 && id == self.toast_id() {
            self.toast.open = false;
            self.invalidate();
        }
    }
    pub fn code_result(&mut self, ok: bool) {
        if ok {
            self.notify(Kind::Success, tr!("코드를 복사했습니다", "Code copied"));
        } else {
            self.notify(
                Kind::Error,
                tr!(
                    "코드를 자동으로 복사할 수 없습니다",
                    "Could not copy code automatically"
                ),
            );
        }
    }
    pub fn export_result(&mut self, ok: bool) {
        if ok {
            self.notify(
                Kind::Info,
                tr!("큐레이션 다운로드를 요청했습니다", "Download requested"),
            );
        } else {
            self.notify(
                Kind::Error,
                tr!("다운로드를 시작할 수 없습니다", "Could not start download"),
            );
        }
    }
}

impl Desktop {
    pub(super) fn notify(&mut self, kind: Kind, text: &str) {
        if self.lock.active || (self.inbox.quiet && kind != Kind::Error) {
            return;
        }
        let toast = &mut self.toast;
        toast.serial = toast.serial.wrapping_add(1).max(1);
        toast.text = text.to_owned();
        toast.kind = kind;
        toast.open = true;
        self.invalidate();
    }
    pub(super) fn draw_toast(&mut self) {
        if !self.toast.visible() || self.lock.active || self.boot {
            return;
        }
        let t = Theme::desktop(self.dark, self.palette, self.accent);
        let width = (self.wm.w - 28.).min(308.);
        let p = self.toast.progress;
        let x = self.wm.w - width - 14.;
        let y = if self.menu == 2 {
            16.
        } else {
            self.wm.h - 142.
        };
        let slide = (width + 36.) * (1. - p).powi(3);
        let mut b = r(x, y, width, 54.);
        if let Some(g) = &mut self.canvas.gpu {
            g.layer(N * 2 + 6, b.inset(-22.), (1., slide, 0., p));
        } else {
            b.x += slide;
        }
        self.frosted(b, 18., t);
        let c = &mut self.canvas;
        c.alpha(b, 18., t.bg, 169);
        let (x, y) = (b.x + 28., b.y + 27.);
        let color = match self.toast.kind {
            Kind::Success => 0x078563,
            Kind::Error => 0xca3455,
            Kind::Info => 0x246aca,
        };
        c.circle(x, y, 12., color);
        match self.toast.kind {
            Kind::Success => c.line(
                &[(x - 5., y), (x - 1.5, y + 3.5), (x + 5., y - 4.)],
                2.,
                WHITE,
            ),
            kind => {
                let sign = if kind == Kind::Info { 1. } else { -1. };
                c.circle(x, y - 4.5 * sign, 1.4, WHITE);
                c.line(&[(x, y - sign), (x, y + 5. * sign)], 2.1, WHITE);
            }
        }
        c.title_line(
            r(b.x + 51., b.y, b.w - 63., b.h),
            &self.toast.text,
            14.,
            t.ink,
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacement_ignores_stale_timers_and_copy_resets() {
        let mut os = Desktop::new("/", &[], true);
        os.copy_result("/timeline/", true);
        let first = os.toast_id();
        assert_ne!(first, 0);
        os.export_result(false);
        let second = os.toast_id();
        os.dismiss_toast(first);
        os.copy_result("", false);
        assert_eq!(os.toast_id(), second);
        assert!(!os.toast.tick(1., false));
        assert!(os.toast.visible());
        os.dismiss_toast(second);
        assert!(os.toast.tick(50., true));
        assert!(!os.toast.tick(200., true));
        assert!(!os.toast.visible());
    }
    #[test]
    fn quiet_and_locked_desktops_suppress_messages() {
        let mut os = Desktop::new("/", &[], true);
        os.inbox.quiet = true;
        os.code_result(true);
        assert_eq!(os.toast_id(), 0);
        os.code_result(false);
        assert_ne!(os.toast_id(), 0);
        os.lock_screen();
        os.export_result(false);
        assert_eq!(os.toast_id(), 0);
    }
}
