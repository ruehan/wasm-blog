//! App artwork uses a 40-unit grid at every display density.
use super::*;
use design::{GLYPH_STROKE, WHITE};
use std::f32::consts::TAU;

pub(super) fn ribbon(c: &mut Canvas, x: f32, y: f32, size: f32, color: u32) {
    let mut path = tiny_skia::PathBuilder::new();
    let w = size * 0.36;
    let h = size * 0.5;
    path.move_to(x - w, y - h);
    path.line_to(x + w, y - h);
    path.line_to(x + w, y + h);
    path.line_to(x, y + h * 0.48);
    path.line_to(x - w, y + h);
    path.close();
    c.fill(&path.finish().unwrap(), color, 255);
}

impl Canvas {
    pub fn icon(&mut self, kind: usize, x: f32, y: f32, d: f32) {
        let u = d / 40.;
        let pt = |a: f32, b: f32| (x + u * a, y + u * b);
        let rect = |a: f32, b: f32, w: f32, h: f32| r(x + u * a, y + u * b, w * u, h * u);
        let (top, base) = match kind {
            0 => (0xffca58, 0xee8427),
            1 => (0x61c6ff, 0x3059ce),
            GARAGE => (0x75a5bf, 0x152940),
            STUDIO => (0x40c7bc, 0x126694),
            2 => (0x384b68, 0x0e192f),
            3 => (0x3ddbbb, 0x007b88),
            4 => (0x91abc5, 0x455979),
            5 => (0xffab72, 0xd33969),
            6 => (0xb37bff, 0x5526a9),
            7 => (0x5ac6ee, 0x3847c8),
            16 => (0x90a4ff, 0x5145ba),
            15 => (0xffc868, 0xea5739),
            13 => (0x46d8f7, 0x006ac6),
            8 => (0xffaa5b, 0xb84523),
            14 => (0x39c6bd, 0x2159ae),
            9 => (0xfa8999, 0xc43a68),
            17 => (0xaf91ff, 0x5944cd),
            18 => (0xff927b, 0xd93461),
            _ => (0xffffff, 0xe4effa),
        };
        let a = rect(-20., -20., 40., 40.);
        let radius = d * design::ICON_CURVE;
        self.alpha(rect(-20., -18.5, 40., 40.), radius, 0x132347, 45);
        self.enamel(a, radius, top, base);
        match kind {
            0 => {
                self.panel(rect(-13., -10., 11., 7.), 2.7 * u, 0xfff5cf);
                self.panel(rect(-13., -7., 26., 17.), 3. * u, 0xffe09a);
                self.panel(rect(-10., -5., 20., 10.), 1.4 * u, 0xe7ad54);
                self.panel(rect(-10., -4., 20., 10.), 1.4 * u, WHITE);
                self.enamel(rect(-13., -2., 26., 13.), 2.8 * u, 0xfffbd8, 0xffce64);
            }
            GARAGE => {
                self.line(
                    &[pt(-12., 1.), pt(-7., -7.), pt(7., -7.), pt(12., 1.)],
                    2.6 * u,
                    WHITE,
                );
                self.enamel(rect(-14., -1., 28., 10.), 3. * u, WHITE, 0xbce7fb);
                for dx in [-11., 7.] {
                    self.panel(rect(dx, 7., 4., 4.), u, 0x9cbbd5);
                    self.panel(rect(dx - 0.5, 1., 5., 2.5), u, 0x126399);
                }
                self.panel(rect(-5., 4., 10., 2.), u, 0x163958);
            }
            STUDIO => {
                self.enamel(rect(-12., -12., 20., 24.), 3. * u, WHITE, 0xc8f2ef);
                self.line(&[pt(-7., -6.), pt(2., -6.)], 2. * u, 0x28919e);
                self.line(&[pt(-7., -1.), pt(-3., -1.)], 2. * u, 0x28919e);
                self.line(&[pt(-2., 8.), pt(11., -5.)], 6. * u, 0x125575);
                self.line(&[pt(-1., 7.), pt(11., -5.)], 4. * u, 0xffbd4e);
                self.line(&[pt(10., -4.), pt(12., -6.)], 4. * u, 0xff8567);
            }
            1 => {
                self.alpha(rect(-9., -10., 21., 23.), 3. * u, 0x173a97, 100);
                self.enamel(rect(-11., -12., 21., 23.), 3. * u, WHITE, 0xc7e9ff);
                if d >= 28. {
                    self.panel(rect(-8., -12., 1.2, 23.), 0., 0x9cc5ef);
                }
                for (j, w) in [7., 11., 8.].into_iter().enumerate() {
                    self.panel(
                        rect(-5., -4. + j as f32 * 4., w, 1.5_f32.max(1. / u)),
                        0.75 * u,
                        0x618dd6,
                    );
                }
                ribbon(self, x + 4. * u, y - 7.5 * u, 9. * u, 0xff735f);
            }
            2 => {
                self.line(&[pt(-11., -5.), pt(-4., 1.), pt(-11., 7.)], 3.1 * u, WHITE);
                self.line(&[pt(0., 7.), pt(11., 7.)], 2.8 * u, 0x65efdc);
                if d >= 28. {
                    for j in 0..3 {
                        self.circle(
                            x + (-11. + j as f32 * 4.) * u,
                            y - 11. * u,
                            1.1 * u,
                            0xa9bacd,
                        );
                    }
                }
            }
            3 => {
                for (j, ht) in [9., 16., 22., 13.].into_iter().enumerate() {
                    self.enamel(
                        rect(-11.5 + j as f32 * 6.3, 11. - ht, 4.2, ht),
                        2.1 * u,
                        WHITE,
                        if j == 2 { 0xe1fff4 } else { 0x80e8dc },
                    );
                }
            }
            4 => {
                for j in 0..8 {
                    let ang = j as f32 * TAU / 8.;
                    let tick = |r: f32| pt(r * ang.cos(), r * ang.sin());
                    self.line(&[tick(9.), tick(11.5)], 4.7 * u, 0xf7fbff);
                }
                self.circle(x, y, 10.5 * u, 0xf7fbff);
                self.circle(x, y, 6.7 * u, 0x526d90);
                self.circle(x, y, 4.2 * u, 0xb9eaff);
            }
            5 => {
                self.panel(rect(-13., -10., 26., 21.), 4. * u, WHITE);
                self.circle(x + 6. * u, y - 4. * u, 3. * u, 0xffad45);
                self.line(&[pt(-10., 6.), pt(-4., -1.), pt(3., 7.)], 3.5 * u, 0xdc4169);
                self.line(&[pt(1., 6.), pt(5., 2.), pt(10., 7.)], 3. * u, 0xff8657);
            }
            6 => {
                self.line(
                    &[pt(-5., 8.), pt(-5., -7.), pt(10., -10.), pt(10., 5.)],
                    3. * u,
                    WHITE,
                );
                self.line(&[pt(-5., -5.), pt(10., -8.)], 3. * u, WHITE);
                for (a, b) in [(-8., 8.), (7., 5.)] {
                    self.circle(x + a * u, y + b * u, 4.4 * u, WHITE);
                }
            }
            7 => {
                self.circle(x, y - 6. * u, 6. * u, WHITE);
                self.panel(rect(-11., 2., 22., 11.), 5.5 * u, WHITE);
            }
            16 => {
                self.panel(rect(-12., -10., 11., 20.), 2.5 * u, WHITE);
                self.panel(rect(1.5, -10., 10.5, 9.), 2.5 * u, 0xd7e5ff);
                self.panel(rect(1.5, 1., 10.5, 9.), 2.5 * u, WHITE);
            }
            15 => {
                self.circle(x, y - 10. * u, 2.4 * u, WHITE);
                self.circle(x, y + 9. * u, 3. * u, 0xffedbe);
                self.panel(rect(-8., -10., 16., 17.), 8. * u, WHITE);
                self.panel(rect(-8., -2., 16., 8.), u, WHITE);
                self.panel(rect(-11., 3., 22., 4.5), 2.25 * u, WHITE);
                self.line(
                    &[pt(-4., -3.), pt(-3., -5.), pt(-1., -6.)],
                    1.6 * u,
                    0xffde9b,
                );
            }
            13 => {
                self.line(&[pt(4., 4.), pt(11., 11.)], 4.2 * u, WHITE);
                self.circle(x - 2. * u, y - 2. * u, 10. * u, WHITE);
                self.enamel(rect(-9., -9., 14., 14.), 7. * u, 0x9eeeff, 0x248ddb);
                self.line(&[pt(-6., -3.), pt(-5., -5.), pt(-3., -6.)], 1.5 * u, WHITE);
            }
            8 => {
                self.panel(rect(-6., -12., 12., 8.), 2. * u, WHITE);
                self.panel(rect(-4., -10., 8., 5.), u, 0xd46635);
                self.panel(rect(-13., -7., 26., 18.), 3. * u, WHITE);
                self.line(&[pt(-13., 0.), pt(13., 0.)], 1.5 * u, 0xe88442);
                self.panel(rect(-2., -2., 4., 5.), u, 0xb94b28);
            }
            14 => {
                self.alpha(rect(-10., -9., 16., 18.), 2.5 * u, WHITE, 70);
                ribbon(self, x + 1.5 * u, y - u, 23. * u, WHITE);
            }
            18 => {
                self.panel(rect(-11., -11., 22., 23.), 3. * u, 0xffcdca);
                self.panel(rect(-11., -8., 22., 17.), 2.5 * u, WHITE);
                self.panel(rect(-8., -8., 1.3, 17.), 0., 0xffcdca);
                ribbon(self, x + 3. * u, y - 4. * u, 13. * u, 0xe84861);
            }
            9 => {
                self.line(&[pt(-8., -9.), pt(-8., 9.)], 1.6 * u, WHITE);
                for k in [-8., 0., 8.] {
                    self.circle(x - 8. * u, y + k * u, 2.6 * u, WHITE);
                    self.panel(
                        rect(-2., k - 1.4, if k == 0. { 9. } else { 13. }, 2.8),
                        1.4 * u,
                        WHITE,
                    );
                }
            }
            17 => {
                self.circle(x, y + u, 11.4 * u, 0xeae5ff);
                self.circle(x, y + u, 8.9 * u, 0x7055d2);
                self.line(&[pt(0., -4.5), pt(0., 1.), pt(4., 3.5)], 2.1 * u, WHITE);
                self.line(&[pt(-2., -12.5), pt(2., -12.5)], 2.4 * u, WHITE);
                self.line(&[pt(8., -7.), pt(10., -9.)], 2.4 * u, WHITE);
            }
            _ => {
                let mut strip = tiny_skia::PathBuilder::new();
                strip.move_to(x - d / 2., y - 7. * u);
                strip.line_to(x - d / 2., y - 9.5 * u);
                strip.quad_to(x - d / 2., y - d / 2., x - 9.5 * u, y - d / 2.);
                strip.line_to(x + 9.5 * u, y - d / 2.);
                strip.quad_to(x + d / 2., y - d / 2., x + d / 2., y - 9.5 * u);
                strip.line_to(x + d / 2., y - 7. * u);
                strip.close();
                self.fill(&strip.finish().unwrap(), 0xf44556, 255);
                for k in [-8., 8.] {
                    self.panel(rect(k - 1.2, -17., 2.4, 6.), 1.2 * u, WHITE);
                }
                self.center(
                    rect(-18., -7., 36., 26.),
                    &self.day.to_string(),
                    18. * u,
                    0x213550,
                    true,
                );
            }
        }
        if d >= 28. {
            self.reflection(a, radius, false);
        }
    }
}

