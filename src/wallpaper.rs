use crate::graphics::mix;

pub const NAMES: [&str; 7] = ["오로라", "알프스", "오팔", "등대", "물결", "노을", "솔빛"];

// Column geometry is reused across all scanlines. Each fold has a lit edge,
// a diffuse reflection and a darker underside.
struct Fold {
    edge: f32,
    crest: u32,
    depth: u32,
    width: f32,
}

pub fn paint(surface: &mut tiny_skia::Pixmap, variant: usize) {
    if variant == NAMES.len() {
        let w = surface.width() as usize;
        let h = surface.height() as f32;
        for col in 0..w {
            let x = col as f32 / w as f32;
            let sky = mix(0xebe6f6, 0x5d76c2, x);
            let crest = 0.55 + 0.124 * (1. - (x * 8.35).cos());
            let edge = 0.55 + 0.175 * (x * 4.6).sin();
            let ridge = 0.54 + 4.9 * (x - 0.718).powi(2);
            for (row, scan) in surface.data_mut().chunks_exact_mut(w * 4).enumerate() {
                let y = row as f32 / h;
                let mut v = sky;
                if y > crest {
                    v = mix(0x545799, 0xc3d1fc, x * 1.55);
                }
                if y > edge.max(0.54) && x < 0.718 || y > ridge {
                    v = mix(0x292258, 0x6973b1, x * 1.25);
                }
                // The front ribbon curls left as it approaches the bottom.
                let bend = (y - 0.54).max(0.);
                let left = 0.718 - 0.19 * bend - 0.8 * bend * bend;
                let right = 0.718 + 0.48 * bend.sqrt();
                if y >= 0.54 && (left..right).contains(&x) {
                    v = mix(0xf2dff4, 0x91b5fa, (x - left) / (right - left).max(0.001));
                } else if x >= right && y > 0.54 + 3.2 * (x - 0.718).powi(2) {
                    v = mix(0x787fc2, 0xc2d9fc, (x - 0.718) * 3.5);
                }
                let i = col * 4;
                scan[i..i + 4].copy_from_slice(&[(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]);
            }
        }
        return;
    }
    if variant == 0 {
        let w = surface.width() as usize;
        let h = surface.height() as f32;
        for (i, pixel) in surface
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            let x = (i % w) as f32 / w as f32;
            let y = (i / w) as f32 / h;
            let mut color = mix(0x18192d, 0x272463, x);
            for (cx, cy, rx, ry, tint, strength) in [
                (0.27, 0.32, 0.25, 0.27, 0x090a16, 0.96),
                (0.45, -0.10, 0.15, 0.38, 0x4645df, 0.93),
                (0.53, 0.41, 0.116, 0.38, 0x3543ce, 0.85),
                (0.64, 0.79, 0.245, 0.32, 0x120a16, 1.),
                (0.86, 0.87, 0.14, 0.25, 0x503ca8, 0.42),
                (0.51, 1.02, 0.088, 0.19, 0xa73da6, 0.85),
                (0.67, 1.04, 0.145, 0.16, 0xcd374e, 0.51),
            ] {
                let d = ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2);
                if d < 5. {
                    color = mix(color, tint, strength * (1. - d * 0.2).powi(6));
                }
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
