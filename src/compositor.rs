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

// CPU surfaces 0..N are windows, N is the dashboard.
const POPUP: usize = N + 1;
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
    // Move the complete surface, including glyphs. Only the current menu
    // receives input, even when the previous one is still fading out.
    pub(super) fn popup_surface(
        &mut self,
        area: Rect,
        t: design::Theme,
        paint: fn(&mut Self, Rect, design::Theme),
    ) {
        let start = self.hits.len();
        let transform = self.transform_for(POPUP);
        if let Some(g) = &mut self.canvas.gpu {
            g.layer(N * 2 + 7, area.inset(-32.), transform);
        } else if self.motion.popup_phase < 1. {
            self.canvas.begin_layer();
            paint(self, area, t);
            self.retain_layer(POPUP, area, start);
            return;
        }
        paint(self, area, t);
        if self.menu != self.motion.popup {
            self.hits.truncate(start);
        } else {
            for hit in &mut self.hits[start..] {
                hit.area.y += transform.2;
            }
        }
        if self.focus.is_some() {
            self.gpu_layer(N * 2 + 8, r(0., 0., self.wm.w, self.wm.h));
        }
    }
    pub(super) fn dashboard_surface(&mut self, t: design::Theme, open: bool) {
        if self.canvas.gpu.is_some() {
            self.gpu_layer(
                N,
                widgets::dashboard_bounds(self.wm.w, self.wm.h).inset(-32.),
            );
            let start = self.hits.len();
            self.widget_dashboard(t);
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
        self.widget_dashboard(t);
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
        if id == POPUP {
            let progress = design::ease(self.motion.popup_phase);
            let travel = match self.motion.popup {
                1 => -10.,
                3 if self.context.1 > self.wm.h - 215. => 6.,
                3 => -6.,
                4 => 10.,
                _ => 16.,
            };
            let dy = (travel * (1. - progress) * self.canvas.scale).round() / self.canvas.scale;
            return (1., 0., dy, progress);
        }
        let ease = design::ease(if id == N {
            self.motion.panel
        } else {
            self.reveal[id]
        });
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
        // A closing app fades in place. Minimized windows still return to the dock.
        if self.motion.closing[id] {
            let scale = 0.94 + 0.06 * ease;
            return (
                scale,
                (1. - scale) * (area.x + area.w * 0.5),
                (1. - scale) * (area.y + area.h * 0.5) + 10. * (1. - ease),
                ease,
            );
        }

        let initial = 0.24;
        let dx = design::dock_x(w, self.dock_slot(id)) - initial * (area.x + area.w * 0.5);
        let dy = h - 35. - initial * (area.y + area.h * 0.5);
        (
            initial + (1. - initial) * ease,
            (1. - ease) * dx,
            (1. - ease) * (dy - 40. * ease),
            ease,
        )
    }
    pub(super) fn panel_hits(&mut self) {
        let id = if self.menu == 5 {
            N
        } else if self.menu != 0 && self.menu == self.motion.popup {
            POPUP
        } else {
            return;
        };
        let (scale, dx, dy, _) = self.transform_for(id);
        if let Some(layer) = self.scene.layers.iter().find(|l| l.id == id) {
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
            || self.scene.layers.iter().any(|l| l.id == POPUP)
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
            if id == POPUP {
                if self.motion.popup_phase == 0. || self.motion.popup_phase == 1. {
                    return false;
                }
                continue;
            }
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
        if self.scene.layers.iter().any(|l| l.id >= N) {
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
        let dock_hit = |op: Option<Op>| op.is_some_and(|o| design::DOCK.contains(&o));
        let old = self.scene.previous_hover;
        let new = self.hover;
        if old != new
            && [old, new]
                .into_iter()
                .any(|op| op.is_some_and(|o| self.hits.iter().any(|h| h.op == o)) && !dock_hit(op))
        {
            return false;
        }
        let dock = dock_hit(old) || dock_hit(new) || old_lift != self.lift;
        let Some(patch) = self.scene.dock.as_ref().filter(|_| dock) else {
            return false;
        };
        let len = self.hits.len();
        patch.restore(&mut self.canvas);
        self.scene.damage = Some(patch.bounds);
        self.dock_icons(t);
        self.hits.truncate(len);
        true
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
    fn closing_stays_near_the_window_while_minimizing_moves_to_the_dock() {
        let mut os = Desktop::new("/", &[], false);
        os.wm.size(1200., 800.);
        os.launch(TERM);
        os.wm.tick(1.);
        os.reveal[TERM] = 1.;
        os.wm.hide(TERM, false);
        os.tick_windows(100.);
        let minimized = os.transform_for(TERM);
        os.reveal[TERM] = 1.;
        os.wm.hide(TERM, true);
        os.tick_windows(100.);
        let closed = os.transform_for(TERM);
        assert!(closed.0 > minimized.0 && closed.2 < minimized.2);
        os.wm.show(TERM);
        os.tick_windows(0.);
        assert_eq!(os.transform_for(TERM), closed);
        os.tick_windows(100.);
        assert_eq!(os.transform_for(TERM), (1., 0., 0., 1.));
    }
    #[test]
    fn popup_reuses_surface_and_closing_disables_input() {
        let mut os = Desktop::new("/", &[], false);
        os.resize(800., 700., 1.);
        os.menu = 2;
        os.boot = false;
        os.frame(0.);
        let generation = os.surface_generation();
        let track_y = |os: &Desktop| {
            os.hits
                .iter()
                .find(|h| h.op == Op::Brightness)
                .map(|h| h.area.y)
        };
        let y = track_y(&os).unwrap();
        os.frame(33.);
        assert_eq!(os.surface_generation(), generation);
        assert!(track_y(&os).unwrap() < y);
        os.menu = 0;
        os.invalidate();
        os.frame(49.);
        assert!(track_y(&os).is_none());
        assert!(!os.surfaces().is_empty());
        for i in 4..20 {
            os.frame(i as f64 * 17.);
        }
        assert!(os.surfaces().is_empty());
        assert!(!os.pending());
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