impl Canvas {
    pub fn dial(&mut self, x: f32, y: f32, minutes: u32, size: f32, theme: design::Theme) {
        let u = size / 48.;
        let hand = |turn: f32, length: f32| {
            let angle = TAU * turn;
            (x + angle.sin() * length * u, y - angle.cos() * length * u)
        };
        self.alpha(
            r(x - 24. * u, y - 22. * u, size, size),
            size / 2.,
            0x163058,
            38,
        );
        self.alpha(
            r(x - 24. * u, y - 24. * u, size, size),
            size / 2.,
            theme.bg,
            245,
        );
        for i in 0..60 {
            let turn = i as f32 / 60.;
            let (inner, weight, ink) = match i % 15 {
                0 => (16., 1.25, theme.ink),
                5 | 10 => (18., 0.85, theme.muted),
                _ if size >= 110. => (19.4, 0.35, theme.line),
                _ => continue,
            };
            self.line(&[hand(turn, inner), hand(turn, 20.5)], weight * u, ink);
        }
        for (period, length, weight, ink) in
            [(720, 10., 2.6, theme.ink), (60, 15., 1.8, theme.accent)]
        {
            let tip = hand((minutes % period) as f32 / period as f32, length);
            self.line(&[(x, y), tip], weight * u, ink);
        }
        self.circle(x, y, 2.1 * u, theme.ink);
        self.circle(x, y, 0.95 * u, theme.bg);
    }
    pub fn quick_symbol(&mut self, op: Op, x: f32, y: f32, ink: u32) {
        match op {
            Op::Dark => {
                let mut p = tiny_skia::PathBuilder::new();
                p.move_to(x + 1., y - 7.);
                p.cubic_to(x - 10., y - 6., x - 7., y + 11., x + 4., y + 5.);
                p.line_to(x + 7., y + 2.);
                p.cubic_to(x + 1., y + 4., x - 3., y - 2., x + 1., y - 7.);
                p.close();
                self.fill(&p.finish().unwrap(), ink, 255);
            }
            Op::Tile => {
                self.panel(r(x - 7., y - 6., 6., 12.), 1.4, ink);
                for dy in [-6., 1.] {
                    self.panel(r(x + 1., y + dy, 6., 5.), 1.4, ink);
                }
            }
            Op::Motion => {
                for dx in [-5., 1.] {
                    self.line(
                        &[(x + dx, y - 5.), (x + dx + 5., y), (x + dx, y + 5.)],
                        2.,
                        ink,
                    );
                }
            }
            Op::Wallpaper => {
                self.line(
                    &[
                        (x - 7., y + 5.),
                        (x - 2., y - 2.),
                        (x + 1., y + 2.),
                        (x + 4., y - 1.),
                        (x + 7., y + 5.),
                        (x - 7., y + 5.),
                    ],
                    1.6,
                    ink,
                );
                self.circle(x + 2., y - 5., 1.8, ink);
            }
            Op::Reboot => {
                let arc: Vec<_> = (0..=20)
                    .map(|i| {
                        let a = TAU * (0.12 + 0.76 * i as f32 / 20.);
                        (x + 6. * a.sin(), y - 6. * a.cos())
                    })
                    .collect();
                self.line(&arc, 1.8, ink);
                self.line(&[(x, y - 7.), (x, y - 1.)], 1.8, ink);
            }
            _ => {
                for dy in [-4., 4.] {
                    self.line(&[(x - 7., y + dy), (x + 7., y + dy)], 1.6, ink);
                    self.circle(x - dy * 0.8, y + dy, 2.6, ink);
                }
            }
        }
    }
}

