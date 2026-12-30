use crate::graphics::mix;

pub fn names() -> [&'static str; 8] {
    [
        tr!("갈피 서킷", "Galpi Circuit"),
        tr!("알프스", "Alps"),
        tr!("오팔", "Opal"),
        tr!("등대", "Lighthouse"),
        tr!("물결", "Waves"),
        tr!("노을", "Sunset"),
        tr!("솔빛", "Pine"),
        tr!("여울", "Ripple"),
    ]
}

// Column geometry is reused across all scanlines. Each fold has a lit edge,
// a diffuse reflection and a darker underside.
struct Fold {
    edge: f32,
    crest: u32,
    depth: u32,
    width: f32,
}

// One shared copy for both gallery aliases and desktop wallpapers.
#[cfg(target_arch = "wasm32")]
pub static PHOTOS: [&[u8]; 3] = [
    include_bytes!("../dist/wallpapers/alpine.jpg"),
    include_bytes!("../dist/wallpapers/opal.jpg"),
    include_bytes!("../dist/wallpapers/coast.jpg"),
];
#[cfg(not(target_arch = "wasm32"))]
pub static PHOTOS: [&[u8]; 3] = [
    include_bytes!("../assets/alpine.png"),
    include_bytes!("../assets/opal.png"),
    include_bytes!("../assets/coast.png"),
];

pub fn photo(size: (u32, u32), variant: usize) -> Option<(tiny_skia::Pixmap, f32, f32, f32)> {
    use tiny_skia::Pixmap;
    if variant == 0 {
        let image = Pixmap::decode_png(include_bytes!("../assets/circuit.png")).unwrap();
        let zoom =
            (size.0 as f32 / image.width() as f32).min(size.1 as f32 / image.height() as f32);
        let x = (image.width() as f32 * zoom - size.0 as f32) / 2.;
        let y = (image.height() as f32 * zoom - size.1 as f32) / 2.;
        return Some((image, zoom, x, y));
    }
    if !(1..=3).contains(&variant) {
        return None;
    }
    let variant = variant - 1;
    let bytes = PHOTOS[variant];
    #[cfg(target_arch = "wasm32")]
    let bytes = if size.0 <= 400 && size.1 <= 225 {
        let previews: [&[u8]; 3] = [
            include_bytes!("../dist/wallpapers/alpine-preview.jpg"),
            include_bytes!("../dist/wallpapers/opal-preview.jpg"),
            include_bytes!("../dist/wallpapers/coast-preview.jpg"),
        ];
        previews[variant]
    } else {
        bytes
    };
    #[cfg(target_arch = "wasm32")]
    let scene = crate::gallery::article_photo(bytes)?;
    #[cfg(not(target_arch = "wasm32"))]
    let scene = Pixmap::decode_png(bytes).ok()?;
    let w = size.0 as f32;
    let h = size.1 as f32;
    let zoom = (w / scene.width() as f32).max(h / scene.height() as f32);
    let x = if variant < 2 {
        (zoom * scene.width() as f32 - w) * 0.58
    } else {
        (0.82 * scene.width() as f32 * zoom - 0.79 * w)
            .clamp(0., (zoom * scene.width() as f32 - w).max(0.))
    };
    let y = (zoom * scene.height() as f32 - h) * 0.5;
    Some((scene, zoom, x, y))
}
pub fn palette(variant: usize) -> [u32; 6] {
    match variant {
        0 | 7 => [0x276bad, 0x86def4, 0xe3ffff, 0x46bde4, 0x838dda, 0x173c7f],
        5 => [0x813b86, 0xffb49a, 0xffedb4, 0xfb897f, 0xb44079, 0x351e59],
        6 => [0x10505d, 0x4ac8b3, 0xe2ffb1, 0x42c8a1, 0x0b777a, 0x082c46],
        _ => [0x292285, 0x55b8ff, 0xbafcff, 0x448aff, 0x6846e0, 0x121447],
    }
}
pub fn paint(surface: &mut tiny_skia::Pixmap, variant: usize) {
    if let Some((scene, zoom, x, y)) = photo((surface.width(), surface.height()), variant) {
        if variant == 0 {
            surface.fill(tiny_skia::Color::from_rgba8(248, 249, 245, 255));
        }
        use tiny_skia::{FilterQuality, PixmapPaint, Transform};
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
    let [sky, glow, ice, blue, violet, deep] = palette(variant);
    let w = surface.width() as usize;
    let h = surface.height() as f32;
    let columns: Vec<_> = (0..w)
        .map(|col| {
            let x = col as f32 / w as f32;
            if variant == 7 {
                let bend = (x * 4.2 - 0.35).sin();
                let base = mix(sky, glow, x);
                let folds = [
                    Fold {
                        edge: 0.10 + 0.24 * bend,
                        crest: mix(blue, ice, x),
                        depth: mix(deep, sky, x),
                        width: 0.62,
                    },
                    Fold {
                        edge: 0.32 + 0.29 * (x * 4.4 - 0.9).sin(),
                        crest: mix(ice, blue, x),
                        depth: mix(sky, deep, x),
                        width: 0.43,
                    },
                    Fold {
                        edge: 0.51 + 0.24 * (x * 4.7 - 1.35).sin(),
                        crest: mix(blue, 0x96f5ee, x),
                        depth: mix(deep, 0x178fc2, x),
                        width: 0.53,
                    },
                    Fold {
                        edge: 0.79 - 0.22 * (x * 5.2 + 0.35).cos(),
                        crest: mix(violet, ice, x),
                        depth: mix(0x344491, blue, x),
                        width: 0.42,
                    },
                ];
                return (base, folds);
            }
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
