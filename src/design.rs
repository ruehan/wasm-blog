pub const RADIUS: f32 = 11.;
pub const WINDOW_RADIUS: f32 = 24.;
pub const CARD_RADIUS: f32 = 16.;
pub const ICON_CURVE: f32 = 0.26;
pub const GLYPH_STROKE: f32 = 1.7;

pub const BLOCK_GAP: f32 = 12.;
pub const SMALL: f32 = 13.;
pub const WHITE: u32 = 0xffffff;
#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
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
    pub fn desktop(dark: bool, palette: usize, accent: usize) -> Self {
        let mut t = Self::new(dark);
        if palette > 0 {
            let tint = PALETTES[palette].2;
            let tint = crate::graphics::mix(tint, t.bg, 0.65);
            t.bg = crate::graphics::mix(t.bg, tint, 0.29);
            t.head = crate::graphics::mix(t.head, tint, 0.42);
        }
        // Keep the vivid swatch for selection fills and use a legible shade for type.
        t.accent = if dark {
            [0xff9aaa, 0xffda73, 0x75ebac, 0x7edcff, 0xdab5ff]
        } else {
            [0xa81c3c, 0x785200, 0x00653a, 0x005e89, 0x6827ae]
        }[accent];
        t.selected = crate::graphics::mix(t.bg, ACCENTS[accent], if dark { 0.23 } else { 0.17 });
        t.hover = crate::graphics::mix(t.bg, ACCENTS[accent], 0.09);
        t
    }
    pub fn on_accent(self) -> u32 {
        if self.dark { 0x102135 } else { WHITE }
    }
    pub fn danger(self) -> u32 {
        if self.dark { 0xffa9ad } else { 0xad233a }
    }
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark,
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
                dark,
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
pub const DOCK: [Op; crate::wm::STUDIO + 1] = [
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
    Op::Dock(crate::wm::GARAGE),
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
pub const WINDOW_MS: f32 = 200.;
pub const POPUP_MS: f32 = 150.;

// Keep phase linear for reversals. Apply smoothstep only when sampling a frame.
pub fn ease(p: f32) -> f32 {
    p * p * (3. - 2. * p)
}
pub fn transition(progress: &mut f32, visible: bool, dt: f32) -> bool {
    timed_transition(progress, visible, dt, WINDOW_MS)
}
pub fn timed_transition(progress: &mut f32, visible: bool, dt: f32, duration: f32) -> bool {
    let direction = if visible { 1. } else { -1. };
    *progress = (*progress + direction * dt / duration).clamp(0., 1.);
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
    fn theme_text_contrast() {
        fn light(rgb: u32) -> f32 {
            let channel = |shift: u32| {
                let c = ((rgb >> shift) & 255) as f32 / 255.;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            channel(16) * 0.2126 + channel(8) * 0.7152 + channel(0) * 0.0722
        }
        for dark in [false, true] {
            for palette in 0..PALETTES.len() {
                for accent in 0..ACCENTS.len() {
                    let t = Theme::desktop(dark, palette, accent);
                    for (fg, bg) in [
                        (t.ink, t.selected),
                        (t.muted, t.bg),
                        (t.accent, t.bg),
                        (t.accent, t.hover),
                        (t.on_accent(), t.accent),
                        (t.danger(), t.bg),
                    ] {
                        let (f, b) = (light(fg), light(bg));
                        let ratio = (f.max(b) + 0.05) / (f.min(b) + 0.05);
                        assert!(
                            ratio >= 4.5,
                            "{fg:x} on {bg:x} = {ratio}, palette {palette}, dark {dark}"
                        );
                    }
                }
            }
        }
    }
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
    Danger,
}
impl Tone {
    pub fn toggle(selected: bool) -> Self {
        if selected {
            Self::Selected
        } else {
            Self::Normal
        }
    }
}
impl Desktop {
    pub(super) fn control_face(&mut self, b: Rect, op: Op, label: &str, tone: Tone, t: Theme) {
        let fg = self.control_surface(b, op, tone, t);
        let size = if b.w < 72. && label.chars().count() >= 5 {
            11.
        } else if b.h < 34. || (b.w < 52. && label.chars().count() >= 3) {
            12.
        } else {
            SMALL
        };
        self.canvas.center(b, label, size, fg, true);
    }
    pub(super) fn control_surface(&mut self, b: Rect, op: Op, tone: Tone, t: Theme) -> u32 {
        let down = self.pressed_at(op, b);
        let hover = self.hover_strength(op, b);
        let hot = hover > 0.;
        let depth = if self.wm.motion {
            (b.h * 0.05).clamp(1., 2.)
        } else {
            0.
        };
        let a = if down { b.inset(depth) } else { b };
        let rebound = self
            .motion
            .release
            .filter(|(target, area, _)| *target == op && *area == b)
            .map_or(0., |(_, _, value)| value * value);
        let a = a.inset(rebound * depth);
        let rad = (a.h * 0.29).clamp(8., CARD_RADIUS).min(a.h / 2.);
        let primary = tone == Tone::Primary;
        let (bg, fg) = match tone {
            Tone::Primary => (
                if hot || down {
                    crate::graphics::mix(t.accent, t.ink, if down { 0.23 } else { 0.16 * hover })
                } else {
                    t.accent
                },
                t.on_accent(),
            ),
            Tone::Danger => (
                crate::graphics::mix(
                    t.bg,
                    t.danger(),
                    if down { 0.2 } else { 0.05 + hover * 0.1 },
                ),
                t.danger(),
            ),
            Tone::Selected => (t.selected, t.ink),
            Tone::Normal if down => (t.selected, t.ink),
            Tone::Normal if hot => (
                crate::graphics::mix(t.bg, t.hover, hover),
                crate::graphics::mix(t.ink, t.accent, hover),
            ),
            Tone::Normal => (t.bg, t.ink),
        };
        let edge = if tone == Tone::Danger {
            t.danger()
        } else {
            t.accent
        };
        let c = &mut self.canvas;
        if !down {
            c.alpha(
                r(a.x, a.y + 1., a.w, a.h),
                rad,
                0x102e45,
                if t.dark { 70 } else { 28 },
            );
        }
        c.alpha(
            a,
            rad,
            if hot || down || tone == Tone::Selected {
                edge
            } else {
                t.line
            },
            if down || tone == Tone::Selected {
                225
            } else {
                (108. + 82. * hover) as u8
            },
        );
        c.alpha(
            a.inset(if tone == Tone::Selected { 1.5 } else { 0.85 }),
            rad - 0.85,
            bg,
            if primary || hot { 255 } else { 221 },
        );
        if !down {
            c.reflection(a, rad, t.dark || primary);
        }
        if rebound > 0. {
            self.motion.release_drawn = true;
            c.alpha(a, rad, edge, (rebound * 50.) as u8);
        }
        fg
    }
    pub(super) fn close_button(&mut self, b: Rect, op: Op, name: &'static str, t: Theme) {
        let ink = self.control_surface(b, op, Tone::Normal, t);
        self.canvas.close_mark(b.x + b.w / 2., b.y + b.h / 2., ink);
        self.add(None, b, op, name);
    }
    pub(super) fn frosted(&mut self, area: Rect, radius: f32, t: Theme) {
        self.canvas.shadow(area, radius);
        self.canvas
            .glass(area, radius, t.head, if t.dark { 196 } else { 146 });
    }
}
impl Canvas {
    pub(super) fn close_mark(&mut self, x: f32, y: f32, ink: u32) {
        for d in [-5., 5.] {
            self.line(&[(x - 5., y - d), (x + 5., y + d)], GLYPH_STROKE, ink);
        }
    }
    pub(super) fn window_glass(&mut self, frame: Rect, activation: f32, t: Theme) {
        let title = r(frame.x, frame.y - 42., frame.w, 40.);
        if activation > 0.5 {
            self.shadow(frame, WINDOW_RADIUS);
        }
        let active = crate::graphics::mix(0x102a42, t.accent, 0.21);
        let color = crate::graphics::mix(0x415267, active, activation);
        self.glass(title, CARD_RADIUS, color, (162. + 42. * activation) as u8);
        self.glass(frame, WINDOW_RADIUS, t.head, if t.dark { 188 } else { 138 });
        self.alpha(frame, WINDOW_RADIUS, t.bg, (123. + 29. * activation) as u8);
    }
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
