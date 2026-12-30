// Galpi Circuit. World XY is the tabletop, Z is height. Mesh positions, racing
// lines and desktop hit targets share this coordinate system.
use super::*;
use std::f32::consts::TAU;

type P = [f32; 2];
fn dist(a: P, b: P) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn mix(a: P, b: P, t: f32) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn unit(a: P, b: P) -> P {
    let d = dist(a, b).max(0.001);
    [(b[0] - a[0]) / d, (b[1] - a[1]) / d]
}
fn cross(a: P, b: P, c: P) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn spline(points: &[P], steps: usize) -> Vec<P> {
    let n = points.len();
    let mut line = Vec::new();
    for i in 0..n {
        let [a, b, c, d] = [n - 1, 0, 1, 2].map(|j| points[(i + j) % n]);
        for k in 0..steps {
            let t = k as f32 / steps as f32;
            line.push([0, 1].map(|j| {
                b[j] + 0.5
                    * t
                    * (c[j] - a[j]
                        + t * (2. * a[j] - 5. * b[j] + 4. * c[j] - d[j]
                            + t * (3. * (b[j] - c[j]) + d[j] - a[j])))
            }));
        }
    }
    line
}
const COURSE: &[P] = &[
    [375., 639.],
    [256., 641.],
    [169., 588.],
    [158., 493.],
    [183., 365.],
    [223., 294.],
    [310., 267.],
    [418., 287.],
    [567., 348.],
    [641., 321.],
    [713., 151.],
    [781., 100.],
    [869., 110.],
    [983., 213.],
    [1080., 311.],
    [1113., 380.],
    [1082., 450.],
    [1005., 488.],
    [855., 537.],
    [785., 522.],
    [718., 465.],
    [662., 485.],
    [600., 613.],
    [521., 660.],
];
const ISLAND: &[P] = &[
    [50., 338.],
    [149., 267.],
    [220., 213.],
    [330., 199.],
    [455., 231.],
    [578., 277.],
    [616., 231.],
    [670., 90.],
    [784., 31.],
    [908., 54.],
    [1027., 166.],
    [1153., 303.],
    [1180., 404.],
    [1115., 524.],
    [1078., 666.],
    [844., 681.],
    [681., 585.],
    [573., 714.],
    [362., 709.],
    [178., 681.],
    [97., 562.],
    [20., 437.],
];
const SAMPLES: usize = 800;
struct Track {
    line: Vec<P>,
    step: f32,
}
impl Track {
    fn new() -> Self {
        // Resample the Catmull-Rom curve by distance so wheel speed and kerb
        // lengths don't depend on the spacing of the control points.
        let mut raw = spline(COURSE, 64);
        raw.push(raw[0]);
        let step = raw.windows(2).map(|w| dist(w[0], w[1])).sum::<f32>() / SAMPLES as f32;
        let mut line = Vec::new();
        let mut j = 0;
        let mut pos = 0.;
        for k in 0..SAMPLES {
            let s = k as f32 * step;
            while pos + dist(raw[j], raw[j + 1]) < s {
                pos += dist(raw[j], raw[j + 1]);
                j += 1;
            }
            line.push(mix(
                raw[j],
                raw[j + 1],
                (s - pos) / dist(raw[j], raw[j + 1]),
            ));
        }
        Self { line, step }
    }
    fn length(&self) -> f32 {
        self.step * SAMPLES as f32
    }
    fn point(&self, s: f32) -> P {
        let p = (s / self.step).rem_euclid(SAMPLES as f32);
        let i = p as usize % SAMPLES;
        mix(self.line[i], self.line[(i + 1) % SAMPLES], p.fract())
    }
    fn tangent(&self, s: f32) -> P {
        unit(self.point(s - 3.), self.point(s + 3.))
    }
    fn offset(&self, s: f32, l: f32) -> P {
        let [x, y] = self.point(s);
        let [dx, dy] = self.tangent(s);
        [x - dy * l, y + dx * l]
    }
    fn bend(&self, s: f32) -> f32 {
        let a = self.tangent(s - 24.);
        let b = self.tangent(s + 24.);
        (a[0] * b[1] - a[1] * b[0]).clamp(-1., 1.)
    }
}
#[wasm_bindgen]
pub struct Circuit {
    track: Track,
    s: [f32; 3],
    speed: [f32; 3],
    lane: [f32; 3],
    previous_s: [f32; 3],
    previous_lane: [f32; 3],
    accumulator: f64,
    decision: u8,
    targets: [[f32; 2]; 3],
}
#[wasm_bindgen]
impl Circuit {
    pub fn create() -> Self {
        Self {
            track: Track::new(),
            s: [294., 134., -31.],
            speed: [141., 117., 96.],
            lane: [0.; 3],
            previous_s: [294., 134., -31.],
            previous_lane: [0.; 3],
            accumulator: 0.,
            decision: 0,
            targets: [[0.; 2]; 3],
        }
    }
    pub fn mesh(&self, kind: usize) -> Vec<f32> {
        let mut m = Mesh::default();
        if kind > 3 {
            return vec![];
        }
        if kind == 0 {
            m.terrain(&self.track);
            m.paddock();
        } else {
            m.car(kind);
        }
        m.0
    }
    // Keep one simulation step for interpolation, even on high-refresh screens.
    pub fn tick(&mut self, elapsed: f64) -> Vec<f32> {
        const STEP: f64 = 1. / 60.;
        self.accumulator += elapsed.clamp(0., 0.1);
        let t = &self.track;
        while self.accumulator + 1e-10 >= STEP {
            self.accumulator -= STEP;
            if self.decision == 0 {
                for i in 0..3 {
                    let s = self.s[i];
                    let curve = t.bend(s + 22.).abs().max(t.bend(s + 51.).abs() * 0.78);
                    let speed = [187., 157., 127.][i] * (1. - [0.36, 0.43, 0.48][i] * curve);

                    let mut near: f32 = 0.;
                    for (j, other) in self.s.iter().enumerate() {
                        if i != j {
                            let delta = (other - s + t.length() * 0.5).rem_euclid(t.length())
                                - t.length() * 0.5;
                            near = near.max(((170. - delta.abs()) / 90.).clamp(0., 1.));
                        }
                    }
                    let target = (1. - near) * t.bend(s) * 10. + near * [23., 0., -23.][i];
                    self.targets[i] = [speed, target];
                }
            }
            self.decision = (self.decision + 1) % 3;
            self.previous_s = self.s;
            self.previous_lane = self.lane;
            let dt = STEP as f32;
            for i in 0..3 {
                let [speed, target] = self.targets[i];
                self.speed[i] += (speed - self.speed[i]).clamp(-170. * dt, 85. * dt);
                self.lane[i] += (target - self.lane[i]) * (dt * 4.2);
                self.s[i] = (self.s[i] + dt * self.speed[i]).rem_euclid(t.length());
            }
        }
        let alpha = (self.accumulator / STEP) as f32;
        let mut poses = Vec::with_capacity(12);
        for i in 0..3 {
            // Interpolate along the track, including across the finish line.
            let delta = (self.s[i] - self.previous_s[i]).rem_euclid(t.length());
            let s = self.previous_s[i] + delta * alpha;
            let l = self.previous_lane[i] + (self.lane[i] - self.previous_lane[i]) * alpha;
            let [x, y] = t.offset(s, l);
            let [a, b] = unit(t.offset(s - 9., l), t.offset(s + 9., l));
            poses.extend([x, y, a, b]);
        }
        poses
    }
}

