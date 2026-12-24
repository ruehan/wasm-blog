use crate::graphics::mix;

pub const NAMES: [&str; 5] = ["오팔", "등대", "물결", "노을", "솔빛"];

// Column geometry is reused across all scanlines. Each fold has a lit edge,
// a diffuse reflection and a darker underside.
struct Fold {
    edge: f32,
    crest: u32,
    depth: u32,
    width: f32,
}

pub fn paint(surface: &mut tiny_skia::Pixmap, variant: usize) {
    if variant < 2 {
        use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};
        let scene = Pixmap::decode_png(if variant == 0 {
            include_bytes!("../assets/opal.png")
        } else {
            include_bytes!("../assets/coast.png")
        })
        .unwrap();
        let w = surface.width() as f32;
        let h = surface.height() as f32;
        let zoom = (w / scene.width() as f32).max(h / scene.height() as f32);
        let x = if variant == 0 {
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
    let [sky, glow, ice, blue, violet, deep] = match variant - 1 {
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
