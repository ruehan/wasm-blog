pub const RADIUS: f32 = 11.;
pub const WINDOW_RADIUS: f32 = 25.;
pub const DOCK_RADIUS: f32 = 15.;
pub const BLOCK_GAP: f32 = 12.;
pub const SMALL: f32 = 13.;
pub const WHITE: u32 = 0xffffff;
#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: u32,
    pub head: u32,
    pub ink: u32,
    pub muted: u32,
    pub line: u32,
    pub hover: u32,
    pub selected: u32,
    pub accent: u32,
}
impl Theme {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0x1c2731,
                head: 0x2b3846,
                ink: 0xecf5fa,
                muted: 0xb8c9d5,
                line: 0x415461,
                hover: 0x394e5c,
                selected: 0x275570,
                accent: 0x6bd8ff,
            }
        } else {
            Self {
                bg: 0xf5fafd,
                head: 0xeaf2f7,
                ink: 0x18232a,
                muted: 0x516571,
                line: 0xc6d4dd,
                hover: 0xe5f3fa,
                selected: 0xb3e8fe,
                accent: 0x0076a9,
            }
        }
    }
}

use crate::wm::{Op, PROJECTS};
pub const DOCK: [Op; 14] = [
    Op::Menu(5),
    Op::Dock(0),
    Op::Dock(1),
    Op::Dock(2),
    Op::Dock(3),
    Op::Dock(4),
    Op::Dock(5),
    Op::Dock(6),
    Op::Dock(7),
    Op::Dock(PROJECTS),
    Op::Dock(crate::wm::TIMELINE),
    Op::Overview(crate::overview::Action::Toggle),
    Op::Search,
    Op::Inbox,
];
pub fn dock_step(w: f32) -> f32 {
    (w / (DOCK.len() as f32 + dock_extras(w) + 0.7)).min((w / 29.).clamp(51., 64.))
}
fn dock_extras(w: f32) -> f32 {
    1. + if w >= 680. {
        4.65
    } else if w >= 575. {
        2.05
    } else {
        0.
    }
}
pub fn dock_x(w: f32, i: usize) -> f32 {
    let center = (DOCK.len() as f32 - 1. + dock_extras(w)) * 0.5;
    w * 0.5 + (i as f32 - center) * dock_step(w)
}
pub fn animate(value: &mut f32, target: f32, step: f32) -> bool {
    *value += (target - *value) * step;
    if (*value - target).abs() < 0.015 {
        *value = target;
        false
    } else {
        true
    }
}
/// Advance along a reversible 200 ms timeline independently of frame rate.
pub fn transition(progress: &mut f32, visible: bool, dt: f32) -> bool {
    let direction = if visible { 1. } else { -1. };
    *progress = (*progress + direction * dt / 200.).clamp(0., 1.);
    *progress > 0. && *progress < 1.
}

pub const ACCENTS: [u32; 5] = [0xe42147, 0xeab713, 0x18c94a, 0x00afea, 0x8c1ce4];
pub const PALETTES: [(&str, u32, u32, usize); 12] = [
    ("Day", 0xeaf2fa, 0xe3edf5, 3),
    ("Night", 0x73787b, 0x45494c, 3),
    ("Midnight", 0x222428, 0x303233, 4),
    ("Nord", 0x607589, 0x9ab3c8, 3),
    ("Galaxy", 0x779fc4, 0xb29ec9, 4),
    ("Ocean", 0xa2cef5, 0xafbff6, 3),
    ("Sunset", 0xb17dc5, 0xffcd85, 0),
    ("Fall", 0xe1b28f, 0xe8d087, 0),
    ("Winter", 0xd0e2eb, 0xdceefa, 3),
    ("Spring", 0x86f39d, 0xc5f0e6, 2),
    ("Forest", 0x85b79a, 0x76958d, 2),
    ("Bubblegum", 0xf29be9, 0xf5cce0, 4),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transition_reverses_without_a_jump() {
        let mut p = 1.;
        assert!(transition(&mut p, false, 100.));
        assert_eq!(p, 0.5);
        assert!(!transition(&mut p, true, 100.));
        assert_eq!(p, 1.);
        assert!(!transition(&mut p, false, 200.));
        assert_eq!(p, 0.);
    }
    #[test]
    fn motion_reverses_and_settles() {
        let mut v = 0.;
        assert!(animate(&mut v, 1., 0.35));
        assert!(animate(&mut v, 0., 0.35));
        assert!(v > 0. && v < 0.35);
        for _ in 0..20 {
            animate(&mut v, 1., 0.35);
        }
        assert_eq!(v, 1.);
        assert!(!animate(&mut v, 0., 1.));
        assert_eq!(v, 0.);
    }
}

use crate::{
    Canvas, Desktop,
    wm::{Rect, r},
};
pub fn app_padding(a: Rect) -> f32 {
    if a.w < 600. || a.h < 410. { 14. } else { 26. }
}
pub fn app_body(a: Rect) -> Rect {
    let pad = app_padding(a);
    let top = if a.h < 410. { 56. } else { 46. + pad };
    r(
        a.x + pad,
        a.y + top,
        a.w - 2. * pad,
        a.h - top - if a.h < 410. { 10. } else { pad.min(20.) },
    )
}
#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Normal,
    Selected,
    Primary,
}
impl Desktop {
    pub(super) fn control_face(&mut self, b: Rect, op: Op, label: &str, tone: Tone, t: Theme) {
        let down = self.pressed == Some(op);
        let hot = self.hot(op);
        let a = if down { b.inset(1.) } else { b };
        let rad = RADIUS.min(a.h / 2.);
        let primary = tone == Tone::Primary;
        let (bg, fg) = if primary {
            (t.accent, if self.dark { t.bg } else { WHITE })
        } else if down || tone == Tone::Selected {
            (t.selected, t.ink)
        } else if hot {
            (t.hover, t.accent)
        } else {
            (t.bg, t.ink)
        };
        let c = &mut self.canvas;
        if !down {
            c.alpha(
                r(a.x, a.y + 1., a.w, a.h),
                rad,
                0x102e45,
                if self.dark { 70 } else { 28 },
            );
        }
        c.alpha(
            a,
            rad,
            if hot || down { t.accent } else { t.line },
            if hot || down { 170 } else { 112 },
        );
        c.alpha(
            a.inset(0.85),
            rad - 0.85,
            bg,
            if primary || hot { 255 } else { 221 },
        );
        if !down {
            c.reflection(a, rad, self.dark || primary);
        }
        let size = if a.w < 72. && label.chars().count() >= 5 {
            11.
        } else if a.w < 52. && label.chars().count() >= 3 {
            12.
        } else {
            SMALL
        };
        c.center(a, label, size, fg, true);
    }
}
impl Canvas {
    pub(super) fn field_face(&mut self, b: Rect, focused: bool, t: Theme) {
        if focused {
            self.alpha(b.inset(-2.), RADIUS + 2., t.accent, 38);
        }
        self.panel(b, RADIUS, if focused { t.accent } else { t.line });
        self.panel(b.inset(1.), RADIUS - 1., t.bg);
    }
    pub(super) fn scroll_rail(&mut self, track: Rect, offset: f32, limit: f32, t: Theme) {
        if limit <= 0. || track.h <= 0. {
            return;
        }
        let h = (track.h * track.h / (track.h + limit))
            .max(28.)
            .min(track.h);
        let y = track.y + (track.h - h) * (offset / limit).clamp(0., 1.);
        self.alpha(track, 2., t.line, 110);
        self.alpha(r(track.x, y, track.w, h), 2., t.muted, 174);
    }
}
