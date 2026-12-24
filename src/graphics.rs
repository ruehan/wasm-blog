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
impl Canvas {
    pub fn new() -> Self {
        let mut db = fontdb::Database::new();
        db.load_font_data(include_bytes!("../assets/GalpiText.ttf").to_vec());
        db.load_font_data(include_bytes!("../assets/GalpiBold.ttf").to_vec());
        db.set_sans_serif_family("Galpi Sans");
        Self {
            buf: Pixmap::new(1, 1).unwrap(),
            scale: 1.,
            wallpaper: Pixmap::new(1, 1).unwrap(),
            fonts: FontSystem::new_with_locale_and_db("ko-KR".into(), db),
            cache: SwashCache::new(),
        }
    }
    pub fn resize(&mut self, w: f32, h: f32, scale: f32) {
        self.scale = scale;
        let (px, py) = ((w * scale).round() as u32, (h * scale).round() as u32);
        self.buf = Pixmap::new(px, py).unwrap();
        // Cache the full-bleed wallpaper. Only the window layers change while dragging.
        for (i, p) in self
            .buf
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            let x = (i as u32 % px) as f32 / px as f32;
            let y = (i as u32 / px) as f32 / py as f32;
            let a = y - 0.06 - 0.82 * (1. - x).powi(2);
            let b = y - 0.88 + 0.61 * x;
            let mut c = mix(0x3945a6, 0x93d6f2, x + 0.22 - y * 0.63);
            c = mix(c, 0x93eee0, 0.7 - 2. * a.abs());
            if a > 0. {
                c = mix(0x4858c7, 0x47bfdb, x * 0.7 + a * 0.95);
            }
            if b > 0. {
                c = mix(0x272c76, 0x7989fc, x * 0.64 + b * 1.2);
            }
            let d = y - 0.59 - 0.4 * x + 0.2 * x * x;
            if d > 0. {
                c = mix(0x8771e6, 0x202963, d * 2.4 + x * 0.25);
            }
            let e = y - 0.75 - 0.42 * (1. - x).powi(2);
            if e > 0. {
                c = mix(0x273378, 0x3e75d9, e * 3.6);
            }
            p[..3].copy_from_slice(&rgb(c));
            p[3] = 255;
        }
        self.wallpaper = self.buf.clone();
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
            self.alpha(b, rad + d, 0x0a1337, if k < 4 { 12 } else { 5 });
        }
        self.alpha(a.inset(-1.), rad + 1., 0x0b1233, 58);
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
                -(offset.min((height - a.h).max(0.)) * z).round() as i32
            } else {
                ((a.h - line) * z * 0.5).round() as i32
            };
        let w = self.buf.width() as i32;
        let h = self.buf.height() as i32;
        let right = ((a.right() * z) as i32).min(w);
        let bottom = ((a.bottom() * z) as i32).min(h);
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
    pub fn body(&mut self, a: Rect, s: &str, size: f32, c: u32, offset: f32) -> f32 {
        self.typeset(a, s, size, c, false, false, true, offset)
    }
    pub fn icon(&mut self, kind: usize, x: f32, y: f32, d: f32) {
        let a = r(x - d / 2., y - d / 2., d, d);
        match kind {
            0 => {
                self.panel(
                    r(a.x, a.y + d * 0.09, d * 0.49, d * 0.5),
                    d * 0.11,
                    0xe4862a,
                );
                self.panel(r(a.x, a.y + d * 0.2, d, d * 0.68), d * 0.11, 0xf19935);
                self.panel(
                    r(a.x + d * 0.08, a.y + d * 0.29, d * 0.84, d * 0.48),
                    2.,
                    0xfff6de,
                );
                self.panel(r(a.x, a.y + d * 0.37, d, d * 0.55), d * 0.1, 0xffc457);
                self.panel(
                    r(x - d * 0.14, y + d * 0.04, d * 0.28, d * 0.06),
                    2.,
                    0xfff0c5,
                );
            }
            1 => {
                self.panel(a, d * 0.24, 0x3176e2);
                for j in [-1., 1.] {
                    self.panel(
                        r(
                            x + j * d * 0.163 - d * 0.14,
                            y - d * 0.23,
                            d * 0.28,
                            d * 0.48,
                        ),
                        d * 0.045,
                        0xfbfaff,
                    );
                }
                self.panel(
                    r(x + d * 0.14, y - d * 0.24, d * 0.075, d * 0.2),
                    0.6,
                    0xf38865,
                );
            }
            2 => {
                self.panel(a, d * 0.25, 0x6d58cf);
                self.panel(
                    r(a.x + d * 0.17, a.y + d * 0.2, d * 0.245, d * 0.6),
                    d * 0.04,
                    0xf1ecff,
                );
                self.panel(
                    r(a.x + d * 0.49, a.y + d * 0.2, d * 0.34, d * 0.6),
                    d * 0.04,
                    0xf1ecff,
                );
            }
            _ => {
                self.panel(a, d * 0.25, 0x63758b);
                for k in 0..8 {
                    let t = k as f32 * std::f32::consts::FRAC_PI_4;
                    self.circle(
                        x + d * 0.26 * t.cos(),
                        y + d * 0.26 * t.sin(),
                        d * 0.075,
                        0xf0f5ff,
                    );
                }
                self.circle(x, y, d * 0.25, 0xf0f5ff);
                self.circle(x, y, d * 0.115, 0x63758b);
            }
        }
    }
}

