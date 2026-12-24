pub const RADIUS: f32 = 11.;
pub const WINDOW_RADIUS: f32 = 16.;
pub const DOCK_RADIUS: f32 = 18.;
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
    pub fn button(self, hot: bool, selected: bool) -> u32 {
        if selected {
            self.selected
        } else if hot {
            self.hover
        } else {
            self.head
        }
    }
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0x132433,
                head: 0x1c3142,
                ink: 0xf7f8fc,
                muted: 0xb6bece,
                line: 0x3a3d47,
                hover: 0x404450,
                selected: 0x245058,
                accent: 0x85dfcf,
            }
        } else {
            Self {
                bg: 0xffffff,
                head: 0xf3f6fb,
                ink: 0x1c2230,
                muted: 0x616b7d,
                line: 0xe4e7ef,
                hover: 0xe9edf5,
                selected: 0xe0edff,
                accent: 0x2164d0,
            }
        }
    }
}

use crate::wm::Op;
pub const DOCK: [Op; 6] = [
    Op::Menu(1),
    Op::Dock(0),
    Op::Dock(1),
    Op::Dock(2),
    Op::Dock(3),
    Op::Dock(4),
];
pub fn dock_x(w: f32, i: usize) -> f32 {
    if w >= 670. {
        if i == 0 {
            47.
        } else {
            w * 0.5 + (i as f32 - 3.) * 61.
        }
    } else {
        w * 0.5 + (i as f32 - 2.5) * (w / 6.65).min(60.)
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