impl Desktop {
    pub(super) fn shortcut_symbol(&mut self, op: Op, x: f32, y: f32, ink: u32) {
        match op {
            Op::Search => self.magnifier(x, y, ink),
            Op::Launch(TIMELINE) => {
                for dy in [-5., 0., 5.] {
                    self.canvas.circle(x - 6., y + dy, 1.4, ink);
                    self.canvas
                        .line(&[(x - 2., y + dy), (x + 7., y + dy)], GLYPH_STROKE, ink);
                }
            }
            Op::Overview(_) => self.canvas.quick_symbol(Op::Tile, x, y, ink),
            Op::Inbox => {
                self.canvas.line(
                    &[
                        (x - 7., y + 4.),
                        (x - 5., y + 1.),
                        (x - 5., y - 3.),
                        (x - 3., y - 6.),
                        (x, y - 7.),
                        (x + 3., y - 6.),
                        (x + 5., y - 3.),
                        (x + 5., y + 1.),
                        (x + 7., y + 4.),
                        (x - 7., y + 4.),
                    ],
                    GLYPH_STROKE,
                    ink,
                );
                self.canvas
                    .line(&[(x - 1.5, y + 7.), (x + 1.5, y + 7.)], GLYPH_STROKE, ink);
            }
            _ => unreachable!(),
        }
    }
}
