//! Display settings are part of the session. Named slots are independent snapshots.
use super::*;
use Action::*;
use design::*;
use serde::{Deserialize, Serialize};

const KEY: &str = "galpi:themes:v1";
fn slots() -> [&'static str; 3] {
    [
        tr!("테마 1", "Theme 1"),
        tr!("테마 2", "Theme 2"),
        tr!("테마 3", "Theme 3"),
    ]
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Finish {
    #[serde(deserialize_with = "dock_order")]
    pub order: [usize; STUDIO],
    tint: usize,
    blur: usize,
}
impl Default for Finish {
    fn default() -> Self {
        Self {
            order: std::array::from_fn(|i| if i == TIMELINE { GARAGE } else { i }),
            tint: 1,
            blur: 1,
        }
    }
}
// Timeline used to occupy a hidden slot. Preserve the relative order of
// visible apps when migrating a saved desktop or a named theme.
fn dock_order<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[usize; STUDIO], D::Error> {
    let mut ids = <[usize; STUDIO]>::deserialize(d)?;
    if let Some(i) = ids.iter().position(|&id| id == TIMELINE) {
        ids[i] = GARAGE;
        ids[i..].rotate_left(1);
    }
    Ok(ids)
}
impl Finish {
    pub fn valid(&self) -> bool {
        let mut ids = self.order;
        ids.sort_unstable();
        ids == Self::default().order && self.tint < 3 && self.blur < 3
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Preset {
    finish: Finish,
    palette: usize,
    accent: usize,
    dark: bool,
    motion: bool,
    wallpaper: usize,
    photo: Option<String>,
}
impl Preset {
    fn valid(&self) -> bool {
        self.finish.valid()
            && self.palette < PALETTES.len()
            && self.accent < ACCENTS.len()
            && self.wallpaper < wallpaper::names().len()
    }
}
#[derive(Default)]
pub(super) struct Personal {
    backgrounds: Vec<tiny_skia::Pixmap>,
    samples: [Option<tiny_skia::Pixmap>; 3],
    pub tab: usize,
    pub finish: Finish,
    swap: Option<usize>,
    slots: [Option<Preset>; 3],
    slot: usize,
    message: &'static str,
}
impl Personal {
    pub fn load() -> Self {
        let slots = serde_json::from_str::<[Option<Preset>; 3]>(&storage::read(KEY))
            .unwrap_or_default()
            .map(|p| p.filter(Preset::valid));
        Self {
            slots,
            ..Default::default()
        }
    }
    pub fn reset_view(&mut self) {
        self.swap = None;
        self.tab = 0;
        self.message = "";
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Tab(usize),
    Tint(usize),
    Blur(usize),
    Swap(usize),
    Reset,
    Slot(usize),
    Save,
    Apply,
    Background(usize),
}
#[wasm_bindgen]
impl Desktop {
    pub fn blur_size(&self) -> f32 {
        self.canvas.blur
    }
}
impl Desktop {
    pub(super) fn dock_order(&self) -> [Op; DOCK.len()] {
        let finish = &self.personal.finish;
        let mut order = DOCK;
        for (slot, id) in order[1..].iter_mut().zip(finish.order) {
            *slot = Op::Dock(id);
        }
        order
    }
    pub(super) fn dock_slot(&self, id: usize) -> usize {
        // Apps launched from the dashboard animate toward its ribbon.
        self.dock_order()
            .iter()
            .position(|&op| op == Op::Dock(id))
            .unwrap_or(0)
    }
    pub(super) fn apply_finish(&mut self) {
        let f = &self.personal.finish;
        self.canvas.tint = [-46, 0, 64][f.tint];
        self.canvas.blur = [5., 10., 18.][f.blur];
        self.scene = Default::default();
        self.invalidate();
    }
    fn set_background(&mut self, n: usize) {
        self.explorer.reset_wallpaper();
        self.wallpaper = n;
        self.canvas.set_wallpaper(n);
    }
    pub(super) fn personal_action(&mut self, a: Action) {
        let p = &mut self.personal;
        p.message = "";
        if !matches!(a, Swap(_)) {
            p.swap = None;
        }
        match a {
            Tab(i) => p.tab = i,
            Tint(i) => p.finish.tint = i,
            Blur(i) => p.finish.blur = i,
            Reset => p.finish = Finish::default(),
            Swap(i) => {
                if let Some(j) = p.swap.take() {
                    p.finish.order.swap(i, j);
                } else {
                    p.swap = Some(i);
                }
            }
            Slot(i) => p.slot = i,
            Background(n) => self.set_background(n),
            Save => {
                let mut slots = p.slots.clone();
                slots[p.slot] = Some(Preset {
                    finish: p.finish.clone(),
                    palette: self.palette,
                    accent: self.accent,
                    dark: self.dark,
                    motion: self.wm.motion,
                    wallpaper: self.wallpaper,
                    photo: self.explorer.wallpaper_path(),
                });
                if storage::write(KEY, &serde_json::to_string(&slots).unwrap()) {
                    p.slots = slots;
                    p.message = tr!("저장됨", "Saved");
                } else {
                    p.message = tr!("저장 실패", "Save failed");
                }
            }
            Apply => {
                if let Some(s) = p.slots[p.slot].clone() {
                    p.finish = s.finish;
                    self.palette = s.palette;
                    self.accent = s.accent;
                    self.dark = s.dark;
                    self.wm.motion = s.motion;
                    self.set_background(s.wallpaper);
                    if let Some(i) = s.photo.and_then(|path| self.vfs.find(&path)) {
                        self.photo_wallpaper(i);
                    }
                    self.personal.message = tr!("적용됨", "Applied");
                }
            }
        }
        self.apply_finish();
    }
    fn personal_button(
        &mut self,
        b: Rect,
        a: Action,
        name: &'static str,
        selected: bool,
        t: Theme,
    ) {
        let op = Op::Personal(a);
        self.control_face(
            b,
            op,
            name,
            if selected {
                Tone::Selected
            } else {
                Tone::Normal
            },
            t,
        );
        self.add(Some(PREFS), b, op, name);
    }
    pub(super) fn personal_view(&mut self, a: Rect, side: Option<Rect>, t: Theme) -> bool {
        let labels = [
            tr!("모양", "Appearance"),
            tr!("배경화면", "Wallpaper"),
            tr!("유리와 독", "Glass & dock"),
            tr!("내 테마", "My themes"),
        ];
        if let Some(side) = side {
            self.canvas.text(
                r(side.x + 12., side.y + 6., side.w - 16., 34.),
                tr!("개인 설정", "Personalize"),
                16.,
                t.ink,
                true,
            );
            for (i, label) in labels.into_iter().enumerate() {
                let row = r(side.x, side.y + 53. + i as f32 * 48., side.w, 43.);
                let op = Op::Personal(Tab(i));
                let selected = self.personal.tab == i;
                if selected || self.hot(op) {
                    self.canvas.alpha(
                        row,
                        RADIUS,
                        if selected { t.bg } else { t.hover },
                        if selected { 196 } else { 104 },
                    );
                }
                let ink = if selected { t.accent } else { t.ink };
                let x = row.x + 22.;
                let y = row.y + 21.;
                if i == 3 {
                    icons::ribbon(&mut self.canvas, x, y, 16., ink);
                } else {
                    self.canvas
                        .quick_symbol([Op::Dark, Op::Wallpaper, Op::Tile][i], x, y, ink);
                }
                self.canvas.text(
                    r(row.x + 43., row.y, row.w - 45., row.h),
                    label,
                    14.,
                    ink,
                    selected,
                );
                self.add(Some(PREFS), row, op, label);
            }
            self.canvas.text(
                r(a.x, a.y, a.w, 34.),
                labels[self.personal.tab],
                23.,
                t.ink,
                true,
            );
        } else {
            let dx = (a.w / 4.).min(117.);
            for (i, label) in labels.into_iter().enumerate() {
                self.personal_button(
                    r(a.x + i as f32 * dx, a.y, dx - 4., 33.),
                    Tab(i),
                    label,
                    self.personal.tab == i,
                    t,
                );
            }
        }
        let b = r(a.x, a.y + 45., a.w, a.h - 45.);
        match self.personal.tab {
            0 => return false,
            1 => self.backgrounds(b, t),
            2 => self.glass_dock(b, t),
            _ => self.presets(b, t),
        }
        true
    }
    fn backgrounds(&mut self, a: Rect, t: Theme) {
        if self.personal.backgrounds.is_empty() {
            self.personal.backgrounds = [0, 4, 5, 6, 7]
                .map(|n| {
                    let mut image = tiny_skia::Pixmap::new(280, 160).unwrap();
                    wallpaper::paint(&mut image, n);
                    image
                })
                .into();
        }
        let cols = if a.w > 470. || a.h < 275. { 4 } else { 3 };
        let dx = a.w / cols as f32;
        let dy = (a.h / (wallpaper::names().len().div_ceil(cols)) as f32).min(dx * 0.85 + 24.);
        for (i, label) in wallpaper::names().into_iter().enumerate() {
            let b = r(
                a.x + (i % cols) as f32 * dx + 3.,
                a.y + (i / cols) as f32 * dy + 3.,
                dx - 8.,
                dy - 29.,
            );
            let op = Op::Personal(Background(i));
            let active = !self.explorer.custom_wallpaper() && self.wallpaper == i;
            if self.hot(op) || active {
                self.canvas.panel(b.inset(-2.5), 11., t.accent);
            }
            if let Some(j) = [1, 3, 2].iter().position(|&n| n == i) {
                widgets::cover(&mut self.canvas, &self.photos[j], b, 9.);
            } else {
                let j = i.saturating_sub(3);
                widgets::cover(&mut self.canvas, &self.personal.backgrounds[j], b, 9.);
            }
            let hit = r(b.x, b.y, b.w, b.h + 23.);
            self.canvas.center(
                r(b.x, b.bottom() + 2., b.w, 21.),
                label,
                12.,
                if active { t.accent } else { t.ink },
                active,
            );
            self.add(Some(PREFS), hit, op, label);
        }
    }
    fn glass_dock(&mut self, a: Rect, t: Theme) {
        let a = if a.h > 420. {
            let height = (a.h * 0.26).min(162.);
            let preview = r(a.x, a.y, a.w - 4., height);
            widgets::cover(&mut self.canvas, &self.photos[0], preview, 15.);
            let b = preview.inset(17.);
            let level = self.personal.finish.blur;
            let photo = &self.photos[0];
            let sample = self.personal.samples[level].get_or_insert_with(|| {
                let source = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(
                    photo.width(),
                    photo.height(),
                    photo.data(),
                )
                .unwrap();
                let width = [112, 50, 22][level];
                let size = tiny_skia::IntSize::from_wh(width, width * 3 / 5).unwrap();
                tiny_skia::Pixmap::from_vec(
                    image::imageops::thumbnail(&source, width, size.height()).into_raw(),
                    size,
                )
                .unwrap()
            });
            let pane = r(b.x, b.y, (b.w * 0.62).max(148.), b.h);
            let h = preview.w * 0.6;
            self.canvas.picture(
                sample,
                r(preview.x, preview.y + (preview.h - h) * 0.5, preview.w, h),
                pane,
                13.,
            );
            self.canvas
                .alpha(pane, 13., t.head, (153 + self.canvas.tint) as u8);
            self.canvas
                .icon(PREFS, pane.x + 33., pane.y + pane.h / 2., 38.);
            self.canvas.text(
                r(pane.x + 62., pane.y, pane.w - 68., pane.h),
                tr!("시스템 설정", "Settings"),
                15.,
                t.ink,
                true,
            );
            r(a.x, a.y + height + 17., a.w, a.h - height - 17.)
        } else {
            a
        };
        let compact = a.h < 220.;
        let step = (a.h * 0.18).clamp(27., 61.);
        let pad = if a.w < 405. { 56. } else { 96. };
        let dx = (a.w - pad) / 3.;
        for (j, (title, options)) in [
            (
                tr!("투명도", "Opacity"),
                [
                    tr!("높게", "High"),
                    tr!("기본", "Default"),
                    tr!("낮게", "Low"),
                ],
            ),
            (
                tr!("흐림", "Blur"),
                [
                    tr!("약하게", "Light"),
                    tr!("보통", "Medium"),
                    tr!("강하게", "Strong"),
                ],
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = a.y + j as f32 * step;
            let h = step.min(45.) - 4.;
            self.canvas.text(r(a.x, y, pad, h), title, 13., t.ink, true);
            for (i, name) in options.into_iter().enumerate() {
                let (action, sel) = if j == 0 {
                    (Tint(i), self.personal.finish.tint)
                } else {
                    (Blur(i), self.personal.finish.blur)
                };
                self.personal_button(
                    r(a.x + pad + dx * i as f32, y, dx - 4., h),
                    action,
                    name,
                    i == sel,
                    t,
                );
            }
        }
        let y = a.y + step * 2.;
        let head = if compact { 24. } else { 42. };
        self.canvas.text(
            r(a.x, y, a.w - 88., head),
            tr!("독에서 바꿀 앱 두 개 선택", "Select two apps to swap"),
            if a.w < 330. { 11. } else { 14. },
            t.ink,
            true,
        );
        self.personal_button(
            r(a.right() - 84., y, 80., head - 3.),
            Reset,
            tr!("기본값", "Reset"),
            false,
            t,
        );
        let cols = if a.w >= 770. { DOCK.len() - 1 } else { 5 };
        let dx = a.w / cols as f32;
        let dy = ((a.bottom() - y - head) / (DOCK.len() - 1).div_ceil(cols) as f32).clamp(20., 96.);
        let labels = dy > 64. && dx > 51.;
        let size = (dy - if labels { 28. } else { 5. }).min(dx - 8.).min(46.);
        let finish = self.personal.finish.clone();
        for (slot, id) in finish.order.into_iter().enumerate() {
            let b = r(
                a.x + (slot % cols) as f32 * dx,
                y + head + (slot / cols) as f32 * dy,
                dx - 4.,
                dy - 2.,
            );
            let op = Op::Personal(Swap(slot));
            let active = self.personal.swap == Some(slot) || self.hot(op);
            self.canvas.alpha(
                b,
                11.,
                if active { t.selected } else { t.bg },
                if active { 230 } else { 135 },
            );
            self.canvas.icon(
                id,
                b.x + b.w / 2.,
                b.y + (b.h - if labels { 19. } else { 0. }) / 2.,
                size,
            );
            if labels {
                self.canvas.center(
                    r(b.x, b.bottom() - 24., b.w, 21.),
                    [
                        tr!("파일", "Files"),
                        tr!("노트", "Notes"),
                        tr!("터미널", "Terminal"),
                        tr!("모니터", "Monitor"),
                        tr!("설정", "Settings"),
                        tr!("갤러리", "Gallery"),
                        tr!("음악", "Music"),
                        tr!("프로필", "Profile"),
                        tr!("프로젝트", "Projects"),
                        tr!("타임라인", "Timeline"),
                        tr!("스튜디오", "Studio"),
                        tr!("개러지", "Garage"),
                    ][id],
                    11.,
                    t.ink,
                    true,
                );
            }
            self.add(Some(PREFS), b, op, app_names()[id]);
        }
    }
    fn presets(&mut self, a: Rect, t: Theme) {
        let compact = a.h < 210.;
        let top = if compact { 0. } else { 47. };
        if !compact {
            self.canvas.text(
                r(a.x, a.y, a.w, 30.),
                tr!(
                    "색상 · 배경 · 유리 효과 · 독 · 동작 효과",
                    "Colors · wallpaper · glass · dock · motion"
                ),
                if a.w < 360. { 12. } else { 14. },
                t.muted,
                false,
            );
        }
        let dx = a.w / 3.;
        let h = (a.h - top - 49.).min(162.);
        for (i, label) in slots().into_iter().enumerate() {
            let b = r(a.x + dx * i as f32 + 2., a.y + top, dx - 8., h);
            let op = Op::Personal(Slot(i));
            let active = i == self.personal.slot;
            if active || self.hot(op) {
                self.canvas.panel(b.inset(-2.), 14., t.accent);
            }
            self.canvas.panel(b, 13., t.bg);
            if let Some(s) = &self.personal.slots[i] {
                let (_, c1, c2, _) = PALETTES[s.palette];
                self.canvas
                    .enamel(r(b.x + 5., b.y + 5., b.w - 10., b.h - 32.), 9., c1, c2);
                self.canvas.circle(
                    b.x + b.w / 2.,
                    b.y + (b.h - 26.) / 2.,
                    11.,
                    ACCENTS[s.accent],
                );
            } else {
                self.canvas.center(
                    r(b.x, b.y, b.w, b.h - 24.),
                    tr!("비어 있음", "Empty"),
                    12.,
                    t.muted,
                    false,
                );
            }
            self.canvas
                .center(r(b.x, b.bottom() - 26., b.w, 23.), label, 12., t.ink, true);
            self.add(Some(PREFS), b, op, label);
        }
        let y = a.y + top + h + 10.;
        let used = self.personal.slots[self.personal.slot].is_some();
        self.personal_button(
            r(a.x, y, 94., 35.),
            Save,
            if used {
                tr!("덮어쓰기", "Replace")
            } else {
                tr!("현재 설정 저장", "Save current theme")
            },
            false,
            t,
        );
        if used {
            self.personal_button(
                r(a.x + 100., y, 70., 35.),
                Apply,
                tr!("적용", "Apply"),
                true,
                t,
            );
        }
        self.canvas.text(
            r(a.x + 179., y, a.w - 179., 35.),
            self.personal.message,
            12.,
            t.muted,
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_timeline_position_is_skipped_without_reordering_other_apps() {
        let mut os = Desktop::new("/", &[], false);
        os.personal.finish =
            serde_json::from_str(r#"{"order":[9,1,2,3,4,5,6,7,8,0],"tint":1,"blur":1}"#).unwrap();
        assert!(os.personal.finish.valid());
        assert_eq!(os.dock_slot(TIMELINE), 0);
        assert_eq!(os.dock_slot(READER), 1);
        assert_eq!(os.dock_slot(FILES), 9);
        assert_eq!(os.dock_slot(GARAGE), 10);
        os.personal_action(Swap(0));
        os.personal_action(Swap(9));
        assert_eq!(os.dock_slot(GARAGE), 1);
        assert_eq!(os.dock_slot(READER), 10);
        assert_eq!(os.dock_slot(TERM), 2);
    }
    #[test]
    fn saved_theme_restores_renderer_and_app_positions() {
        let mut os = Desktop::new("/", &[], false);
        for a in [Tint(2), Blur(2), Swap(0), Swap(PROJECTS), Save, Reset] {
            os.personal_action(a);
        }
        assert_eq!(os.dock_slot(FILES), 1);
        os.personal_action(Apply);
        assert_eq!(os.dock_order()[1], Op::Dock(PROJECTS));
        assert_eq!(os.dock_slot(FILES), 9);
        assert_eq!((os.canvas.tint, os.canvas.blur), (64, 18.));
        let mut bad = os.personal.finish.clone();
        bad.order[1] = bad.order[0];
        assert!(!bad.valid());
    }
}
