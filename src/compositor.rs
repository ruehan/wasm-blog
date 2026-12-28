//! The guest owns the scene and its transforms. The host samples the resulting
//! premultiplied surfaces, uploading each transition texture just once.
use super::*;
use tiny_skia::{IntRect, Pixmap};

pub(super) struct Patch {
    pub area: Rect,
    bounds: IntRect,
    pixels: Pixmap,
}
impl Patch {
    pub fn capture(canvas: &Canvas, area: Rect) -> Self {
        let z = canvas.scale;
        let x = (area.x * z).floor() as i32;
        let y = (area.y * z).floor() as i32;
        let right = (area.right() * z).ceil() as i32;
        let bottom = (area.bottom() * z).ceil() as i32;
        let bounds = IntRect::from_ltrb(
            x.max(0),
            y.max(0),
            right.min(canvas.buf.width() as i32),
            bottom.min(canvas.buf.height() as i32),
        )
        .unwrap();
        let pixels = canvas.buf.clone_rect(bounds).unwrap();
        Self {
            area,
            bounds,
            pixels,
        }
    }
    fn blend(&self, canvas: &mut Canvas) {
        canvas.buf.draw_pixmap(
            self.bounds.x(),
            self.bounds.y(),
            self.pixels.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }
    fn restore(&self, canvas: &mut Canvas) {
        let stride = canvas.buf.width() as usize * 4;
        let width = self.pixels.width() as usize * 4;
        let start = self.bounds.y() as usize * stride + self.bounds.x() as usize * 4;
        for (dst, src) in canvas.buf.data_mut()[start..]
            .chunks_mut(stride)
            .zip(self.pixels.data().chunks_exact(width))
        {
            dst[..width].copy_from_slice(src);
        }
    }
}

struct Surface {
    id: usize,
    patch: Patch,
    hits: Vec<Hit>,
}
#[derive(Default)]
pub(super) struct Scene {
    layers: Vec<Surface>,
    pub panel: Option<Patch>,
    generation: u32,
    pub dock: Option<Patch>,
    pub apps: Option<Patch>,
    pub damage: Option<IntRect>,
    pub hover_only: bool,
    pub stable: bool,
    pub theme: Option<design::Theme>,
    pub previous_hover: Option<Op>,
    pub base_hits: usize,
}

impl Desktop {
    pub(super) fn reset_scene(&mut self, t: design::Theme) {
        let scene = &mut self.scene;
        scene.layers.clear();
        if self.menu != 0 || self.motion.panel == 0. {
            scene.panel = None;
        }
        scene.generation = scene.generation.wrapping_add(1);
        scene.dock = None;
        scene.apps = None;
        scene.damage = None;
        scene.stable = false;
        scene.theme = Some(t);
    }
    pub(super) fn retain_layer(&mut self, id: usize, area: Rect, start: usize) {
        let patch = Patch::capture(&self.canvas, area.inset(-32.));
        self.canvas.finish_layer();
        let hits = self.hits.split_off(start);
        self.scene.layers.push(Surface { id, patch, hits });
    }
    pub(super) fn dashboard_surface(&mut self, t: design::Theme, open: bool) {
        if self.canvas.gpu.is_some() {
            self.gpu_layer(
                N,
                widgets::dashboard_bounds(self.wm.w, self.wm.h).inset(-32.),
            );
            let start = self.hits.len();
            self.dashboard(t);
            let (scale, dx, dy, _) = self.transform_for(N);
            if open {
                for hit in &mut self.hits[start..] {
                    let a = hit.area;
                    hit.area = r(dx + a.x * scale, dy + a.y * scale, a.w * scale, a.h * scale);
                }
            } else {
                self.hits.truncate(start);
            }
            return;
        }
        if !open && let Some(patch) = self.scene.panel.take() {
            self.scene.layers.push(Surface {
                id: N,
                patch,
                hits: Vec::new(),
            });
            return;
        }
        let start = self.hits.len();
        self.canvas.begin_layer();
        self.dashboard(t);
        let area = widgets::dashboard_bounds(self.wm.w, self.wm.h);
        if self.motion.panel < 1. {
            self.retain_layer(N, area, start);
        } else {
            let patch = Patch::capture(&self.canvas, area.inset(-32.));
            self.canvas.finish_layer();
            patch.blend(&mut self.canvas);
            self.scene.panel = Some(patch);
        }
    }
    pub(super) fn transform_for(&self, id: usize) -> (f32, f32, f32, f32) {
        let phase = if id == N {
            self.motion.panel
        } else {
            self.reveal[id]
        };
        let ease = phase * phase * (3. - 2. * phase);
        let (w, h) = (self.wm.w, self.wm.h);
        if id == N {
            let scale = 0.92 + 0.08 * ease;
            return (
                scale,
                (1. - scale) * w * 0.5,
                (1. - scale) * (h - 76.) + 32. * (1. - ease),
                ease,
            );
        }
        if self.motion.slide != 0. {
            let sign = if self.wm.visible(id) { 1. } else { -1. };
            return (
                1.,
                sign * self.motion.slide * (1. - ease) * w * 0.42,
                0.,
                ease,
            );
        }
        let area = self.wm.windows[id].pos;
        let dx =
            (1. - ease) * (design::dock_x(w, self.dock_slot(id)) - 0.14 * (area.x + area.w * 0.5));
        let dy = (1. - ease) * (h - 35. - 0.14 * (area.y + area.h * 0.5));
        (
            0.14 + 0.86 * ease,
            dx,
            dy - 56. * ease * (1. - ease),
            ease.sqrt(),
        )
    }
    pub(super) fn panel_hits(&mut self) {
        if !matches!(self.menu, 5 | 6) {
            return;
        }
        let (scale, dx, dy, _) = self.transform_for(N);
        if let Some(layer) = self.scene.layers.iter().find(|l| l.id == N) {
            self.hits.extend(layer.hits.iter().copied().map(|mut hit| {
                let a = hit.area;
                hit.area = r(dx + a.x * scale, dy + a.y * scale, a.w * scale, a.h * scale);
                hit
            }));
        }
    }
    // Merge settled surfaces once. A split or changed stacking order needs
    // a full layout pass to rebuild dividers and occluded controls.
    pub(super) fn finish_transition(&mut self) -> bool {
        if self.scene.layers.is_empty()
            || self.wm.dragging()
            || self.wm.split()
            || self.focus.is_some()
            || self.pressed.is_some()
            || self.scene.layers.iter().any(|l| {
                l.id != N
                    && self.reveal[l.id] == 1.
                    && (self.menu != 0
                        || l.id != self.wm.front
                        || self.wm.windows[l.id].pos.inset(-32.) != l.patch.area)
            })
        {
            return false;
        }
        let (Some(dock), Some(theme)) = (self.scene.dock.take(), self.scene.theme) else {
            return false;
        };
        dock.restore(&mut self.canvas);
        self.hits.truncate(self.scene.base_hits);
        for layer in self.scene.layers.drain(..) {
            if (layer.id == N && self.motion.panel == 0.)
                || (layer.id != N && self.reveal[layer.id] == 0.)
            {
                continue;
            }
            let patch = layer.patch;
            patch.blend(&mut self.canvas);
            if layer.id == N {
                self.scene.panel = Some(patch);
            }
            self.hits.extend(layer.hits);
        }
        self.scene.dock = Some(Patch::capture(&self.canvas, dock.area));
        let len = self.hits.len();
        self.dock_icons(theme);
        self.hits.truncate(len);
        self.scene.generation = self.scene.generation.wrapping_add(1);
        self.scene.stable = true;
        self.refresh_controls();
        true
    }
    pub(super) fn reuse_transition(&mut self) -> bool {
        if self.scene.layers.is_empty() || self.wm.dragging() {
            return false;
        }
        for layer in &self.scene.layers {
            let id = layer.id;
            let phase = if id == N {
                self.motion.panel
            } else {
                self.reveal[id]
            };
            if phase == 0.
                || phase == 1.
                || (id != N && self.wm.windows[id].pos.inset(-32.) != layer.patch.area)
            {
                return false;
            }
        }
        if matches!(self.menu, 5 | 6) && self.scene.layers.iter().any(|l| l.id == N) {
            self.hits.truncate(self.scene.base_hits);
            self.panel_hits();
            self.refresh_controls();
        }
        true
    }
    pub(super) fn repaint_hover(&mut self, old_lift: [f32; design::DOCK.len()]) -> bool {
        let Some(t) = self.scene.theme else {
            return false;
        };
        if !self.scene.stable
            || self.focus.is_some()
            || self.pressed.is_some()
            || self.wm.dragging()
        {
            return false;
        }
        let app_hit = |op: Option<Op>| {
            op.is_some_and(|o| {
                !matches!(o, Op::DashboardTab(_))
                    && self.scene.apps.as_ref().is_some_and(|patch| {
                        self.hits
                            .iter()
                            .any(|h| h.op == o && patch.area.has(h.area.x + 1., h.area.y + 1.))
                    })
            })
        };
        let dock_hit = |op: Option<Op>| op.is_some_and(|o| design::DOCK.contains(&o));
        let old = self.scene.previous_hover;
        let new = self.hover;
        if old != new
            && [old, new].into_iter().any(|op| {
                op.is_some_and(|o| self.hits.iter().any(|h| h.op == o))
                    && !dock_hit(op)
                    && !app_hit(op)
            })
        {
            return false;
        }
        let apps = app_hit(old) || app_hit(new) || self.motion.apps.iter().any(|&a| a > 0.);
        let dock = dock_hit(old) || dock_hit(new) || old_lift != self.lift;
        if !apps && !dock {
            return false;
        }
        let len = self.hits.len();
        let mut damage = None;
        if apps && let Some(patch) = &self.scene.apps {
            let area = patch.area;
            patch.restore(&mut self.canvas);
            damage = Some(patch.bounds);
            self.app_icons(area, t);
        }
        if dock && let Some(patch) = &self.scene.dock {
            patch.restore(&mut self.canvas);
            let b = patch.bounds;
            damage = Some(if let Some(a) = damage {
                IntRect::from_ltrb(
                    a.left().min(b.left()),
                    a.top().min(b.top()),
                    a.right().max(b.right()),
                    a.bottom().max(b.bottom()),
                )
                .unwrap()
            } else {
                b
            });
            self.dock_icons(t);
        }
        self.hits.truncate(len);
        self.scene.damage = damage;
        damage.is_some()
    }
}

#[wasm_bindgen]
impl Desktop {
    pub fn damage(&self) -> Vec<u32> {
        if let Some(b) = self.scene.damage {
            vec![b.x() as u32, b.y() as u32, b.width(), b.height()]
        } else {
            vec![0, 0, self.width(), self.height()]
        }
    }
    pub fn surface_generation(&self) -> u32 {
        self.scene.generation
    }
    pub fn surfaces(&self) -> Vec<f32> {
        let z = self.canvas.scale;
        let mut out = Vec::new();
        for layer in &self.scene.layers {
            let (s, dx, dy, alpha) = self.transform_for(layer.id);
            let b = layer.patch.bounds;
            out.extend_from_slice(&[
                b.width() as f32,
                b.height() as f32,
                dx * z + s * b.x() as f32,
                dy * z + s * b.y() as f32,
                s,
                alpha,
            ]);
        }
        out
    }
    pub fn surface_pixels(&self, index: usize) -> *const u8 {
        self.scene.layers[index].patch.pixels.data().as_ptr()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_restore_clips_to_physical_pixels() {
        let mut canvas = Canvas::new();
        canvas.buf = Pixmap::new(12, 10).unwrap();
        canvas.scale = 1.5;
        canvas.buf.fill(tiny_skia::Color::WHITE);
        let patch = Patch::capture(&canvas, r(2.5, 3., 8., 6.));
        canvas.buf.fill(tiny_skia::Color::BLACK);
        patch.restore(&mut canvas);
        for y in 0..10 {
            for x in 0..12 {
                assert_eq!(
                    canvas.buf.pixel(x, y).unwrap().red(),
                    if x >= 3 && y >= 4 { 255 } else { 0 }
                );
            }
        }
    }

    #[test]
    fn closing_reuses_dashboard_until_settled() {
        let mut data = Vec::new();
        for value in ["posts/test.md", "# Test"] {
            data.extend((value.len() as u32).to_le_bytes());
            data.extend(value.as_bytes());
        }
        let mut os = Desktop::new("/", &data, false);
        os.resize(800., 700., 1.);
        for i in 0..30 {
            os.frame(i as f64 * 17.);
        }
        let ptr = os.scene.panel.as_ref().unwrap().pixels.data().as_ptr();
        os.key("Escape", false);
        os.frame(510.);
        assert_eq!(os.surface_pixels(0), ptr);
        let generation = os.surface_generation();
        let first = os.surfaces();
        os.frame(527.);
        assert_eq!(generation, os.surface_generation());
        assert!(os.surfaces()[5] < first[5]);
        for i in 32..55 {
            os.frame(i as f64 * 17.);
        }
        assert!(os.surfaces().is_empty());
        assert!(os.scene.stable);
    }
}
