//! Device-independent display list. Positions are in physical pixels, without
//! transforms baked in, so a moving window can reuse its rasterized surface.
use super::*;
use cosmic_text::{CacheKey, SwashImage};
use std::collections::HashMap;
use tiny_skia::{FillRule, Mask, Path, Pixmap, Transform};

// Wire values used by the fragment shader in web/scene.js.
#[repr(u8)]
pub enum Material {
    Solid = 0,
    Gradient = 1,
    Shadow = 2,
    Line = 3,
    Mask = 4,
    Image = 5,
    Reflection = 6,
    Glass = 7,
    Wallpaper = 8,
}

const SIDE: usize = 2048;
#[derive(Default)]
pub struct List {
    pub scale: f32,
    commands: Vec<f32>,
    layers: Vec<f32>,
    images: Vec<u32>,
    seen: HashMap<usize, u32>,
    atlas: Vec<u8>,
    glyphs: HashMap<CacheKey, (usize, usize)>,
    paths: HashMap<Vec<u32>, (usize, usize)>,
    x: usize,
    y: usize,
    bottom: usize,
    dirty: usize,
    epoch: u32,
}
impl List {
    pub fn begin(&mut self, scale: f32) {
        self.scale = scale;
        self.commands.clear();
        self.layers.clear();
        self.images.clear();
        if self.bottom > SIDE * 3 / 4 || self.paths.len() > 256 {
            self.glyphs.clear();
            self.paths.clear();
            self.seen.clear();
            self.x = 0;
            self.y = 0;
            self.bottom = 0;
            self.epoch += 1;
        }
        self.dirty = self.bottom;
    }
    pub fn forget_wallpaper(&mut self) {
        self.seen.clear();
        self.epoch += 1;
    }
    fn image(&mut self, p: &Pixmap) -> u32 {
        let ptr = p.data().as_ptr() as usize;
        let next = self.seen.len() as u32 + 1;
        *self.seen.entry(ptr).or_insert_with(|| {
            self.images
                .extend([next, ptr as u32, p.width(), p.height()]);
            next
        })
    }
    // The wallpaper material uses all six remaining floats for RGB stops.
    pub fn wallpaper(&mut self, area: Rect, variant: usize) {
        let variant = if variant == 7 { 0 } else { variant };
        let [sky, glow, ice, blue, violet, deep] =
            crate::wallpaper::palette(variant).map(|v| v as f32);
        self.commands.extend([
            0.,
            0.,
            area.w * self.scale,
            area.h * self.scale,
            sky,
            Material::Wallpaper as u8 as f32,
            glow,
            variant as f32,
            ice,
            blue,
            violet,
            deep,
        ]);
    }
    pub fn picture(&mut self, p: &Pixmap, area: Rect, clip: Rect, rad: f32, opacity: f32) {
        let id = self.image(p);
        let z = self.scale;
        self.quad(
            clip,
            rad,
            Material::Image,
            id,
            opacity,
            [area.x * z, area.y * z, area.w * z, area.h * z],
        );
    }
    pub fn layer(&mut self, id: usize, a: Rect, (s, dx, dy, alpha): (f32, f32, f32, f32)) {
        let z = self.scale;
        let x = (a.x * z).floor();
        let y = (a.y * z).floor();
        self.layers.extend([
            id as f32,
            (self.commands.len() / 12) as f32,
            x,
            y,
            (a.right() * z).ceil() - x,
            (a.bottom() * z).ceil() - y,
            s,
            dx * z,
            dy * z,
            alpha,
        ]);
    }
    // Three vec4s per instance: geometry, material, material-specific data.
    pub fn quad(
        &mut self,
        a: Rect,
        rad: f32,
        kind: Material,
        color: u32,
        alpha: f32,
        extra: [f32; 4],
    ) {
        let z = self.scale;
        self.commands.extend([
            a.x * z,
            a.y * z,
            a.w * z,
            a.h * z,
            rad * z,
            kind as u8 as f32,
            color as f32,
            alpha,
        ]);
        self.commands.extend(extra);
    }
    pub fn line(&mut self, points: &[(f32, f32)], width: f32, c: u32) {
        let z = self.scale;
        let d = width * 0.5;
        for pair in points.windows(2) {
            let [(x, y), (u, v)] = [pair[0], pair[1]];
            self.quad(
                r(
                    x.min(u) - d,
                    y.min(v) - d,
                    (x - u).abs() + width,
                    (y - v).abs() + width,
                ),
                d,
                Material::Line,
                c,
                1.,
                [x * z, y * z, u * z, v * z],
            );
        }
    }
    fn pack(&mut self, w: usize, h: usize, data: &[u8]) -> (usize, usize) {
        if self.x + w > SIDE {
            self.y = self.bottom;
            self.x = 0;
        }
        self.bottom = self.bottom.max(self.y + h);
        self.dirty = self.dirty.min(self.y);
        if self.bottom * SIDE > self.atlas.len() {
            self.atlas.resize(self.bottom * SIDE, 0);
        }
        for row in 0..h {
            let dest = (self.y + row) * SIDE + self.x;
            self.atlas[dest..dest + w].copy_from_slice(&data[row * w..row * w + w]);
        }
        self.x += w;
        (self.x - w, self.y)
    }
    fn mask(&mut self, a: Rect, uv: (usize, usize), c: u32, alpha: u8) {
        self.commands.extend([
            a.x,
            a.y,
            a.w,
            a.h,
            0.,
            Material::Mask as u8 as f32,
            c as f32,
            alpha as f32 / 255.,
            uv.0 as f32,
            uv.1 as f32,
            0.,
            0.,
        ]);
    }
    pub fn glyph(
        &mut self,
        key: CacheKey,
        img: &SwashImage,
        origin: (i32, i32),
        clip: [i32; 4],
        c: u32,
    ) {
        let p = img.placement;
        let (w, h) = (p.width as usize, p.height as usize);
        let (x, y) = (origin.0 + p.left, origin.1 - p.top);
        let [left, top, right, bottom] = clip;
        let (l, t) = (x.max(left), y.max(top));
        let (rgt, btm) = ((x + w as i32).min(right), (y + h as i32).min(bottom));
        if l >= rgt || t >= btm || w > SIDE {
            return;
        }
        let (u, v) = if let Some(&uv) = self.glyphs.get(&key) {
            uv
        } else {
            let uv = self.pack(w, h, &img.data);
            self.glyphs.insert(key, uv);
            uv
        };
        self.mask(
            r(l as f32, t as f32, (rgt - l) as f32, (btm - t) as f32),
            (u + (l - x) as usize, v + (t - y) as usize),
            c,
            255,
        );
    }
    // Arbitrary paths (ribbon and graph) share the single-channel atlas.
    pub fn path(&mut self, p: &Path, c: u32, alpha: u8) {
        let z = self.scale;
        let b = p.bounds();
        let x = (b.left() * z).floor();
        let y = (b.top() * z).floor();
        let w = (b.right() * z).ceil() - x;
        let h = (b.bottom() * z).ceil() - y;
        if w <= 0. || h <= 0. || w > SIDE as f32 {
            return;
        }
        let key = p
            .points()
            .iter()
            .flat_map(|v| [v.x.to_bits(), v.y.to_bits()])
            .collect::<Vec<_>>();
        let uv = if let Some(&uv) = self.paths.get(&key) {
            uv
        } else {
            let mut mask = Mask::new(w as u32, h as u32).unwrap();
            mask.fill_path(
                p,
                FillRule::Winding,
                true,
                Transform::from_row(z, 0., 0., z, -x, -y),
            );
            let uv = self.pack(w as usize, h as usize, mask.data());
            self.paths.insert(key, uv);
            uv
        };
        self.mask(r(x, y, w, h), uv, c, alpha);
    }
}
#[wasm_bindgen]
impl Desktop {
    pub fn gpu_mode(&mut self, enabled: bool) {
        self.canvas.gpu = enabled.then(List::default);
        self.scene = Default::default();
        if self.wm.w > 0. && self.wm.h > 0. {
            self.canvas
                .resize(self.wm.w, self.wm.h, self.canvas.scale, self.wallpaper);
        }
        self.invalidate();
    }
    pub fn gpu_commands(&self) -> Vec<f32> {
        self.canvas.gpu.as_ref().unwrap().commands.clone()
    }
    pub fn gpu_layers(&self) -> Vec<f32> {
        self.canvas.gpu.as_ref().unwrap().layers.clone()
    }
    pub fn gpu_images(&self) -> Vec<u32> {
        self.canvas.gpu.as_ref().unwrap().images.clone()
    }
    pub fn gpu_masks(&self) -> Vec<u32> {
        let g = self.canvas.gpu.as_ref().unwrap();
        vec![
            g.atlas.as_ptr() as u32,
            SIDE as u32,
            if g.bottom > SIDE { 0 } else { g.dirty as u32 },
            g.bottom as u32,
            g.epoch,
        ]
    }
}
impl Desktop {
    pub(super) fn gpu_layer(&mut self, id: usize, area: Rect) {
        let transform = if id <= N {
            self.transform_for(id)
        } else {
            (1., 0., 0., 1.)
        };
        if let Some(g) = &mut self.canvas.gpu {
            g.layer(id, area, transform);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_reuse_pixels_and_upload_only_changed_rows() {
        let mut g = List::default();
        g.begin(1.);
        assert_eq!(g.pack(SIDE - 1, 1, &vec![255; SIDE - 1]), (0, 0));
        assert_eq!(g.pack(2, 2, &[1, 2, 3, 4]), (0, 1));
        assert_eq!(&g.atlas[SIDE * 2..SIDE * 2 + 2], &[3, 4]);
        g.begin(1.);
        assert_eq!(g.dirty, g.bottom);
        assert_eq!(g.pack(2, 1, &[5, 6]), (2, 1));
        assert_eq!(g.dirty, 1);
        assert_eq!(&g.atlas[SIDE..SIDE + 4], &[1, 2, 5, 6]);
    }

    #[test]
    fn native_display_list_and_device_loss() {
        let mut volume = Vec::new();
        for s in [
            "posts/test.md",
            "# 글",
            "gallery/a.txt",
            "앨범\n설명\n@coast|사진",
        ] {
            volume.extend((s.len() as u32).to_le_bytes());
            volume.extend(s.as_bytes());
        }
        let mut os = Desktop::new("/", &volume, true);
        os.gpu_mode(true);
        os.resize(2560., 1440., 2.);
        os.frame(0.);
        os.frame(17.);
        assert_eq!((os.width(), os.height()), (5120, 2880));
        assert_eq!(os.canvas.buf.width(), 1);
        assert_eq!(&os.gpu_layers()[2..6], &[0., 0., 5120., 2880.]);
        assert!(
            os.gpu_commands()
                .as_chunks::<12>()
                .0
                .iter()
                .any(|c| c[5] == Material::Mask as u8 as f32)
        );
        assert!(!os.gpu_images().is_empty());
        os.invalidate();
        os.frame(34.);
        assert!(os.gpu_images().is_empty());
        os.resize(640., 480., 1.);
        os.gpu_mode(false);
        assert!(os.frame(51.));
        assert_eq!(os.canvas.buf.width(), 640);
        assert!(!os.controls.is_empty());
    }
}