type V = [f32; 3];
fn at(p: P, z: f32) -> V {
    [p[0], p[1], z]
}
#[derive(Default)]
struct Mesh(Vec<f32>);
impl Mesh {
    fn tri(&mut self, a: V, b: V, c: V, color: u32, shade: f32) {
        for v in [a, b, c] {
            self.0.extend(v);
            self.0.extend([color as f32, shade]);
        }
    }
    fn quad(&mut self, q: [V; 4], color: u32, shade: f32) {
        self.tri(q[0], q[1], q[2], color, shade);
        self.tri(q[2], q[3], q[0], color, shade)
    }
    fn slab(&mut self, base: V, size: V, color: u32) {
        let [x, y, z] = base;
        let [w, d, h] = size;
        let q = [
            [x - w / 2., y - d / 2., z],
            [x + w / 2., y - d / 2., z],
            [x + w / 2., y + d / 2., z],
            [x - w / 2., y + d / 2., z],
        ];
        let top = q.map(|[x, y, z]| [x, y, z + h]);
        if h > 0. {
            for i in 0..4 {
                let j = (i + 1) % 4;
                self.quad(
                    [q[i], q[j], top[j], top[i]],
                    color,
                    [0.85, 0.58, 0.71, 0.9][i],
                );
            }
        }
        self.quad(top, color, 1.);
    }
    fn drum(&mut self, p: V, r: f32, end: f32, h: f32, color: u32) {
        let [x, y, z] = p;
        for i in 0..12 {
            let point = |k: usize, r: f32, h: f32| {
                let a = k as f32 * TAU / 12.;
                [x + r * a.cos(), y + r * a.sin(), z + h]
            };
            let (a, b) = (point(i, end, h), point(i + 1, end, h));
            self.tri([x, y, z + h], a, b, color, 1.);
            if h > 0. {
                self.quad(
                    [point(i, r, 0.), point(i + 1, r, 0.), b, a],
                    color,
                    0.79 - 0.14 * (i as f32 * TAU / 12.).cos(),
                );
            }
        }
    }
    fn shadow(&mut self, x: f32, y: f32, r: f32, z: f32) {
        for j in 0..3 {
            let a = r * (1. - j as f32 * 0.14);
            for i in 0..16 {
                let p = |k: usize| {
                    let t = k as f32 * TAU / 16.;
                    [
                        x + t.cos() * a,
                        y + t.sin() * a * 0.64,
                        z + 0.015 * j as f32,
                    ]
                };
                self.tri([x, y, z], p(i), p(i + 1), 0x172f38, -0.09);
            }
        }
    }
    fn terrain(&mut self, t: &Track) {
        let outline = spline(ISLAND, 6);
        let n = outline.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let (a, b) = (outline[i], outline[j]);
            for (h, lo, col) in [
                (0., -3., 0xcbd8a9),
                (-3., -14., 0xbb9f7b),
                (-14., -18., 0x8b7662),
            ] {
                self.quad(
                    [at(a, h), at(b, h), at(b, lo), at(a, lo)],
                    col,
                    0.9 + 0.1 * unit(a, b)[1],
                );
            }
            let out = |i: usize, r: f32| {
                let [dx, dy] = unit(outline[(i + n - 1) % n], outline[(i + 1) % n]);
                let [x, y] = outline[i];
                [x + r * dy + 7., y - r * dx + 9., -19.]
            };
            for k in 0..16 {
                let r = k as f32 * 3.;
                self.quad(
                    [out(i, r), out(j, r), out(j, r + 3.), out(i, r + 3.)],
                    0x334746,
                    -0.14 * (1. - r / 48.).powi(2),
                );
            }
        }
        // Ear clipping preserves the concave cut-outs of the miniature base.
        let mut ids: Vec<_> = (0..n).collect();
        while ids.len() > 2 {
            let m = ids.len();
            let Some(k) = (0..m).find(|&k| {
                let [a, b, c] = [m - 1, 0, 1].map(|j| outline[ids[(k + j) % m]]);
                cross(a, b, c) > 0.
                    && !ids.iter().any(|&j| {
                        let p = outline[j];
                        p != a
                            && p != b
                            && p != c
                            && cross(a, b, p) >= 0.
                            && cross(b, c, p) >= 0.
                            && cross(c, a, p) >= 0.
                    })
            }) else {
                break;
            };
            let [a, b, c] = [m - 1, 0, 1].map(|j| at(outline[ids[(k + j) % m]], 0.));
            self.tri(a, b, c, 0xa6c38e, 2.);
            ids.remove(k);
        }
        for i in 0..SAMPLES {
            let s = i as f32 * t.step;
            let mut band = |a: f32, b: f32, z: f32, col: u32| {
                self.quad(
                    [
                        at(t.offset(s, a), z),
                        at(t.offset(s, b), z),
                        at(t.offset(s + t.step, b), z),
                        at(t.offset(s + t.step, a), z),
                    ],
                    col,
                    1.,
                )
            };
            band(-53., 53., 0.11, 0xdacdac);
            band(-45., 45., 0.2, 0xb4c0bb);
            band(
                -41.,
                41.,
                0.35,
                if (i / 6) % 2 == 0 { 0xe66650 } else { 0xfffaf3 },
            );
            band(-34., 34., 0.5, 0xf8fbf8);
            band(-32., 32., 0.62, 0xb8cbd1);
            if i % 7 < 3 {
                band(-0.55, 0.55, 0.72, 0x95b0bc);
            }
        }
        for j in 0..16 {
            for k in 0..3 {
                let s = 12. + k as f32 * 4.;
                let l = j as f32 * 4. - 32.;
                self.quad(
                    [
                        at(t.offset(s, l), 0.86),
                        at(t.offset(s + 4., l), 0.86),
                        at(t.offset(s + 4., l + 4.), 0.86),
                        at(t.offset(s, l + 4.), 0.86),
                    ],
                    if (j + k) % 2 == 0 { 0x2c4454 } else { 0xfffefa },
                    1.,
                );
            }
        }
        for (i, s) in [-55., -111., -167.].iter().enumerate() {
            let l = if i % 2 == 0 { 14. } else { -14. };
            for (a, b, u, v) in [
                (0., 28., -13., -12.),
                (0., 28., 12., 13.),
                (0., 1., -12., 12.),
            ] {
                self.quad(
                    [
                        at(t.offset(s + a, l + u), 0.82),
                        at(t.offset(s + b, l + u), 0.82),
                        at(t.offset(s + b, l + v), 0.82),
                        at(t.offset(s + a, l + v), 0.82),
                    ],
                    0xf4fbfa,
                    1.,
                );
            }
        }
    }
    fn pine(&mut self, x: f32, y: f32, h: f32) {
        self.shadow(x + h * 0.16, y + 4., h * 0.43, 0.06);
        self.slab([x, y, 0.], [4., 4., h * 0.48], 0x926749);
        for (i, col) in [0x397e69, 0x55977a, 0x75ad84].into_iter().enumerate() {
            self.drum(
                [x, y, h * (0.19 + i as f32 * 0.21)],
                h * (0.32 - i as f32 * 0.055),
                0.,
                h * 0.46,
                col,
            );
        }
    }
    fn paddock(&mut self) {
        let ink = 0x243b4a;
        let roof = 0x536f7c;
        let ivory = 0xfff6de;
        let red = 0xe66548;
        // Soft contact shadows for the roof, tower and trackside equipment.
        for (x, y, w, d) in [
            (93., 418., 86., 61.),
            (405., 489., 199., 112.),
            (557., 468., 68., 48.),
            (944., 620., 209., 87.),
            (807., 263., 84., 69.),
            (943., 382., 68., 48.),
            (847., 361., 78., 23.),
        ] {
            for j in 0..4 {
                let k = j as f32;
                let left = x - w / 2. + 2. * k;
                let right = x + w / 2. + 16. - 2. * k;
                let up = y - d / 2. + 5.;
                let bottom = y + d / 2. + 13. - 2. * k;
                let z = 0.13 + 0.015 * k;
                self.quad(
                    [
                        [left, up, z],
                        [right - 7., up, z],
                        [right, bottom, z],
                        [left + 4., bottom, z],
                    ],
                    0x16353d,
                    -0.06,
                );
            }
        }
        // Grandstand with a striped canopy.
        for x in [54., 132.] {
            self.slab([x, 396., 0.], [4., 5., 55.], ink);
        }
        for row in 0..5 {
            let y = 390. + row as f32 * 11.;
            let z = 26. - row as f32 * 5.;
            self.slab([93., y, 0.], [87., 11., z], 0xb9c9cb);
            for j in 0..8 {
                let x = 57. + j as f32 * 10.;
                self.slab(
                    [x, y, z],
                    [8., 7., 4.],
                    if row < 2 { red } else { 0x49789a },
                );
                if (j + 3 * row) % 4 == 0 {
                    self.drum([x, y, z + 4.], 3., 3., 6., ivory);
                    self.drum([x, y, z + 10.], 3., 3., 4., 0xe6ac83);
                }
            }
        }
        for i in 0..9 {
            self.slab(
                [53. + i as f32 * 10., 374., 54.],
                [10., 42., 4.],
                if i % 2 == 0 { 0xb7d2d4 } else { 0xe5eeea },
            );
        }
        // Desktop workstation, with a miniature keyboard and editor.
        self.slab([404., 488., 0.], [199., 112., 3.], 0x9ab3ac);
        self.slab([401., 485., 3.], [196., 108., 1.], 0xd8ded2);
        for x in [333., 439.] {
            for y in [457., 510.] {
                self.slab([x, y, 4.], [5., 5., 32.], roof);
            }
        }
        self.slab([386., 484., 36.], [134., 74., 5.], 0xf0dbad);
        self.slab([386., 462., 41.], [42., 16., 3.], ink);
        self.slab([386., 462., 44.], [9., 6., 13.], roof);
        self.slab([386., 462., 55.], [103., 8., 62.], ink);
        self.slab([386., 467., 60.], [96., 2., 52.], 0x102934);
        for j in 0..7 {
            let z = 105. - j as f32 * 6.;
            self.slab([347., 469., z], [5., 1., 2.], red);
            self.slab(
                [365. + (j % 3) as f32 * 6., 469., z],
                [19., 1., 2.],
                0x7bd3c3,
            );
            self.slab(
                [399., 469., z],
                [20. + (j % 2) as f32 * 13., 1., 2.],
                if j % 2 == 0 { ivory } else { 0xffb551 },
            );
        }
        self.slab([381., 500., 41.], [68., 23., 3.], roof);
        for i in 0..11 {
            for j in 0..3 {
                self.slab(
                    [353. + i as f32 * 5.6, 493. + j as f32 * 6., 44.],
                    [4.6, 4.6, 1.],
                    if i == 10 { red } else { ivory },
                );
            }
        }
        self.slab([430., 499., 41.], [13., 19., 5.], 0x8ca7ad);
        self.slab([474., 485., 4.], [29., 52., 63.], roof);
        for z in [43., 51., 59.] {
            self.slab([474., 512., z], [23., 2., 4.], ink);
        }
        self.slab([482., 512., 29.], [4., 2., 4.], 0xaeecde);
        // A small sound system and vinyl turntable.
        self.slab([557., 468., 0.], [68., 48., 10.], 0xc2774d);
        self.slab([557., 468., 10.], [69., 49., 3.], ivory);
        self.drum([550., 468., 13.], 19., 19., 3., ink);
        self.drum([550., 468., 16.], 7., 7., 1., red);
        self.slab([577., 466., 13.], [3., 27., 4.], roof);
        // Start lights.
        for y in [590., 686.] {
            self.slab([358., y, 0.], [12., 11., 4.], roof);
            self.slab([358., y, 4.], [5., 5., 54.], ink);
        }
        self.slab([358., 638., 56.], [16., 102., 8.], ink);
        for i in 0..5 {
            self.drum([358., 607. + i as f32 * 15., 64.], 6., 6., 3., 0x77de93);
        }
        // Pit garages, doors and service equipment.
        self.slab([944., 620., 0.], [209., 87., 3.], 0xb3c3bb);
        self.slab([944., 615., 3.], [185., 59., 35.], 0xe2e5dc);
        for x in [884., 944., 1004.] {
            self.slab([x, 646., 3.], [52., 4., 30.], ink);
            for j in 0..4 {
                self.slab([x, 649., 15. + j as f32 * 4.], [49., 1., 3.], 0x7a939e);
            }
            self.slab([x, 653., 3.], [5., 13., 0.5], ivory);
        }
        self.slab([944., 614., 38.], [195., 70., 4.], roof);
        self.slab([944., 644., 42.], [195., 6., 2.], red);
        for i in 0..7 {
            self.slab([867. + i as f32 * 25., 609., 42.], [21., 34., 2.], 0x89a4ac);
        }
        for x in [818., 843., 868.] {
            for j in 0..3 {
                self.drum([x, 361., j as f32 * 7.], 10., 10., 6., ink);
            }
            self.drum([x, 361., 20.], 5., 5., 1., roof);
        }
        for x in [813., 836., 859., 882.] {
            self.slab([x, 392., 0.], [11., 11., 2.], ink);
            self.drum([x, 392., 2.], 5., 1., 12., red);
            self.drum([x, 392., 7.], 3.5, 2.4, 3., ivory);
        }
        // Control tower, wraparound glazing, aerial and race flag.
        self.slab([807., 263., 0.], [74., 62., 30.], ivory);
        self.slab([807., 263., 30.], [86., 72., 5.], roof);
        self.slab([807., 263., 35.], [79., 65., 29.], 0x426778);
        for i in 0..5 {
            self.slab([777. + i as f32 * 15., 296., 36.], [2., 3., 27.], 0x98babc);
        }
        self.slab([807., 263., 64.], [89., 74., 5.], ivory);
        self.slab([807., 296., 69.], [89., 6., 3.], red);
        self.slab([790., 261., 69.], [2., 2., 53.], ink);
        for i in 0..5 {
            for j in 0..3 {
                self.slab(
                    [794. + i as f32 * 6., 261., 104. + j as f32 * 6.],
                    [6., 1., 6.],
                    if (i + j) % 2 == 0 { ink } else { ivory },
                );
            }
        }
        // Trackside camera on a plinth.
        self.slab([943., 382., 0.], [68., 48., 5.], 0xabbabe);
        self.slab([943., 382., 5.], [54., 29., 32.], ink);
        self.slab([943., 382., 37.], [23., 21., 7.], roof);
        self.drum([960., 381., 37.], 5., 5., 5., red);
        for i in 0..3 {
            self.slab(
                [943., 398. + i as f32 * 5., 7. + i as f32],
                [28. - i as f32 * 2., 6., 27. - i as f32 * 2.],
                if i == 1 { roof } else { 0x142936 },
            );
        }
        for (x, y, h) in [
            (105., 313., 52.),
            (74., 333., 69.),
            (62., 463., 52.),
            (94., 483., 38.),
            (268., 425., 45.),
            (289., 393., 57.),
            (319., 375., 40.),
            (276., 544., 45.),
            (306., 561., 35.),
            (531., 550., 48.),
            (565., 565., 36.),
            (588., 525., 52.),
            (1063., 543., 42.),
            (1082., 569., 55.),
            (791., 609., 61.),
            (751., 593., 43.),
            (979., 355., 42.),
            (901., 301., 45.),
            (883., 268., 34.),
            (725., 369., 48.),
            (743., 397., 37.),
        ] {
            self.pine(x, y, h);
        }
    }
    fn car(&mut self, id: usize) {
        let ink = 0x182631;
        let white = 0xfffaf1;
        let red = 0xeb422d;
        let paint = [0, red, 0xf3782c, 0x5caddd][id];
        self.shadow(2., 2., 29., 1.);
        self.slab([0., 0., 1.2], [42., 18., 3.], ink);
        for x in [-14., 14.] {
            for y in [-10., 10.] {
                self.slab([x, y, 1.5], [10., 5., 8.], 0x18202a);
                self.slab([x, y * 1.26, 3.], [5., 0.5, 5.], 0x7c9097);
            }
        }
        if id == 1 {
            self.slab([-4., 0., 4.], [24., 16., 5.], paint);
            self.slab([6., 0., 5.], [33., 6., 4.], white);
            self.slab([5., 0., 9.], [28., 3., 1.], red);
            self.slab([20., 0., 3.], [5., 24., 2.], ink);
            self.slab([-5., 0., 9.], [15., 7., 3.], ink);
            self.drum([0., 0., 12.], 3., 3., 2., 0xffdf65);
            self.slab([-13., 0., 9.], [10., 6., 5.], white);
        } else {
            self.slab([0., 0., 4.], [45., 20., 5.], paint);
            let roof = if id == 2 { 4. } else { 7. };
            let base = if id == 2 { 12. } else { 16. };
            let glass = [
                [base, -9., 9.],
                [base, 9., 9.],
                [roof, 6., 15.],
                [roof, -6., 15.],
            ];
            self.quad(glass, 0x2c4857, 1.);
            self.quad(
                [
                    [-base, 9., 9.],
                    [-base, -9., 9.],
                    [-roof - 3., -6., 15.],
                    [-roof - 3., 6., 15.],
                ],
                0x253f50,
                1.,
            );
            for side in [-1., 1.] {
                self.quad(
                    [
                        [-base, 9. * side, 9.],
                        [base, 9. * side, 9.],
                        [roof, 6. * side, 15.],
                        [-roof - 3., 6. * side, 15.],
                    ],
                    ink,
                    1.,
                );
            }
            self.slab(
                [-2., 0., 12.],
                [if id == 3 { 17. } else { 10. }, 13., 3.],
                if id == 2 { ink } else { paint },
            );
            for y in [-9., 9.] {
                self.slab([14., y, 9.], [13., 4., 2.], paint);
                self.slab([20., y, 11.], [4., 4., 1.], white);
                self.slab([-20., y, 9.], [4., 4., 2.], red);
            }
            if id == 2 {
                self.slab([-10., 0., 13.], [16., 2., 3.], paint);
                self.slab([15., 0., 9.], [11., 9., 0.3], ink);
                for y in [-8., 8.] {
                    self.slab([-13., y, 9.], [14., 5., 2.], ink);
                }
            } else {
                self.slab([0., -3., 15.], [16., 3., 0.4], white);
                self.slab([0., 0., 15.], [16., 3., 0.4], red);
            }
        }
        for y in [-6., 6.] {
            self.slab([-19., y, 4.], [2., 2., 10.], ink);
        }
        self.slab(
            [-20., 0., 14.],
            [5., 25., 2.],
            if id == 1 { white } else { ink },
        );
    }
}