impl Canvas {
    /// A small landscape painted from curves and layered ridgelines in the guest.
    pub fn scenery(&mut self, a: Rect, variant: usize) {
        let (sky, light, far, near) = match variant {
            0 => (0x977cbe, 0xffbe89, 0xce7193, 0x222856),
            1 => (0x529ecd, 0xfcd3a0, 0x6aabb4, 0x153e53),
            _ => (0x393784, 0xff998b, 0x956dc3, 0x1b2046),
        };
        let steps = (a.h * self.scale).ceil() as usize;
        for j in 0..steps {
            let f = j as f32 / steps as f32;
            let color = if f < 0.69 {
                mix(sky, light, f * 1.62)
            } else {
                mix(light, far, (f - 0.69) * 2.8)
            };
            self.panel(r(a.x, a.y + f * a.h, a.w, 1.1 / self.scale), 0., color);
        }
        let sun = a.x + a.w * (0.67 - variant as f32 * 0.16);
        self.circle(sun, a.y + 0.385 * a.h, a.h * 0.16, 0xffedc0);
        for k in 0..6 {
            let mut p = PathBuilder::new();
            let kk = k as f32;
            let base = if k < 4 { 0.68 } else { 1. };
            p.move_to(a.x, a.y + a.h * base);
            for j in 0..=220 {
                let u = j as f32 / 220.;
                let f = 0.38
                    + kk * 0.087
                    + 0.085 * (u * 10. + kk * 2.3).sin()
                    + 0.045 * (u * 17. - kk).cos()
                    + 0.012 * (u * 90. + kk * 3.).sin()
                    + 0.007 * (u * 352.).cos();
                let v = if k < 4 {
                    f.min(base)
                } else {
                    (f + 0.23 - 0.54 * (u - 0.6).abs()).min(1.)
                };
                p.line_to(a.x + a.w * u, a.y + a.h * v);
            }
            p.line_to(a.right(), a.y + a.h * base);
            p.close();
            self.fill(&p.finish().unwrap(), mix(far, near, kk / 5.), 255);
            if k == 3 {
                for j in 0..22 {
                    let n = j as f32;
                    let y = a.y + a.h * (0.69 + n * 0.009);
                    let dx = a.w * (0.009 + 0.023 * (n * 3.6).sin().abs());
                    let x = sun + (n * 2.1).cos() * dx;
                    self.alpha(r(x - dx, y, dx * 2., 1.), 0., 0xffefa9, 182);
                }
            }
        }
        for i in 0..3 {
            let x = a.x + a.w * (0.22 + i as f32 * 0.046);
            let y = a.y + a.h * (if i == 1 { 0.17 } else { 0.225 });
            self.line(&[(x - 4., y - 2.), (x, y), (x + 4., y - 3.)], 1.15, near);
        }
    }
}
