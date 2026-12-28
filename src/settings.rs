use super::*;
use design::*;

impl Desktop {
    pub(super) fn settings_window(&mut self, id: usize, frame: Rect, t: Theme) {
        let wide = frame.w >= 645. && frame.h >= 480.;
        let pad = if wide {
            (frame.w * 0.021).clamp(14., 26.)
        } else {
            10.
        };
        let a = frame.inset(pad);
        let side = if wide {
            (a.w * 0.165).clamp(155., 200.)
        } else {
            0.
        };
        if wide {
            let search = r(a.x, a.y, side - 13., 37.);
            self.canvas.alpha(search, 10., t.bg, 116);
            self.magnifier(a.x + 19., a.y + 18., t.ink);
            self.canvas.text(
                r(a.x + 37., a.y, side - 53., 37.),
                "검색",
                13.,
                t.muted,
                false,
            );
            self.add(Some(id), search, Op::Search, "설정에서 검색");
            let step = ((a.h - 52.) / 10.).min(46.);
            for (i, (name, op, icon)) in [
                ("시스템", Op::None, 0),
                ("프로세스", Op::Launch(MONITOR), 3),
                ("터미널", Op::Launch(TERM), 2),
                ("개인 설정", Op::None, 0),
                ("모양", Op::Launch(PREFS), 4),
                ("바탕화면 보기", Op::Desktop, 7),
                ("빠른 설정", Op::Menu(2), 8),
                ("라이브러리", Op::None, 0),
                ("파일", Op::Launch(FILES), 0),
                ("책갈피", Op::Saved, 11),
            ]
            .into_iter()
            .enumerate()
            {
                let b = r(a.x, a.y + 50. + i as f32 * step, side - 13., step);
                if op == Op::None {
                    if i > 0 {
                        self.canvas.alpha(r(b.x, b.y, b.w, 1.), 0., t.ink, 20);
                    }
                    self.canvas.text(
                        r(b.x + 12., b.y + 4., b.w - 25., step - 4.),
                        name,
                        14.,
                        t.ink,
                        true,
                    );
                    continue;
                }
                if op == Op::Launch(id) || self.hot(op) {
                    let selected = op == Op::Launch(id);
                    self.canvas
                        .alpha(b.inset(1.), 10., t.bg, if selected { 190 } else { 100 });
                    if selected {
                        self.canvas.panel(
                            r(b.x + 3., b.y + step * 0.28, 3., step * 0.44),
                            1.5,
                            t.accent,
                        );
                    }
                }
                let x = b.x + 21.;
                let y = b.y + step / 2.;
                let c = &mut self.canvas;
                let outline = |points: &[(f32, f32)]| {
                    points
                        .iter()
                        .map(|(u, v)| (x + u, y + v))
                        .collect::<Vec<_>>()
                };
                let line = |c: &mut Canvas, p: &[(f32, f32)]| c.line(&outline(p), 1.45, t.ink);
                match icon {
                    11 => line(
                        c,
                        &[
                            (-5., 7.),
                            (-5., -7.),
                            (5., -7.),
                            (5., 7.),
                            (0., 3.),
                            (-5., 7.),
                        ],
                    ),
                    0 => line(
                        c,
                        &[
                            (-8., 6.),
                            (-8., -6.),
                            (-2., -6.),
                            (0., -3.),
                            (8., -3.),
                            (8., 6.),
                            (-8., 6.),
                        ],
                    ),
                    2 => {
                        line(c, &[(-6., -5.), (-1., 0.), (-6., 5.)]);
                        line(c, &[(1., 5.), (7., 5.)]);
                    }
                    4 => {
                        line(
                            c,
                            &[
                                (-7., 7.),
                                (-5., 1.),
                                (5., -8.),
                                (8., -5.),
                                (-2., 5.),
                                (-7., 7.),
                            ],
                        );
                        line(c, &[(-5., 1.), (-2., 5.)]);
                    }
                    8 => {
                        for dy in [-4., 4.] {
                            line(c, &[(-7., dy), (7., dy)]);
                            c.circle(x + dy * 0.6, y + dy, 2.6, t.ink);
                        }
                    }
                    _ => {
                        line(c, &[(-8., 5.), (-8., -6.), (8., -6.), (8., 5.), (-8., 5.)]);
                        if icon == 3 {
                            line(c, &[(-8., -2.), (8., -2.)]);
                        } else {
                            line(c, &[(-4., 8.), (4., 8.)]);
                        }
                    }
                }
                c.text(
                    r(x + 17., b.y, b.w - 39., step),
                    name,
                    13.,
                    t.ink,
                    op == Op::Launch(id),
                );
                self.add(Some(id), b, op, name);
            }
        }
        let surface = r(a.x + side, a.y, a.w - side, a.h);
        self.canvas.alpha(surface, 16., t.bg, 92);
        self.canvas.reflection(surface, 16., self.dark);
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
        self.canvas.text(
            r(area.x, area.y, area.w, 33.),
            if id == PREFS {
                "모양"
            } else {
                "프로세스"
            },
            22.,
            t.ink,
            true,
        );
        if id == PREFS {
            self.appearance(area, t);
        } else {
            self.process_table(area, t);
        }
    }
    fn appearance(&mut self, a: Rect, t: Theme) {
        let cols = if a.w >= 465. {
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
            self.canvas
                .text(r(a.x, a.y + 42., a.w, 30.), "테마", 16., t.ink, true);
        }
        let dy = ((a.h - top - if small { 46. } else { 153. }) / rows as f32).clamp(29., 91.);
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
        if a.w >= 535. && a.bottom() - y > 259. {
            self.customize(r(a.x, y + 14., a.w, a.bottom() - y - 14.), t);
            return;
        }
        let step = (a.w / 5.).min(47.);
        if !small {
            self.canvas
                .text(r(a.x, y, a.w, 30.), "강조색", 15., t.ink, true);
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
                ["빨강", "노랑", "초록", "하늘색", "보라"][i],
            );
        }
        if small {
            return;
        }
        if a.w > 420. {
            let x = a.x + step * 5. + 22.;
            self.canvas
                .text(r(x, y, a.right() - x, 30.), "배경화면", 15., t.ink, true);
            let width = (a.right() - x) / 3.;
            for (i, n) in [1, 3, 2].into_iter().enumerate() {
                let b = r(x + i as f32 * width, sy, width - 6., 35.);
                if !self.explorer.custom_wallpaper() && self.wallpaper == n {
                    self.canvas.panel(b.inset(-2.), 9., t.accent);
                }
                widgets::cover(&mut self.canvas, &self.photos[i], b, 7.);
                self.add(Some(PREFS), b, Op::WallpaperChoice(n), wallpaper::NAMES[n]);
            }
        }
        let width = a.w / if a.w > 420. { 3. } else { 2. };
        for (i, (name, op, on)) in [
            ("동작 효과", Op::Motion, self.wm.motion),
            ("자동 배치", Op::Tile, self.wm.tiled),
            ("배경 변경", Op::Wallpaper, false),
        ]
        .into_iter()
        .enumerate()
        {
            if i == 2 && a.w <= 420. {
                break;
            }
            let b = r(a.x + width * i as f32, sy + 50., width - 6., 40.);
            self.canvas.alpha(b, 9., t.bg, 141);
            self.canvas
                .text(r(b.x + 9., b.y, b.w - 53., b.h), name, 12., t.ink, false);
            if i != 2 {
                self.canvas.toggle(b.right() - 25., b.y + 20., on);
            } else {
                self.canvas
                    .center(r(b.right() - 38., b.y, 33., b.h), "›", 19., t.ink, false);
            }
            self.add(Some(PREFS), b, op, name);
        }
    }
    fn customize(&mut self, a: Rect, t: Theme) {
        self.canvas
            .text(r(a.x, a.y, a.w, 32.), "사용자 설정", 17., t.ink, true);
        let left = a.x + a.w * 0.19;
        let right = a.x + a.w * 0.64;
        let y = a.y + 46.;
        for (x, name) in [(a.x, "모드"), (left, "배경화면"), (right, "기타")] {
            if x != a.x {
                self.canvas.alpha(r(x - 15., y, 1., 186.), 0., t.ink, 31);
            }
            self.canvas.text(r(x, y, 95., 24.), name, 14., t.ink, true);
        }
        for (i, (name, col)) in [("밝게", WHITE), ("어둡게", 0x484848), ("블랙", 0x101010)]
            .into_iter()
            .enumerate()
        {
            let b = r(a.x, y + 33. + i as f32 * 54., a.w * 0.19 - 30., 32.);
            self.canvas.panel(b, 9., col);
            if i == self.palette {
                self.canvas.line(
                    &[
                        (b.x + b.w / 2. - 6., b.y + 16.),
                        (b.x + b.w / 2. - 2., b.y + 21.),
                        (b.x + b.w / 2. + 6., b.y + 11.),
                    ],
                    2.,
                    ACCENTS[self.accent],
                );
            }
            self.canvas
                .center(r(b.x, b.bottom(), b.w, 19.), name, 11., t.ink, false);
            self.add(Some(PREFS), r(b.x, b.y, b.w, 51.), Op::Palette(i), name);
        }
        let width = right - left - 32.;
        for (i, n) in [1, 3, 2].into_iter().enumerate() {
            let b = r(left + width / 3. * i as f32, y + 32., width / 3. - 6., 52.);
            if !self.explorer.custom_wallpaper() && self.wallpaper == n {
                self.canvas.panel(b.inset(-2.), 10., t.accent);
            }
            widgets::cover(&mut self.canvas, &self.photos[i], b, 8.);
            self.add(Some(PREFS), b, Op::WallpaperChoice(n), wallpaper::NAMES[n]);
        }
        self.canvas
            .text(r(left, y + 98., width, 25.), "강조색", 14., t.ink, true);
        let dx = (width / 5.).min(52.);
        for (i, color) in ACCENTS.into_iter().enumerate() {
            let b = r(left + i as f32 * dx, y + 132., dx - 7., 39.);
            self.canvas.panel(b, 11., color);
            if self.accent == i {
                let x = b.x + b.w / 2.;
                self.canvas.line(
                    &[
                        (x - 6., b.y + 20.),
                        (x - 2., b.y + 25.),
                        (x + 7., b.y + 14.),
                    ],
                    2.,
                    WHITE,
                );
            }
            self.add(
                Some(PREFS),
                b.inset(-3.),
                Op::Accent(i),
                ["빨강", "노랑", "초록", "하늘색", "보라"][i],
            );
        }
        for (i, (name, op, on)) in [
            ("동작 효과", Op::Motion, self.wm.motion),
            ("자동 배치", Op::Tile, self.wm.tiled),
            ("배경 변경", Op::Wallpaper, false),
        ]
        .into_iter()
        .enumerate()
        {
            let b = r(right, y + 32. + i as f32 * 50., a.right() - right, 40.);
            self.canvas.alpha(b, 10., t.bg, 164);
            self.canvas
                .text(r(b.x + 12., b.y, b.w - 63., b.h), name, 13., t.ink, false);
            if i == 2 {
                self.canvas.center(
                    r(b.right() - 61., b.y, 58., b.h),
                    wallpaper::NAMES[self.wallpaper],
                    12.,
                    t.accent,
                    false,
                );
            } else {
                self.canvas.toggle(b.right() - 30., b.y + 20., on);
            }
            self.add(Some(PREFS), b, op, name);
        }
    }
    fn process_table(&mut self, a: Rect, t: Theme) {
        let wide = a.w > 480.;
        let step = ((a.h - 66.) / N as f32).min(64.);
        let row_width = a.w - 38.;
        for i in 0..=N {
            let header = i == 0;
            let idx = i.saturating_sub(1);
            let info = self.kernel.info(idx);
            let y = a.y + 35. + if header { 0. } else { 30. + idx as f32 * step };
            let h = if header { 30. } else { step };
            let mut values = [
                "앱".to_owned(),
                "PID".into(),
                "메모리".into(),
                "이벤트".into(),
            ];
            if !header {
                values[0] = APPS[idx].into();
                if let Some((pid, bytes, events)) = info {
                    values[1] = pid.to_string();
                    values[2] = format!("{} KiB", bytes / 1024);
                    values[3] = events.to_string();
                } else {
                    values[1] = if self.kernel.failed[idx] {
                        "오류"
                    } else {
                        "종료됨"
                    }
                    .into();
                    values[2].clear();
                    values[3].clear();
                }
                self.canvas.icon(idx, a.x + 11., y + h / 2., 20.);
                let b = r(a.right() - 36., y, 36., h);
                if self.hot(Op::Process(idx)) {
                    self.canvas.alpha(b, 8., t.selected, 200);
                }
                self.canvas
                    .center(b, if info.is_some() { "×" } else { "+" }, 19., t.ink, false);
                self.add(Some(MONITOR), b, Op::Process(idx), "프로세스");
            }
            for (j, value) in values.iter().enumerate() {
                if !wide && (j == 1 || j == 3) {
                    continue;
                }
                let start = if wide {
                    [0., 0.38, 0.55, 0.81][j]
                } else if j == 0 {
                    0.
                } else {
                    0.61
                };
                let pad = if j == 0 && !header { 27. } else { 0. };
                self.canvas.text(
                    r(
                        a.x + row_width * start + pad,
                        y,
                        row_width * (1. - start) - pad,
                        h,
                    ),
                    value,
                    12.,
                    t.ink,
                    header,
                );
            }
            self.canvas
                .alpha(r(a.x, y + h - 1., a.w, 1.), 0., t.ink, 22);
        }
    }
}
