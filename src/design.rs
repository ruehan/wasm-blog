pub const RADIUS: f32 = 11.;
pub const WINDOW_RADIUS: f32 = 12.;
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
                bg: 0x222342,
                head: 0x303263,
                ink: 0xf0efff,
                muted: 0xb6b8dc,
                line: 0x41436a,
                hover: 0x42457b,
                selected: 0x45499b,
                accent: 0xaaaaff,
            }
        } else {
            Self {
                bg: 0xe2e5fa,
                head: 0xd1d6f2,
                ink: 0x252d52,
                muted: 0x565e85,
                line: 0xc3c9e6,
                hover: 0xcdd3f6,
                selected: 0xbcc8ff,
                accent: 0x354fb3,
            }
        }
    }
}

use crate::wm::Op;
pub const DOCK: [Op; 10] = [
    Op::Menu(1),
    Op::Dock(0),
    Op::Dock(1),
    Op::Dock(2),
    Op::Dock(3),
    Op::Dock(4),
    Op::Calendar,
    Op::Saved,
    Op::Desktop,
    Op::Resume,
];
pub fn dock_step(w: f32) -> f32 {
    (w * 0.03125).clamp(30., 48.)
}
pub fn dock_x(w: f32, i: usize) -> f32 {
    if i == 0 {
        20.
    } else {
        let slot = if w >= 900. {
            [0, 4, 7, 1, 9, 6, 3, 2, 5, 8][i]
        } else {
            i
        };
        w * 0.5 + (slot as f32 - if w >= 900. { 5. } else { 3. }) * dock_step(w)
    }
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
