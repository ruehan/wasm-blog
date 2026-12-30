use crate::gpu::Material;
use crate::wm::{Rect, r};
use cosmic_text::{
    Attrs, Buffer, Color as TextColor, Family, FontSystem, Metrics, Shaping, SwashCache, Weight,
    fontdb,
};
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

pub struct Canvas {
    pub buf: Pixmap,
    pub gpu: Option<crate::gpu::List>,
    pub size: (u32, u32),
    pub scale: f32,
    wallpaper: Pixmap,
    source: Option<Rect>,
    variant: usize,

    pub day: u8,
    pub tint: i16,
    pub blur: f32,
    layer: Option<Pixmap>,
    backdrop: Option<Pixmap>,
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
impl Canvas {
    pub fn new() -> Self {
        let mut db = fontdb::Database::new();
        db.load_font_data(include_bytes!("../assets/GalpiText.ttf").to_vec());
        db.load_font_data(include_bytes!("../assets/GalpiBold.ttf").to_vec());
        db.set_sans_serif_family("Galpi Sans");
        Self {
            gpu: None,
            size: (1, 1),
            buf: Pixmap::new(1, 1).unwrap(),
            scale: 1.,
            layer: None,
            backdrop: None,

            day: 1,
            tint: 0,
            blur: 10.,
            source: None,
            variant: 0,
            wallpaper: Pixmap::new(1, 1).unwrap(),
            fonts: FontSystem::new_with_locale_and_db("ko-KR".into(), db),
            cache: SwashCache::new(),
        }
    }
    pub fn resize(&mut self, w: f32, h: f32, scale: f32, variant: usize) {
        self.layer = None;
        self.scale = scale;
        let (px, py) = ((w * scale).round() as u32, (h * scale).round() as u32);
        self.size = (px, py);
        if self.gpu.is_some() {
            self.gpu = Some(Default::default());
            self.buf = Pixmap::new(1, 1).unwrap();
        } else {
            self.buf = Pixmap::new(px, py).unwrap();
        }
        self.set_wallpaper(variant);
    }
    pub fn set_wallpaper(&mut self, variant: usize) {
        if let Some(g) = &mut self.gpu {
            g.forget_wallpaper();
            self.variant = variant;
            self.source =
                if let Some((image, zoom, x, y)) = crate::wallpaper::photo(self.size, variant) {
                    self.wallpaper = image;
                    let z = self.scale;
                    Some(r(
                        -x / z,
                        -y / z,
                        self.wallpaper.width() as f32 * zoom / z,
                        self.wallpaper.height() as f32 * zoom / z,
                    ))
                } else {
                    // A small luminance map avoids GPU readback for widget contrast.
                    self.wallpaper = Pixmap::new(96, 64).unwrap();
                    crate::wallpaper::paint(&mut self.wallpaper, variant);
                    None
                };
            return;
        }
        self.source = None;
        if (self.wallpaper.width(), self.wallpaper.height()) != self.size {
            self.wallpaper = Pixmap::new(self.size.0, self.size.1).unwrap();
        }
        crate::wallpaper::paint(&mut self.wallpaper, variant);
    }
    pub(super) fn wallpaper_light(&self, b: Rect, custom: Option<&Pixmap>) -> f32 {
        let screen = r(
            0.,
            0.,
            self.size.0 as f32 / self.scale,
            self.size.1 as f32 / self.scale,
        );
        let (image, area) = if let Some(pic) = custom {
            let w = pic.width() as f32;
            let h = pic.height() as f32;
            let s = (screen.w / w).max(screen.h / h);
            (
                pic,
                r(
                    (screen.w - w * s) / 2.,
                    (screen.h - h * s) / 2.,
                    w * s,
                    h * s,
                ),
            )
        } else {
            (&self.wallpaper, self.source.unwrap_or(screen))
        };
        let mut total = 0.;
        for col in 0..5 {
            for row in 0..4 {
                let u = (b.x + (col as f32 + 0.5) * b.w / 5. - area.x) / area.w;
                let v = (b.y + (row as f32 + 0.5) * b.h / 4. - area.y) / area.h;
                let x = ((u * image.width() as f32) as u32).min(image.width() - 1);
                let y = ((v * image.height() as f32) as u32).min(image.height() - 1);
                let pixel = image.pixel(x, y).unwrap();
                total += 0.213 * pixel.red() as f32
                    + 0.715 * pixel.green() as f32
                    + 0.072 * pixel.blue() as f32;
            }
        }
        total / (255. * 20.)
    }
    pub fn begin_layer(&mut self) {
        let layer = if let Some(mut cached) = self.layer.take() {
            cached.data_mut().fill(0);
            cached
        } else {
            Pixmap::new(self.buf.width(), self.buf.height()).unwrap()
        };
        self.backdrop = Some(std::mem::replace(&mut self.buf, layer));
    }
    pub fn finish_layer(&mut self) {
        let background = self
            .backdrop
            .take()
            .expect("begin_layer before finish_layer");
        self.layer = Some(std::mem::replace(&mut self.buf, background));
    }
    pub fn clear(&mut self) {
        if let Some(g) = &mut self.gpu {
            let area = r(
                0.,
                0.,
                self.size.0 as f32 / self.scale,
                self.size.1 as f32 / self.scale,
            );
            if let Some(source) = self.source {
                g.picture(&self.wallpaper, source, area, 0., 1.);
            } else {
                g.wallpaper(area, self.variant);
            }
            return;
        }
        self.buf.data_mut().copy_from_slice(self.wallpaper.data());
    }
    fn transform(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }
    pub fn fill(&mut self, p: &Path, c: u32, alpha: u8) {
        if let Some(g) = &mut self.gpu {
            g.path(p, c, alpha);
            return;
        }
        let t = self.transform();
        self.buf
            .fill_path(p, &paint(c, alpha), FillRule::Winding, t, None)
    }
    pub fn alpha(&mut self, a: Rect, rad: f32, c: u32, opacity: u8) {
        if let Some(g) = &mut self.gpu {
            if a.w > 0. && a.h > 0. {
                g.quad(a, rad, Material::Solid, c, opacity as f32 / 255., [0.; 4]);
            };
            return;
        }
        if a.w > 0. && a.h > 0. {
            self.fill(&rounded(a, rad), c, opacity);
        }
    }
    pub fn panel(&mut self, a: Rect, rad: f32, c: u32) {
        self.alpha(a, rad, c, 255)
    }
    pub fn circle(&mut self, x: f32, y: f32, rad: f32, c: u32) {
        if let Some(g) = &mut self.gpu {
            g.quad(
                r(x - rad, y - rad, 2. * rad, 2. * rad),
                rad,
                Material::Solid,
                c,
                1.,
                [0.; 4],
            );
            return;
        }
        self.fill(&PathBuilder::from_circle(x, y, rad).unwrap(), c, 255)
    }
    pub fn shadow(&mut self, a: Rect, rad: f32) {
        if let Some(g) = &mut self.gpu {
            g.quad(
                a,
                rad,
                Material::Shadow,
                0x13264d,
                1.,
                [self.scale, 0., 0., 0.],
            );
            return;
        }
        for k in (1..=10).rev() {
            let d = k as f32 * 2.;
            let mut b = a.inset(-d);
            b.y += d * 0.35;
            // Keep the underlying image intact inside translucent windows.
            let mut ring = PathBuilder::new();
            ring.push_path(&rounded(b, rad + d));
            ring.push_path(&rounded(a, rad));
            self.buf.fill_path(
                &ring.finish().unwrap(),
                &paint(0x13264d, if k < 4 { 9 } else { 3 }),
                FillRule::EvenOdd,
                self.transform(),
                None,
            );
        }
    }
    pub fn line(&mut self, pts: &[(f32, f32)], width: f32, c: u32) {
        if let Some(g) = &mut self.gpu {
            g.line(pts, width, c);
            return;
        }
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
    pub(super) fn typeset(
        &mut self,
        a: Rect,
        s: &str,
        size: f32,
        c: u32,
        bold: bool,
        center: bool,
        wrap: bool,
        offset: f32,
        spacing: f32,
        code: Option<bool>,
    ) -> f32 {
        if a.w <= 0. || a.h <= 0. {
            return 0.;
        }
        let z = self.scale;
        let line = size * if wrap { spacing } else { 1.26 };
        let mut b = Buffer::new(&mut self.fonts, Metrics::new(size * z, line * z));
        if wrap {
            b.set_size(&mut self.fonts, Some(a.w * z), None);
        }
        let attrs = Attrs::new().family(Family::SansSerif).weight(if bold {
            Weight::BOLD
        } else {
            Weight::NORMAL
        });
        if let Some(dark) = code {
            let spans = crate::reading::highlight(s, dark)
                .into_iter()
                .map(|(s, col)| (s, attrs.clone().color(TextColor(0xff000000 | col))));
            b.set_rich_text(&mut self.fonts, spans, &attrs, Shaping::Advanced, None);
        } else {
            b.set_text(&mut self.fonts, s, &attrs, Shaping::Advanced);
        }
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
        let w = self.size.0 as i32;
        let h = self.size.1 as i32;
        let right = ((a.right() * z) as i32).min(w);
        let bottom = ((a.bottom() * z) as i32).min(h);
        if wrap && (offset >= height || offset <= -a.h) {
            return height;
        }
        if let Some(g) = &mut self.gpu {
            for run in b.layout_runs() {
                let baseline = sy + run.line_y as i32;
                for glyph in run.glyphs {
                    let p = glyph.physical((0., 0.), 1.);
                    if let Some(img) = self.cache.get_image(&mut self.fonts, p.cache_key) {
                        g.glyph(
                            p.cache_key,
                            img,
                            (sx + p.x, baseline + p.y),
                            [x0, y0, right, bottom],
                            glyph.color_opt.map_or(c, |color| color.0 & 0xffffff),
                        );
                    }
                }
            }
            return height;
        }
        let dest = self.buf.data_mut();
        b.draw(
            &mut self.fonts,
            &mut self.cache,
            TextColor(0xff000000 | c),
            |x, y, _, _, color| {
                let col = rgb(color.0);
                let x = x + sx;
                let y = y + sy;
                if x < x0.max(0) || x >= right || y < y0.max(0) || y >= bottom {
                    return;
                }
                let off = ((y * w + x) * 4) as usize;
                let alpha = color.a() as u32;
                dest[off + 3] = (alpha + dest[off + 3] as u32 * (255 - alpha) / 255) as u8;
                for k in 0..3 {
                    let bg = dest[off + k] as u32;
                    dest[off + k] = ((col[k] as u32 * alpha + bg * (255 - alpha)) / 255) as u8;
                }
            },
        );
        height
    }
    // Use shaped cluster boundaries so a narrow title never ends mid-glyph.
    pub fn title_line(&mut self, a: Rect, s: &str, size: f32, c: u32, bold: bool) {
        self.ellipsize(a, s, size, c, bold, Self::text);
    }
    pub fn centered_title(&mut self, a: Rect, s: &str, size: f32, c: u32, bold: bool) {
        self.ellipsize(a, s, size, c, bold, Self::center);
    }
    fn ellipsize(
        &mut self,
        a: Rect,
        s: &str,
        size: f32,
        c: u32,
        bold: bool,
        draw: fn(&mut Self, Rect, &str, f32, u32, bool),
    ) {
        let z = self.scale;
        let attrs = Attrs::new().family(Family::SansSerif).weight(if bold {
            Weight::BOLD
        } else {
            Weight::NORMAL
        });
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size * z, size * 1.26 * z));
        buffer.set_text(&mut self.fonts, s, &attrs, Shaping::Advanced);
        if let Some(line) = buffer.layout_runs().next()
            && line.line_w > a.w * z
        {
            let limit = (a.w - size) * z;
            let end = line
                .glyphs
                .iter()
                .take_while(|g| g.x + g.w <= limit)
                .map(|g| g.end)
                .max()
                .unwrap_or(0);
            draw(self, a, &format!("{}…", s[..end].trim_end()), size, c, bold);
        } else {
            draw(self, a, s, size, c, bold);
        }
    }
    pub fn text(&mut self, a: Rect, s: &str, size: f32, c: u32, bold: bool) {
        self.typeset(a, s, size, c, bold, false, false, 0., 1.7, None);
    }
    pub fn center(&mut self, a: Rect, s: &str, size: f32, c: u32, bold: bool) {
        self.typeset(a, s, size, c, bold, true, false, 0., 1.7, None);
    }
    pub fn body_hit(&mut self, area: Rect, text: &str, size: f32, x: f32, y: f32) -> usize {
        let z = self.scale;
        let mut b = Buffer::new(&mut self.fonts, Metrics::new(size * z, size * 1.7 * z));
        b.set_size(&mut self.fonts, Some(area.w * z), None);
        b.set_text(
            &mut self.fonts,
            text,
            &Attrs::new().family(Family::SansSerif),
            Shaping::Advanced,
        );
        let Some(cursor) = b.hit((x - area.x).max(0.) * z, (y - area.y).max(0.) * z) else {
            return text.len();
        };
        let prefix: usize = text
            .split_inclusive('\n')
            .take(cursor.line)
            .map(str::len)
            .sum();
        (prefix + cursor.index).min(text.len())
    }
    pub fn body(&mut self, a: Rect, s: &str, size: f32, c: u32, bold: bool, offset: f32) -> f32 {
        self.typeset(a, s, size, c, bold, false, true, offset, 1.7, None)
    }
    pub fn enamel(&mut self, a: Rect, radius: f32, top: u32, bottom: u32) {
        if let Some(g) = &mut self.gpu {
            g.quad(
                a,
                radius,
                Material::Gradient,
                top,
                1.,
                [bottom as f32, 0., 0., 0.],
            );
            return;
        }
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
    pub fn toggle(&mut self, x: f32, y: f32, on: bool, t: crate::design::Theme) {
        self.panel(
            r(x - 17., y - 10., 34., 20.),
            10.,
            if on { t.accent } else { t.muted },
        );
        self.circle(x + if on { 7. } else { -7. }, y, 7., t.on_accent());
    }
    pub fn picture(&mut self, source: &Pixmap, area: Rect, clip: Rect, radius: f32) {
        self.blend_picture(source, area, clip, radius, 1.);
    }
    pub fn blend_picture(
        &mut self,
        source: &Pixmap,
        area: Rect,
        clip: Rect,
        radius: f32,
        opacity: f32,
    ) {
        if let Some(g) = &mut self.gpu {
            g.picture(source, area, clip, radius, opacity);
            return;
        }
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
                opacity,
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
    /// Directional reflection and a separate rim keep nested panes translucent.
    pub fn reflection(&mut self, a: Rect, radius: f32, dark: bool) {
        if let Some(g) = &mut self.gpu {
            g.quad(
                a,
                radius,
                Material::Reflection,
                0xffffff,
                1.,
                [self.scale, u8::from(dark) as f32, 0., 0.],
            );
            return;
        }
        use tiny_skia::{Color, GradientStop, LinearGradient, Point, SpreadMode};
        if a.w <= 2. || a.h <= 2. {
            return;
        }
        let path = rounded(a, radius);
        for rim in [false, true] {
            let strength = match (rim, dark) {
                (true, false) => 205,
                (true, true) => 96,
                (false, false) => 62,
                (false, true) => 21,
            };
            let stop = |pos, amount: f32| {
                GradientStop::new(
                    pos,
                    Color::from_rgba8(255, 255, 255, (strength as f32 * amount) as u8),
                )
            };
            let shader = LinearGradient::new(
                Point::from_xy(a.x, a.y),
                Point::from_xy(a.x + a.w * 0.35, a.bottom()),
                vec![
                    stop(0., 1.),
                    stop(0.36, 0.37),
                    stop(0.71, 0.05),
                    stop(1., 0.39),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            )
            .unwrap();
            let paint = Paint {
                shader,
                ..Default::default()
            };
            let tr = self.transform();
            if rim {
                self.buf.stroke_path(
                    &path,
                    &paint,
                    &Stroke {
                        width: 1.1,
                        ..Default::default()
                    },
                    tr,
                    None,
                );
            } else {
                self.buf
                    .fill_path(&path, &paint, FillRule::Winding, tr, None);
            }
        }
    }
    // Average small tiles of the backing surface and interpolate under the tint.
    pub fn glass(&mut self, a: Rect, radius: f32, color: u32, opacity: u8) {
        let opacity = (opacity as i16 + self.tint).clamp(42, 255) as u8;
        if let Some(g) = &mut self.gpu {
            g.quad(
                a,
                radius,
                Material::Glass,
                color,
                opacity as f32 / 255.,
                [0.; 4],
            );
            self.reflection(a, radius, color < 0x808080);
            return;
        }
        let w = (a.w / self.blur).ceil() as u32;
        let h = (a.h / self.blur).ceil() as u32;
        let Some(mut tiles) = Pixmap::new(w, h) else {
            return;
        };
        // During a window transition the drawing target is transparent.
        let source = self.backdrop.as_ref().unwrap_or(&self.buf);
        let width = source.width();
        let height = source.height();
        let tint = rgb(color);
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
                // A live wallpaper is composited under this surface by the browser.
                let off = ((y * width + x) * 4) as usize;
                let missing = 255 - source.data()[off + 3] as u32;
                for (k, total) in sum.iter_mut().enumerate() {
                    *total += source.data()[off + k] as u32 + missing * tint[k] as u32 / 255;
                }
            }
            for k in 0..3 {
                pixel[k] = (sum[k] / 16) as u8;
            }
            pixel[3] = 255;
        }
        // Separable Gaussian approximation on the low-resolution backdrop.
        let mut scratch = vec![0; tiles.data().len()];
        let stride = w as usize;
        for (step, len) in [(1, stride), (stride, h as usize)]
            .into_iter()
            .cycle()
            .take(4)
        {
            let src = tiles.data();
            for index in 0..src.len() / 4 {
                let pos = (index / step) % len;
                let start = index - pos * step;
                for channel in 0..4 {
                    let mut sum = 0;
                    for (k, weight) in [1, 4, 6, 4, 1].into_iter().enumerate() {
                        let at = (pos + k).saturating_sub(2).min(len - 1);
                        sum += src[4 * (start + at * step) + channel] as usize * weight;
                    }
                    scratch[4 * index + channel] = (sum / 16) as u8;
                }
            }
            tiles.data_mut().copy_from_slice(&scratch);
        }
        self.picture(&tiles, a, a, radius);
        self.alpha(a, radius, color, opacity);
        self.reflection(a, radius, color < 0x808080);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_glass_samples_the_same_backdrop_while_animating() {
        let mut c = Canvas::new();
        c.buf = Pixmap::new(96, 64).unwrap();
        let a = r(8., 8., 80., 48.);
        c.panel(r(0., 0., 96., 64.), 0., 0x2584ce);
        c.begin_layer();
        c.glass(a, 12., 0xffffff, 110);
        let during = c.buf.pixel(48, 32).unwrap();
        c.finish_layer();
        c.glass(a, 12., 0xffffff, 110);
        assert_eq!(Some(during), c.buf.pixel(48, 32));
    }
}
