pub const RADIUS: f32 = 11.;
pub const WINDOW_RADIUS: f32 = 16.;
pub const DOCK_RADIUS: f32 = 21.;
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
                bg: 0x22242c,
                head: 0x2b2e37,
                ink: 0xf7f8fc,
                muted: 0xb6bece,
                line: 0x3a3d47,
                hover: 0x404450,
                selected: 0x344967,
                accent: 0x93c1ff,
            }
        } else {
            Self {
                bg: 0xffffff,
                head: 0xf8f9fc,
                ink: 0x1c2230,
                muted: 0x616b7d,
                line: 0xe4e7ef,
                hover: 0xe9edf5,
                selected: 0xe4efff,
                accent: 0x1c5dbb,
            }
        }
    }
}
