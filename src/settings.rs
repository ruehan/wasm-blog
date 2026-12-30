use super::*;
use design::*;

impl Desktop {
    pub(super) fn settings_window(&mut self, frame: Rect, t: Theme) {
        let wide = frame.w >= 690. && frame.h >= 420.;
        let pad = if wide {
            (frame.w * 0.021).clamp(14., 26.)
        } else {
            10.
        };
        let a = frame.inset(pad);
        let side = if wide {
            (a.w * 0.20).clamp(154., 200.)
        } else {
            0.
        };
        let surface = r(a.x + side, a.y, a.w - side, a.h);
        self.canvas.alpha(surface, CARD_RADIUS, t.bg, 92);
        self.canvas.reflection(surface, CARD_RADIUS, t.dark);
        let inset = if wide {
            (surface.w * 0.069).min(86.)
        } else {
            12.
        };
        let dy = (surface.h * 0.066).clamp(8., 56.);
        let area = r(
            surface.x + inset,
            surface.y + dy,
            surface.w - inset * 2.,
            surface.h - dy * 2.,
        );
        if !self.personal_view(area, wide.then(|| r(a.x, a.y, side - 14., a.h)), t) {
            self.appearance(area, t);
        }
    }
    fn appearance(&mut self, a: Rect, t: Theme) {
        let cols = if a.w >= 660. && a.h >= 520. {
            4
        } else if a.w >= 465. {
            6
        } else if a.h > 460. {
            3
        } else {
            4
        };
        let rows = 12 / cols;
        let dx = a.w / cols as f32;
        let small = a.h < 375.;
        let top = if small { 36. } else { 78. };
        if !small {
            self.canvas.text(
                r(a.x, a.y + 42., a.w, 30.),
                tr!("테마", "Theme"),
                16.,
                t.ink,
                true,
            );
        }
        let toggles = !small || a.h >= top + rows as f32 * 40. + 100.;
        let reserved = if !small {
            153.
        } else if toggles {
            100.
        } else {
            46.
        };
        let dy = ((a.h - top - reserved) / rows as f32).clamp(29., 91.);
        for (i, (name, start, end, accent)) in PALETTES.into_iter().enumerate() {
            let cell = r(
                a.x + (i % cols) as f32 * dx,
                a.y + top + (i / cols) as f32 * dy,
                dx - 8.,
                dy - 3.,
            );
            let swatch = r(
                cell.x,
                cell.y,
                cell.w,
                if dy > 45. { dy - 25. } else { cell.h - 3. },
            );
            if self.palette == i || self.hot(Op::Palette(i)) {
                self.canvas.panel(
                    swatch.inset(-1.7),
                    12.,
                    if self.palette == i {
                        ACCENTS[self.accent]
                    } else {
                        t.muted
                    },
                );
            }
            self.canvas.enamel(swatch, 10., start, end);
            if dy > 45. {
                if self.palette == i && swatch.h >= 28. {
                    let x = swatch.right() - 15.;
                    let y = swatch.y + 14.;
                    self.canvas.circle(x, y, 9., 0x223149);
                    self.canvas.line(
                        &[(x - 4., y), (x - 1., y + 3.), (x + 4., y - 3.)],
                        1.7,
                        WHITE,
                    );
                }
                self.canvas.text(
                    r(cell.x, swatch.bottom() + 1., cell.w - 14., 20.),
                    name,
                    if cell.w > 82. { 11.5 } else { 10. },
                    t.ink,
                    self.palette == i,
                );
                self.canvas.panel(
                    r(cell.right() - 12., swatch.bottom() + 8., 12., 5.),
                    2.5,
                    ACCENTS[accent],
                );
            } else {
                self.canvas.center(
                    swatch,
                    name,
                    10.,
                    if matches!(i, 1 | 2 | 3 | 4 | 10) {
                        WHITE
                    } else {
                        0x18232a
                    },
                    false,
                );
            }
            self.add(Some(PREFS), cell, Op::Palette(i), name);
        }
        let y = a.y + top + rows as f32 * dy + 6.;
        let step = (a.w / 5.).min(47.);
        if !small {
            self.canvas.text(
                r(a.x, y, a.w, 30.),
                tr!("강조색", "Accent"),
                15.,
                t.ink,
                true,
            );
        }
        let sy = y + if small { 0. } else { 34. };
        if sy + 32. > a.bottom() {
            return;
        }
        for (i, color) in ACCENTS.into_iter().enumerate() {
            let b = r(a.x + i as f32 * step, sy, 34., 34.);
            self.canvas.panel(b, 10., color);
            if i == self.accent {
                self.canvas.line(
                    &[
                        (b.x + 9., sy + 17.),
                        (b.x + 15., sy + 23.),
                        (b.x + 25., sy + 10.),
                    ],
                    2.,
                    WHITE,
                );
            }
            self.add(
                Some(PREFS),
                b.inset(-3.),
                Op::Accent(i),
                [
                    tr!("빨강", "Red"),
                    tr!("노랑", "Yellow"),
                    tr!("초록", "Green"),
                    tr!("하늘색", "Blue"),
                    tr!("보라", "Purple"),
                ][i],
            );
        }
        if !toggles {
            return;
        }
        let width = (a.w / 2.).min(290.);
        for (i, (name, op, on)) in [
            (tr!("동작 효과", "Motion"), Op::Motion, self.wm.motion),
            (tr!("자동 배치", "Auto tile"), Op::Tile, self.wm.tiled),
        ]
        .into_iter()
        .enumerate()
        {
            let b = r(a.x + width * i as f32, sy + 50., width - 6., 42.);
            self.control_surface(b, op, Tone::Normal, t);
            self.canvas
                .text(r(b.x + 10., b.y, b.w - 54., b.h), name, 13., t.ink, false);
            self.canvas.toggle(b.right() - 26., b.y + 21., on, t);
            self.add(Some(PREFS), b, op, name);
        }
    }
}
