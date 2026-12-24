use crate::wm::{Rect, r};
use cosmic_text::{
    Attrs, Buffer, Color as TextColor, Family, FontSystem, Metrics, Shaping, SwashCache, Weight,
    fontdb,
};
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

pub struct Canvas {
    pub buf: Pixmap,
    pub scale: f32,
    wallpaper: Pixmap,
    icons: [Pixmap; 6],
    layer: Option<Pixmap>,
    fonts: FontSystem,
    cache: SwashCache,
}
fn rgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}
pub fn mix(a: u32, b: u32, f: f32) -> u32 {
    let f = f.clamp(0., 1.);
    let mut c = 0;
    for n in [0, 8, 16] {
        let x = ((a >> n) & 255) as f32;
        let y = ((b >> n) & 255) as f32;
        c |= ((x + (y - x) * f) as u32) << n;
    }
    c
}
fn paint(c: u32, alpha: u8) -> Paint<'static> {
    let [red, g, b] = rgb(c);
    let mut p = Paint::default();
    p.set_color_rgba8(red, g, b, alpha);
    p
}
fn rounded(a: Rect, rad: f32) -> Path {
    let d = rad.min(a.w / 2.).min(a.h / 2.).max(0.);
    let (x, y, u, v) = (a.x, a.y, a.right(), a.bottom());
    let mut p = PathBuilder::new();
    p.move_to(x + d, y);
    p.line_to(u - d, y);
    p.quad_to(u, y, u, y + d);
    p.line_to(u, v - d);
    p.quad_to(u, v, u - d, v);
    p.line_to(x + d, v);
    p.quad_to(x, v, x, v - d);
    p.line_to(x, y + d);
    p.quad_to(x, y, x + d, y);
    p.close();
    p.finish().unwrap()
}
// The six cells share one transparent texture. Box-filter the atlas once at boot.
fn load_icons() -> [Pixmap; 6] {
    let sheet = Pixmap::decode_png(include_bytes!("../assets/apps.png")).unwrap();
    let centers = [
        (282, 276),
        (767, 270),
        (1256, 274),
        (282, 751),
        (764, 750),
        (1254, 752),
    ];
    centers.map(|(cx, cy)| {
        let mut icon = Pixmap::new(112, 112).unwrap();
        for (i, pixel) in icon
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            let x = cx - 224 + i % 112 * 4;
            let y = cy - 224 + i / 112 * 4;
            let mut sum = [0u32; 4];
            for k in 0..16 {
                let idx = ((y + k / 4) * sheet.width() as usize + x + k % 4) * 4;
                for (channel, n) in sum.iter_mut().enumerate() {
                    *n += sheet.data()[idx + channel] as u32;
                }
            }
            for k in 0..4 {
                pixel[k] = (sum[k] / 16) as u8;
            }
        }
        icon
    })
}
impl Canvas {
    pub fn new() -> Self {
        let mut db = fontdb::Database::new();
        db.load_font_data(include_bytes!("../assets/GalpiText.ttf").to_vec());
        db.load_font_data(include_bytes!("../assets/GalpiBold.ttf").to_vec());
        db.set_sans_serif_family("Galpi Sans");
        Self {
            buf: Pixmap::new(1, 1).unwrap(),
            scale: 1.,
            layer: None,
            icons: load_icons(),
            wallpaper: Pixmap::new(1, 1).unwrap(),
            fonts: FontSystem::new_with_locale_and_db("ko-KR".into(), db),
            cache: SwashCache::new(),
        }
    }
    pub fn resize(&mut self, w: f32, h: f32, scale: f32, variant: usize) {
        self.layer = None;
        self.scale = scale;
        let (px, py) = ((w * scale).round() as u32, (h * scale).round() as u32);
        self.buf = Pixmap::new(px, py).unwrap();
        self.set_wallpaper(variant);
    }
    pub fn set_wallpaper(&mut self, variant: usize) {
        if self.wallpaper.width() != self.buf.width()
            || self.wallpaper.height() != self.buf.height()
        {
            self.wallpaper = self.buf.clone();
        }
        crate::wallpaper::paint(&mut self.wallpaper, variant);
    }
    pub fn begin_layer(&mut self) -> Pixmap {
        let layer = if let Some(mut cached) = self.layer.take() {
            cached.data_mut().fill(0);
            cached
        } else {
            Pixmap::new(self.buf.width(), self.buf.height()).unwrap()
        };
        std::mem::replace(&mut self.buf, layer)
    }
    pub fn end_layer(&mut self, background: Pixmap, area: Rect, x: f32, y: f32, progress: f32) {
        let layer = std::mem::replace(&mut self.buf, background);
        let scale = 0.14 + 0.86 * progress;
        let dx = (1. - progress) * (x - 0.14 * (area.x + area.w * 0.5));
        let dy = (1. - progress) * (y - 0.14 * (area.y + area.h * 0.5));
        let transform = Transform::from_row(scale, 0., 0., scale, dx * self.scale, dy * self.scale);
        let paint = tiny_skia::PixmapPaint {
            opacity: progress.sqrt(),
            quality: tiny_skia::FilterQuality::Bilinear,
            ..Default::default()
        };
        self.buf
            .draw_pixmap(0, 0, layer.as_ref(), &paint, transform, None);
        self.layer = Some(layer);
    }
    pub fn clear(&mut self) {
        self.buf.data_mut().copy_from_slice(self.wallpaper.data());
    }
    fn transform(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }
    pub fn fill(&mut self, p: &Path, c: u32, alpha: u8) {
        let t = self.transform();
        self.buf
            .fill_path(p, &paint(c, alpha), FillRule::Winding, t, None)
    }
    pub fn alpha(&mut self, a: Rect, rad: f32, c: u32, opacity: u8) {
        if a.w > 0. && a.h > 0. {
            self.fill(&rounded(a, rad), c, opacity);
        }
    }
    pub fn panel(&mut self, a: Rect, rad: f32, c: u32) {
        self.alpha(a, rad, c, 255)
    }
    pub fn circle(&mut self, x: f32, y: f32, rad: f32, c: u32) {
        self.fill(&PathBuilder::from_circle(x, y, rad).unwrap(), c, 255)
    }
    pub fn shadow(&mut self, a: Rect, rad: f32) {
        for k in (1..=10).rev() {
            let d = k as f32 * 2.;
            let mut b = a.inset(-d);
            b.y += d * 0.45;
            // Keep the underlying image intact inside translucent windows.
            let mut ring = PathBuilder::new();
            ring.push_path(&rounded(b, rad + d));
            ring.push_path(&rounded(a, rad));
            self.buf.fill_path(
                &ring.finish().unwrap(),
                &paint(0x13264d, if k < 4 { 10 } else { 4 }),
                FillRule::EvenOdd,
                self.transform(),
                None,
            );
        }
    }
    pub fn line(&mut self, pts: &[(f32, f32)], width: f32, c: u32) {
        let mut p = PathBuilder::new();
        p.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            p.line_to(x, y);
        }
        let style = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        let t = self.transform();
        if let Some(p) = p.finish() {
            self.buf.stroke_path(&p, &paint(c, 255), &style, t, None);
        }
    }
    // Glyph positions stay in physical pixels so Korean text is sharp on high-DPI panels.
    #[allow(clippy::too_many_arguments)]
    fn typeset(
        &mut self,
        a: Rect,
        s: &str,
        size: f32,
        c: u32,
        bold: bool,
        center: bool,
        wrap: bool,
        offset: f32,
    ) -> f32 {
        if a.w <= 0. || a.h <= 0. {
            return 0.;
        }
        let z = self.scale;
        let line = size * if wrap { 1.7 } else { 1.26 };
        let mut b = Buffer::new(&mut self.fonts, Metrics::new(size * z, line * z));
        if wrap {
            b.set_size(&mut self.fonts, Some(a.w * z), None);
        }
        let attrs = Attrs::new().family(Family::SansSerif).weight(if bold {
            Weight::BOLD
        } else {
            Weight::NORMAL
        });
        b.set_text(&mut self.fonts, s, &attrs, Shaping::Advanced);
        let width = b.layout_runs().next().map(|l| l.line_w).unwrap_or_default();
        let height = b.layout_runs().count() as f32 * line;
        let x0 = (a.x * z).round() as i32;
        let y0 = (a.y * z).round() as i32;
        let sx = x0
            + if center {
                ((a.w * z - width).max(0.) / 2.) as i32
            } else {
                0
            };
        let sy = y0
            + if wrap {
                -(offset * z).round() as i32
            } else {
                ((a.h - line) * z * 0.5).round() as i32
            };
        let w = self.buf.width() as i32;
        let h = self.buf.height() as i32;
        let right = ((a.right() * z) as i32).min(w);
        let bottom = ((a.bottom() * z) as i32).min(h);
        if wrap && (offset >= height || offset <= -a.h) {
            return height;
        }
        let dest = self.buf.data_mut();
        let col = rgb(c);
        b.draw(
            &mut self.fonts,
            &mut self.cache,
            TextColor::rgb(255, 255, 255),
            |x, y, _, _, color| {
                let x = x + sx;
                let y = y + sy;
                if x < x0.max(0) || x >= right || y < y0.max(0) || y >= bottom {
                    return;
                }
                let off = ((y * w + x) * 4) as usize;
                let alpha = color.a() as u32;
                for k in 0..3 {
                    let bg = dest[off + k] as u32;
                    dest[off + k] = ((col[k] as u32 * alpha + bg * (255 - alpha)) / 255) as u8;
                }
            },
        );
        height
    }
    pub fn text(&mut self, a: Rect, s: &str, size: f32, c: u32, bold: bool) {
        self.typeset(a, s, size, c, bold, false, false, 0.);
    }
    pub fn center(&mut self, a: Rect, s: &str, size: f32, c: u32, bold: bool) {
        self.typeset(a, s, size, c, bold, true, false, 0.);
    }
    pub fn body(&mut self, a: Rect, s: &str, size: f32, c: u32, bold: bool, offset: f32) -> f32 {
        self.typeset(a, s, size, c, bold, false, true, offset)
    }
    fn enamel(&mut self, a: Rect, radius: f32, top: u32, bottom: u32) {
        use tiny_skia::{Color, GradientStop, LinearGradient, Point, SpreadMode};
        let color = |value| {
            let [r, g, b] = rgb(value);
            Color::from_rgba8(r, g, b, 255)
        };
        let shader = LinearGradient::new(
            Point::from_xy(a.x, a.y),
            Point::from_xy(a.x + a.w * 0.4, a.bottom()),
            vec![
                GradientStop::new(0., color(top)),
                GradientStop::new(1., color(bottom)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        let paint = Paint {
            shader,
            ..Default::default()
        };
        self.buf.fill_path(
            &rounded(a, radius),
            &paint,
            FillRule::Winding,
            self.transform(),
            None,
        );
    }
    pub fn toggle(&mut self, x: f32, y: f32, on: bool) {
        self.panel(
            r(x - 17., y - 10., 34., 20.),
            10.,
            if on { 0x248aff } else { 0x778296 },
        );
        self.circle(x + if on { 7. } else { -7. }, y, 7., 0xffffff);
    }
    pub fn icon(&mut self, kind: usize, x: f32, y: f32, d: f32) {
        let a = r(x - d * 0.5, y - d * 0.5, d, d);
        let white = 0xffffff;

        let rect = |u: f32, v: f32, w: f32, h: f32| r(x + d * u, y + d * v, d * w, d * h);
        if kind <= 6 {
            let icon = &self.icons[kind.min(5)];
            let scale = d * self.scale / icon.width() as f32;
            let tr = Transform::from_row(scale, 0., 0., scale, a.x * self.scale, a.y * self.scale);
            let paint = tiny_skia::PixmapPaint {
                quality: tiny_skia::FilterQuality::Bilinear,
                ..Default::default()
            };
            self.buf.draw_pixmap(0, 0, icon.as_ref(), &paint, tr, None);
            return;
        }
        self.enamel(a, d * 0.32, 0x61ccff, 0x1c62f1);
        match kind {
            7 => {
                for j in -1..=1 {
                    for k in -1..=1 {
                        self.panel(
                            rect(
                                j as f32 * 0.22 - 0.071,
                                k as f32 * 0.22 - 0.071,
                                0.142,
                                0.142,
                            ),
                            d * 0.042,
                            white,
                        );
                    }
                }
            }
            _ => {
                self.panel(rect(-0.32, -0.255, 0.64, 0.435), d * 0.05, white);
                self.panel(rect(-0.16, 0.23, 0.32, 0.06), 1., white);
            }
        }
    }
}

impl Canvas {
    pub fn picture(&mut self, source: &Pixmap, area: Rect, clip: Rect, radius: f32) {
        use tiny_skia::{FilterQuality, Pattern, SpreadMode};
        let transform = Transform::from_row(
            area.w / source.width() as f32,
            0.,
            0.,
            area.h / source.height() as f32,
            area.x,
            area.y,
        );
        let paint = Paint {
            shader: Pattern::new(
                source.as_ref(),
                SpreadMode::Pad,
                FilterQuality::Bilinear,
                1.,
                transform,
            ),
            ..Default::default()
        };
        self.buf.fill_path(
            &rounded(clip, radius),
            &paint,
            FillRule::Winding,
            self.transform(),
            None,
        );
    }
    // Average small tiles of the backing surface and interpolate under the tint.
    pub fn glass(&mut self, a: Rect, radius: f32, color: u32, opacity: u8) {
        let w = (a.w / 10.).ceil() as u32;
        let h = (a.h / 10.).ceil() as u32;
        let Some(mut tiles) = Pixmap::new(w, h) else {
            return;
        };
        let width = self.buf.width();
        let height = self.buf.height();
        for (i, pixel) in tiles
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            let mut sum = [0u32; 3];
            for j in 0..16 {
                let u = (i as u32 % w) as f32 + ((j % 4) as f32 + 0.5) / 4.;
                let v = (i as u32 / w) as f32 + ((j / 4) as f32 + 0.5) / 4.;
                let x = (((a.x + a.w * u / w as f32) * self.scale) as u32).min(width - 1);
                let y = (((a.y + a.h * v / h as f32) * self.scale) as u32).min(height - 1);
                for (k, total) in sum.iter_mut().enumerate() {
                    *total += self.buf.data()[((y * width + x) * 4) as usize + k] as u32;
                }
            }
            for k in 0..3 {
                pixel[k] = (sum[k] / 16) as u8;
            }
            pixel[3] = 255;
        }
        self.picture(&tiles, a, a, radius);
        self.alpha(a, radius, color, opacity);
    }
}
