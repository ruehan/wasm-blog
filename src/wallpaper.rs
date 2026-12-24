use crate::graphics::mix;

pub const NAMES: [&str; 7] = ["버블", "알프스", "오팔", "등대", "물결", "노을", "솔빛"];

// Column geometry is reused across all scanlines. Each fold has a lit edge,
// a diffuse reflection and a darker underside.
struct Fold {
    edge: f32,
    crest: u32,
    depth: u32,
    width: f32,
}

pub fn paint(surface: &mut tiny_skia::Pixmap, variant: usize) {
    if variant == 0 {
        let w = surface.width() as usize;
        let h = surface.height() as f32;
        let width = w as f32;
        let scale = width.min(1.85 * h);
        let soft = |v: f32| (1. - v.clamp(0., 1.)).powi(3);
        for (i, pixel) in surface
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            let x = (i % w) as f32;
            let y = (i / w) as f32;
            let mut color = 0x408fba;
            for (cx, cy, radius) in [
                (0.14, 0.38, 0.109),
                (0.26, -0.03, 0.058),
                (-0.01, 1.05, 0.14),
            ] {
                let u = (x - width * cx) / (radius * scale);
                let v = (y - h * cy) / (radius * scale);
                let d = u * u + v * v;
                if d < 4.0 {
                    color = mix(
                        color,
                        0x84cfff,
                        0.9 * soft(((u + 0.36).powi(2) + (v + 0.42).powi(2)) / 1.95),
                    );
                    color = mix(color, 0x07559c, 0.89 * soft((d - 0.145) / 1.22));
                }
            }
            for (cx, cy, radius) in [(0.88, 0.125, 0.24), (0.385, 0.87, 0.323)] {
                let u = (x - width * cx) / (radius * scale);
                let v = (y - h * cy) / (radius * scale);
                let d2 = u * u + v * v;
                if d2 > 1.6 {
                    continue;
                }
                let dist = d2.sqrt();
                let light =
                    (0.56 - 0.48 * u + if cy > 0.5 { -0.31 * v } else { 0.41 * v }).clamp(0., 1.);
                color = mix(color, 0xc1ddff, 0.22 * light * soft((dist - 1.) * 3.7));
                if dist > 1.015 {
                    continue;
                }
                let mut body = if cy < 0.5 { 0x156493 } else { 0x287eae };
                body = mix(
                    body,
                    0x628cf5,
                    0.73 * soft(((u + 0.49).powi(2) + (v - 0.35).powi(2)) * 0.65),
                );
                body = mix(
                    body,
                    0x50e2e0,
                    0.87 * soft(((u - 0.45).powi(2) + (v - 0.37).powi(2)) * 0.72),
                );
                body = mix(
                    body,
                    0x629cff,
                    0.52 * soft(((u + 0.47).powi(2) + (v + 0.51).powi(2)) * 0.84),
                );
                body = mix(body, 0x69d2fa, light * soft((1. - dist) * 1.6));
                body = mix(body, 0xe1f5ff, light * soft((1. - dist) * 3.45));
                body = mix(body, 0xf3fbff, light * 0.47 * soft((1. - dist) * 35.));
                color = mix(color, body, ((1.008 - dist) * 68.).clamp(0., 1.));
            }
            pixel.copy_from_slice(&[(color >> 16) as u8, (color >> 8) as u8, color as u8, 255]);
        }
        return;
    }
    let variant = variant - 1;
    if variant < 3 {
        use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};
        let scene = Pixmap::decode_png(if variant == 0 {
            include_bytes!("../assets/alpine.png")
        } else if variant == 1 {
            include_bytes!("../assets/opal.png")
        } else {
            include_bytes!("../assets/coast.png")
        })
        .unwrap();
        let w = surface.width() as f32;
        let h = surface.height() as f32;
        let zoom = (w / scene.width() as f32).max(h / scene.height() as f32);
        let x = if variant < 2 {
            (zoom * scene.width() as f32 - w) * 0.58
        } else {
            (0.82 * scene.width() as f32 * zoom - 0.79 * w)
                .clamp(0., (zoom * scene.width() as f32 - w).max(0.))
        };
        let y = (zoom * scene.height() as f32 - h) * 0.5;
        let paint = PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..Default::default()
        };
        surface.draw_pixmap(
            0,
            0,
            scene.as_ref(),
            &paint,
            Transform::from_row(zoom, 0., 0., zoom, -x, -y),
            None,
        );
        return;
    }
    let [sky, glow, ice, blue, violet, deep] = match variant - 2 {
        2 => [0x813b86, 0xffb49a, 0xffedb4, 0xfb897f, 0xb44079, 0x351e59],
        3 => [0x10505d, 0x4ac8b3, 0xe2ffb1, 0x42c8a1, 0x0b777a, 0x082c46],
        _ => [0x292285, 0x55b8ff, 0xbafcff, 0x448aff, 0x6846e0, 0x121447],
    };
    let w = surface.width() as usize;
    let h = surface.height() as f32;
    let columns: Vec<_> = (0..w)
        .map(|col| {
            let x = col as f32 / w as f32;
            let wave = (x * 4.6 + 0.25).cos();
            let base = mix(sky, glow, x);
            let folds = [
                Fold {
                    edge: 0.22 + 0.32 * wave,
                    crest: mix(violet, ice, x),
                    depth: mix(deep, blue, x),
                    width: 0.52,
                },
                Fold {
                    edge: 0.48 + 0.30 * (x * 4.8 - 0.4).cos() - 0.16 * x,
                    crest: mix(blue, ice, x * 1.5),
                    depth: mix(sky, violet, x),
                    width: 0.37,
                },
                Fold {
                    edge: 0.61 + 0.21 * (x * 5.6 - 1.6).cos(),
                    crest: mix(ice, violet, x),
                    depth: mix(blue, deep, x * 1.4),
                    width: 0.43,
                },
                Fold {
                    edge: 0.85 - 0.27 * (x * 4.7 + 0.5).cos(),
                    crest: mix(violet, blue, x),
                    depth: deep,
                    width: 0.36,
                },
            ];
            (base, folds)
        })
        .collect();
    let mut seed = 37u32;
    for (row, line) in surface.data_mut().chunks_exact_mut(w * 4).enumerate() {
        let y = row as f32 / h;
        for (pixel, (base, folds)) in line.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
            let mut color = mix(*base, deep, y * 0.7);
            for f in folds {
                let v = (y - f.edge) / f.width;
                if v < -0.5 {
                    continue;
                }
                let light = 1. / (1. + v * v * 55.);
                if v >= 0. {
                    color = mix(
                        f.crest,
                        f.depth,
                        (v * 1.65).min(1.) * 0.52 + 0.48 * (1. - light),
                    );
                    color = mix(color, ice, 0.34 / (1. + v * 145.));
                } else {
                    color = mix(color, f.crest, light * 0.38 * (1. + 2. * v));
                }
            }
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let grain = (seed >> 29) as i32 - 3;
            for (k, channel) in pixel[..3].iter_mut().enumerate() {
                *channel = (((color >> (16 - 8 * k)) & 255) as i32 + grain).clamp(0, 255) as u8;
            }
            pixel[3] = 255;
        }
    }
}