fn layout(width: f32, height: f32) -> [f32; 4] {
    let portrait = width < height * 0.89;
    // Leave space for the clock widget above the tall layout and the dock below.
    let headroom = if portrait {
        (height * 0.22).min(186.)
    } else {
        0.
    };
    let h = (height - 81.).max(height * 0.72) - headroom;
    let (sx, sy) = if portrait {
        (765., 945.)
    } else {
        (1240., 593.)
    };
    [
        (width / sx).min(h / sy),
        width / 2.,
        headroom + h / 2. + 6.,
        portrait as u8 as f32,
    ]
}
#[derive(Default)]
pub(super) struct Camera {
    cars: Option<[[f32; 2]; 3]>,
    radius: f32,
    pub(super) press: Option<(P, Option<usize>)>,
    target: Option<usize>,
    focus: P,
    progress: f32,
    returning: bool,
}

impl Camera {
    fn pick(&self, p: P) -> Option<usize> {
        self.cars?
            .into_iter()
            .enumerate()
            .map(|(i, c)| (i, dist(c, p)))
            .filter(|(_, d)| *d <= self.radius)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
    pub(super) fn active(&self) -> bool {
        self.target.is_some()
    }
    pub(super) fn exit(&mut self) {
        self.press = None;
        self.returning = self.active();
    }
    fn project(&mut self, mut view: [f32; 4], poses: &[f32], dt: f32) -> [f32; 4] {
        let points: [P; 3] = std::array::from_fn(|i| {
            let x = poses[4 * i] - 600.;
            let y = poses[4 * i + 1] - 375.;
            if view[3] > 0. {
                [-y, x * 0.76]
            } else {
                [x, y * 0.76]
            }
        });
        if let Some(id) = self.target {
            let dt = dt.clamp(0., 0.1);
            let goal = points[id];
            if self.progress == 0. {
                self.focus = goal;
            }
            // Damp the camera independently of the display refresh rate.
            self.focus = mix(self.focus, goal, 1. - (-dt * 15.).exp());
            self.progress = (self.progress
                + if self.returning {
                    -dt / 0.42
                } else {
                    dt / 0.65
                })
            .clamp(0., 1.);
            let t = self.progress * self.progress * (3. - 2. * self.progress);
            // Interpolate screen position and zoom together so cars at the
            // outer edge never leave the viewport during the transition.
            let close = view[0] * if view[3] > 0. { 4.2 } else { 3.35 };
            view[0] += (close - view[0]) * t;
            view[1] -= self.focus[0] * close * t;
            view[2] -= (self.focus[1] - 4.) * close * t;
            if self.returning && self.progress == 0. {
                self.target = None;
                self.returning = false;
            }
        }
        self.cars =
            Some(points.map(|[x, y]| [view[1] + x * view[0], view[2] + (y - 4.) * view[0]]));
        self.radius = (view[0] * 26.).max(23.);
        view
    }
}

impl Desktop {
    pub(super) fn camera_available(&self) -> bool {
        self.live_circuit
            && self.menu == 0
            && self.circuit_state() != 0
            && !(0..N).any(|i| self.wm.visible(i))
    }
    pub(super) fn camera_cursor(&self, x: f32, y: f32) -> bool {
        self.camera.pick([x, y]).is_some() && self.camera_available()
    }
    pub(super) fn camera_down(&mut self, x: f32, y: f32) {
        // A car may have moved away by pointer-up.
        self.camera.press = self
            .camera_available()
            .then(|| ([x, y], self.camera.pick([x, y])));
    }
    pub(super) fn camera_up(&mut self, x: f32, y: f32) {
        if let Some((start, car)) = self.camera.press.take()
            && dist(start, [x, y]) <= 10.
            && self.camera_available()
        {
            if car.is_none() || car == self.camera.target {
                self.camera.exit();
            } else {
                self.camera.target = car;
                self.camera.returning = false;
            }
        }
    }
}

impl Desktop {
    pub(super) fn circuit_targets(&mut self) {
        let [scale, cx, cy, portrait] = layout(self.wm.w, self.wm.h);
        for (x, y, z, w, h, id, label) in [
            (
                405.,
                482.,
                36.,
                202.,
                150.,
                READER,
                tr!("작업실 · 개발 노트", "Workshop · Dev Notes"),
            ),
            (
                557.,
                468.,
                8.,
                69.,
                56.,
                MUSIC,
                tr!("턴테이블 · 음악", "Turntable · Music"),
            ),
            (
                943.,
                382.,
                18.,
                72.,
                72.,
                GALLERY,
                tr!("카메라 · 갤러리", "Camera · Gallery"),
            ),
            (
                944.,
                615.,
                20.,
                205.,
                103.,
                GARAGE,
                tr!("피트 · 개러지", "Pit · Garage"),
            ),
            (
                807.,
                263.,
                37.,
                93.,
                136.,
                PROFILE,
                tr!("관제탑 · 프로필", "Tower · Profile"),
            ),
        ] {
            let (x, y, w, h) = if portrait > 0. {
                (375. - y, x - 600., h, w)
            } else {
                (x - 600., y - 375., w, h)
            };
            let a = r(
                cx + (x - w / 2.) * scale,
                cy + ((y - h / 2.) * 0.76 - z * 0.65) * scale,
                w * scale,
                h * 0.76 * scale,
            );
            self.add(None, a, Op::Launch(id), label);
        }
    }
}
#[wasm_bindgen]
impl Desktop {
    pub fn circuit_camera(&mut self, poses: &[f32], dt: f32) -> Vec<f32> {
        if poses.len() != 12 {
            return Vec::new();
        }
        let active = self.camera.active();
        let view = self.camera.project(layout(self.wm.w, self.wm.h), poses, dt);
        if self.camera.active() {
            view.to_vec()
        } else {
            if active {
                self.invalidate();
            }
            Vec::new()
        }
    }
    pub fn circuit_layout(&self) -> Vec<f32> {
        layout(self.wm.w, self.wm.h).to_vec()
    }
    // Wire format for the browser adapter: visible, night, then frame cap.
    pub fn circuit_state(&self) -> u32 {
        if self.wallpaper != 0
            || self.explorer.custom_wallpaper()
            || self.boot
            || (self.lock.active && !self.lock.startup)
        {
            return 0;
        }
        if self.lock.startup {
            return 1 | ((self.dark as u32) << 1) | if self.wm.motion { 30 << 2 } else { 0 };
        }
        let fps = if !self.wm.motion
            || self.wm.visible(GARAGE)
            || (0..N).any(|i| self.wm.visible(i) && self.wm.windows[i].max)
            || (self.menu == 0
                && self.wm.front == READER
                && self.wm.visible(READER)
                && self.reading.focus
                && !self.notes.index)
            || (self.menu == 0
                && self.wm.front == GALLERY
                && self.wm.visible(GALLERY)
                && self.gallery.view.full
                && self.gallery.draft.is_none()
                && self.gallery.photo.is_some())
        {
            0
        } else {
            // Sample the projected road instead of counting windows. Overlaps
            // cover a sample only once and the dock margin is excluded.
            let [scale, cx, cy, portrait] = layout(self.wm.w, self.wm.h);
            let board = (self.menu == 5).then(|| self.dashboard_area());
            let covered = COURSE
                .iter()
                .filter(|&&[x, y]| {
                    let (x, y) = if portrait > 0. {
                        (375. - y, x - 600.)
                    } else {
                        (x - 600., y - 375.)
                    };
                    let (x, y) = (cx + scale * x, cy + scale * y * 0.76);
                    board.is_some_and(|b| b.has(x, y))
                        || (0..N).any(|i| self.wm.visible(i) && self.wm.windows[i].pos.has(x, y))
                })
                .count();
            if self.camera.active() {
                60
            } else if covered == 0 {
                120
            } else if covered * 2 >= COURSE.len() {
                30
            } else {
                60
            }
        };
        1 | ((self.dark as u32) << 1) | (fps << 2)
    }
    pub fn circuit_ready(&mut self, ready: bool) {
        if self.live_circuit != ready {
            self.live_circuit = ready;
            self.invalidate();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn follow_camera_uses_press_pose_and_restores_overview() {
        let mut os = Desktop::new("/", &[], false);
        os.resize(1440., 900., 1.);
        os.boot = false;
        os.menu = 0;
        os.live_circuit = true;
        let mut race = Circuit::create();
        for (w, h) in [(1440., 900.), (390., 844.)] {
            os.resize(w, h, 1.);
            for id in 0..3 {
                let poses = race.tick(0.);
                assert!(os.circuit_camera(&poses, 0.).is_empty());
                let [x, y] = os.camera.cars.unwrap()[id];
                os.touch(0, x, y);
                os.circuit_camera(&race.tick(0.1), 0.1);
                os.touch(2, x, y);
                assert_eq!(os.camera.target, Some(id));
                for _ in 0..60 {
                    os.circuit_camera(&race.tick(1. / 60.), 1. / 60.);
                }
                let view = os.circuit_layout();
                assert!(dist(os.camera.cars.unwrap()[id], [view[1], view[2]]) < 60.);
                if id == 0 {
                    os.key("Escape", false);
                } else {
                    os.pointer(0, 5., 5.);
                    os.pointer(2, 5., 5.);
                }
                for _ in 0..30 {
                    os.circuit_camera(&race.tick(1. / 60.), 1. / 60.);
                }
                assert!(!os.camera.active());
            }
        }
    }
    #[test]
    fn exposure_limits_wallpaper_rate() {
        let mut os = Desktop::new("/", &[], false);
        os.resize(1440., 900., 1.);
        os.boot = false;
        os.menu = 0;
        assert_eq!(os.circuit_state() >> 2, 120);
        os.launch(PROFILE);
        os.wm.windows[PROFILE].pos = r(0., 0., 400., 900.);
        assert_eq!(os.circuit_state() >> 2, 60);
        os.wm.windows[PROFILE].pos = r(0., 0., 1440., 900.);
        assert_eq!(os.circuit_state() >> 2, 30);
        os.wm.windows[PROFILE].max = true;
        assert_eq!(os.circuit_state() >> 2, 0);
    }
    #[test]
    fn fixed_step_is_independent_of_render_cadence() {
        let simulate = |hz: usize| {
            let mut race = Circuit::create();
            for _ in 0..hz * 30 {
                race.tick(1. / hz as f64);
            }
            race.tick(0.)
        };
        let base = simulate(60);
        for hz in [20, 30, 90, 120, 144] {
            assert_eq!(base, simulate(hz));
        }
        let mut race = Circuit::create();
        let p = race.tick(1. / 60.);
        assert_ne!(p, race.tick(1. / 120.));
    }
    #[test]
    fn racing_lines_wrap_and_overtake() {
        let mut race = Circuit::create();
        let t = &race.track;
        assert!(dist(t.point(0.), t.point(t.length())) < 0.01);
        for i in 0..SAMPLES {
            let step = dist(t.line[i], t.line[(i + 1) % SAMPLES]);
            assert!((t.step - step).abs() < 0.06);
        }
        let mut laps = [0; 3];
        for _ in 0..3600 {
            let previous = race.s;
            let poses = race.tick(1. / 30.);
            assert!(poses.iter().all(|x| x.is_finite()));
            for i in 0..3 {
                if race.s[i] < previous[i] {
                    laps[i] += 1;
                }
                assert!(race.lane[i].abs() < 24.);
                for j in 0..i {
                    let pos = |n: usize| [poses[4 * n], poses[4 * n + 1]];
                    assert!(dist(pos(i), pos(j)) > 19.);
                }
            }
        }
        assert!(
            laps[0] > laps[1] && laps[1] > laps[2] && laps[2] > 0,
            "{laps:?}"
        );
    }
    #[test]
    fn geometry_and_paused_poses_are_stable() {
        let mut race = Circuit::create();
        assert_eq!(race.tick(0.), race.tick(0.));
        for id in 0..4 {
            let mesh = race.mesh(id);
            assert!(mesh.len() > 300 && mesh.len() % 15 == 0);
            assert!(mesh.iter().all(|x| x.is_finite()));
        }
    }
}
