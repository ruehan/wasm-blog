//! The desktop uses eight columns, folded into two rows of four on portrait screens.
use super::*;
use design::WHITE;
use tiny_skia::Pixmap;
const SOFT: u32 = 0xd4d5f8;
const DAYS: [&str; 7] = ["일", "월", "화", "수", "목", "금", "토"];

#[derive(Clone, Copy)]
struct Layout {
    left: f32,
    top: f32,
    step: f32,
    fold: bool,
}
impl Layout {
    fn new(w: f32, h: f32) -> Self {
        let fold = w / h < 1.11;
        let rows = if fold { 6. } else { 3. };
        let cols = if fold { 4. } else { 8. };
        let step = if fold {
            (w / 4.26).min((h - 176.) / 6.)
        } else {
            (w / 10.94).min((h - 60.) / 5.5)
        }
        .min(165.);
        let top = if fold {
            (h - 65. - rows * step) * 0.76
        } else {
            (h - rows * step) * 0.58
        };
        Self {
            left: (w - (cols - 0.09) * step) * 0.5,
            top,
            step,
            fold,
        }
    }
    fn cell(self, col: usize, row: usize, w: f32, h: f32) -> Rect {
        let (x, y) = if self.fold {
            (col % 4, row + 3 * (col / 4))
        } else {
            (col, row)
        };
        r(
            self.left + x as f32 * self.step,
            self.top + y as f32 * self.step,
            (w - 0.09) * self.step,
            (h - 0.09) * self.step,
        )
    }
}
pub(super) fn days(year: i32, month: u8) -> i32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
pub(super) fn cover(c: &mut Canvas, image: &Pixmap, a: Rect, rad: f32) {
    let s = (a.w / image.width() as f32).max(a.h / image.height() as f32);
    let (w, h) = (image.width() as f32 * s, image.height() as f32 * s);
    c.picture(
        image,
        r(a.x + (a.w - w) * 0.5, a.y + (a.h - h) * 0.5, w, h),
        a,
        rad,
    );
}
fn tile(c: &mut Canvas, a: Rect, k: f32, top: u32, base: u32) {
    c.alpha(a.inset(-0.75 * k), 8. * k, WHITE, 17);
    if c.mono {
        c.enamel(a, 8. * k, 0x627cca, 0x2e4097);
    } else {
        c.enamel(a, 8. * k, top, base);
    }
    c.alpha(r(a.x + 7. * k, a.y, a.w - 14. * k, 0.8 * k), 0., WHITE, 18);
}
fn picture(post: &Post) -> Option<&Pixmap> {
    post.blocks.iter().find_map(|b| {
        if let Style::Image(pic) = &b.style {
            Some(pic)
        } else {
            None
        }
    })
}
impl Desktop {
    pub(super) fn icon_area(&self, id: usize) -> Rect {
        let grid = Layout::new(self.wm.w, self.wm.h);
        let (x, y) = [(2, 0), (4, 0), (4, 2)][id];
        let mut a = grid.cell(x, y, 1., 1.);
        if let Some((x, y)) = self.icons[id] {
            a.x = x.clamp(0., self.wm.w - a.w);
            a.y = y.clamp(0., self.wm.h - a.h - 52.);
        }
        a
    }
    pub(super) fn widgets(&mut self) {
        let (w, h) = (self.wm.w, self.wm.h);
        let g = Layout::new(w, h);
        let k = g.step / 96.;
        let (paper, ink, muted) = if self.dark {
            (0x1f204a, WHITE, SOFT)
        } else {
            (0xe1e5fb, 0x222950, 0x454f77)
        };
        let fs = (9.6 * k).max(8.5);
        let small = (8.4 * k).max(8.);
        self.canvas.day = self.calendar.2;
        let clock = (g.top * 0.21).clamp(26., 68.);
        let top = g.top * if g.fold { 0.35 } else { 0.43 };
        self.canvas.center(
            r(0., top - clock * 0.70, w, clock * 1.4),
            &self.time,
            clock,
            if self.dark { 0x686de1 } else { 0x374aa1 },
            false,
        );
        let sw = (132. * k).max(120.);
        let sh = (22. * k).max(22.);
        let search = r((w - sw) / 2., g.top * 0.74 - sh * 0.5, sw, sh);
        self.canvas.alpha(
            search,
            sh * 0.5,
            if self.dark { 0x050723 } else { 0x344789 },
            if self.hot(Op::Search) { 175 } else { 111 },
        );
        self.magnifier(search.x + sh * 0.63, search.y + sh * 0.5, 0xb3b6dc);
        self.canvas.text(
            r(search.x + sh * 1.2, search.y, sw - sh * 1.3, sh),
            "앱 및 문서 검색",
            fs,
            SOFT,
            false,
        );
        self.add(None, search, Op::Search, "앱 및 문서 검색");

        let a = g.cell(0, 0, 2., 1.);
        self.add(None, a, Op::Calendar, "달력");
        let (year, month, day, weekday) = self.calendar;
        let c = &mut self.canvas;
        tile(c, a, k, 0x2863d9, 0x6220ee);
        let side = 59. * k;
        c.alpha(
            r(a.x + side, a.y, a.w - side, a.h),
            8. * k,
            paper,
            if self.dark { 166 } else { 239 },
        );
        c.center(
            r(a.x, a.y + 7. * k, side, 17. * k),
            &format!("{month}월"),
            fs,
            WHITE,
            true,
        );
        c.center(
            r(a.x, a.y + 21. * k, side, 39. * k),
            &day.to_string(),
            30. * k,
            WHITE,
            true,
        );
        c.center(
            r(a.x, a.y + 59. * k, side, 19. * k),
            &format!("{}요일", DAYS[weekday]),
            small,
            SOFT,
            false,
        );
        let cell = (a.w - side - 8. * k) / 5.;
        for j in 0..5 {
            let d = (day as i32 + j - 2 - 1).rem_euclid(if day < 3 {
                days(year, if month == 1 { 12 } else { month - 1 })
            } else {
                days(year, month)
            }) + 1;
            let x = a.x + side + 4. * k + j as f32 * cell;
            c.center(
                r(x, a.y + 12. * k, cell, 16. * k),
                DAYS[(weekday + j as usize + 5) % 7],
                small,
                muted,
                false,
            );
            if j == 2 {
                c.circle(
                    x + cell * 0.5,
                    a.y + 43. * k,
                    10.5 * k,
                    if self.dark { 0xe27716 } else { 0xffc563 },
                );
            }
            c.center(
                r(x, a.y + 32. * k, cell, 22. * k),
                &d.to_string(),
                fs,
                ink,
                true,
            );
        }
        c.center(
            r(a.x + side, a.y + 59. * k, a.w - side, 18. * k),
            &format!("{year}   /   {month:02}   /   {day:02}"),
            small,
            muted,
            false,
        );

        let a = g.cell(0, 1, 2., 1.);
        self.add(
            None,
            r(a.x, a.y, a.w, a.h * 0.64),
            Op::Documents,
            "모든 문서 열기",
        );
        self.add(
            None,
            r(a.x, a.y + a.h * 0.64, a.w, a.h * 0.36),
            Op::Home,
            "폴더 목록",
        );
        let c = &mut self.canvas;
        tile(c, a, k, 0x324ebe, 0x5422e1);
        c.text(
            r(a.x + 9. * k, a.y, a.w - 10. * k, 22. * k),
            "라이브러리",
            fs,
            WHITE,
            true,
        );
        c.alpha(
            r(a.x, a.y + 22. * k, a.w, a.h - 22. * k),
            7. * k,
            paper,
            if self.dark { 163 } else { 239 },
        );
        for (j, (name, count, icon)) in [
            ("문서", self.posts.len(), 1),
            ("폴더", self.folders.len() - 1, 6),
        ]
        .into_iter()
        .enumerate()
        {
            let y = a.y + (26. + 28. * j as f32) * k;
            c.icon(icon, a.x + 19. * k, y + 13. * k, 19. * k);
            c.text(r(a.x + 36. * k, y, a.w * 0.5, 26. * k), name, fs, ink, true);
            c.center(
                r(a.right() - 36. * k, y, 33. * k, 26. * k),
                &count.to_string(),
                fs,
                muted,
                true,
            );
        }
        for (idx, (op, name)) in [
            (Op::Focus, "집중 타이머"),
            (Op::Tile, "자동 배치"),
            (Op::Dark, "테마 변경"),
            (Op::Wallpaper, "배경 변경"),
        ]
        .into_iter()
        .enumerate()
        {
            let mut b = g.cell(idx % 2, 2, 1., 0.5);
            b.y += (idx / 2) as f32 * g.step * 0.5;
            self.add(None, b, op, name);
            let bright = match idx {
                0 => self.focus_start.is_none(),
                1 => !self.wm.tiled,
                2 => !self.dark,
                _ => true,
            };
            let c = &mut self.canvas;
            tile(
                c,
                b,
                k,
                if bright { 0x366be6 } else { 0x3e3e68 },
                if bright { 0x6420df } else { 0x282952 },
            );
            let title = if let (Op::Focus, Some(start)) = (op, self.focus_start) {
                format!("{}분 남음", 25 - (self.minutes + 1440 - start) % 1440)
            } else {
                name.to_string()
            };
            let x = b.x + b.w * 0.5;
            let y = b.y + 12. * k;
            let p = |dx: f32, dy: f32| (x + dx * k, y + dy * k);
            match idx {
                0 => {
                    let ring: Vec<_> = (0..=24)
                        .map(|j| {
                            let a = j as f32 * std::f32::consts::TAU / 24.;
                            p(5. * a.cos(), 5. * a.sin())
                        })
                        .collect();
                    c.line(&ring, k, WHITE);
                    c.line(&[p(0., 0.), p(2., -2.)], k, WHITE);
                    c.line(&[p(-1.5, -7.), p(1.5, -7.)], k, WHITE);
                }
                1 => {
                    c.line(
                        &[p(-6., -5.), p(6., -5.), p(6., 5.), p(-6., 5.), p(-6., -5.)],
                        k,
                        WHITE,
                    );
                    c.line(&[p(-1., -5.), p(-1., 5.)], k, WHITE);
                }
                2 => {
                    c.circle(x, y, 3. * k, WHITE);
                    for j in 0..8 {
                        let a = j as f32 * std::f32::consts::FRAC_PI_4;
                        c.line(
                            &[
                                p(5. * a.cos(), 5. * a.sin()),
                                p(6.5 * a.cos(), 6.5 * a.sin()),
                            ],
                            k,
                            WHITE,
                        );
                    }
                }
                _ => {
                    c.line(
                        &[p(-6., -5.), p(6., -5.), p(6., 5.), p(-6., 5.), p(-6., -5.)],
                        k,
                        WHITE,
                    );
                    c.line(
                        &[p(-6., 4.), p(-1., -1.), p(2., 2.), p(4., 0.), p(6., 2.)],
                        k,
                        WHITE,
                    );
                    c.circle(x + 2. * k, y - 2. * k, k, WHITE);
                }
            }
            c.center(
                r(b.x, b.y + 19. * k, b.w, 18. * k),
                &title,
                small,
                WHITE,
                false,
            );
        }

        let a = g.cell(2, 1, 2., 2.);
        tile(&mut self.canvas, a, k, 0x3057c6, 0x5821d8);
        self.canvas.text(
            r(a.x + 9. * k, a.y, a.w - 20. * k, 23. * k),
            "최근 글",
            fs,
            WHITE,
            true,
        );
        self.canvas.enamel(
            r(a.x, a.y + 22. * k, a.w, a.h - 22. * k),
            7. * k,
            if self.dark { 0x43417a } else { 0xd2daf8 },
            if self.dark { 0x262548 } else { paper },
        );
        if self.posts.is_empty() {
            self.canvas.center(a, "문서가 없습니다", fs, muted, false);
        }
        for i in 0..self.posts.len().min(3) {
            let row = r(
                a.x + 5. * k,
                a.y + (26. + 52. * i as f32) * k,
                a.w - 10. * k,
                51. * k,
            );
            self.add(None, row, Op::Result(i), "최근 글");
            let hot = self.hot(Op::Result(i));
            let post = &self.posts[i];
            let c = &mut self.canvas;
            if hot {
                c.alpha(row, 6. * k, ink, 30);
            }
            let pic = r(row.x + 3. * k, row.y + 4. * k, 43. * k, 43. * k);
            if let Some(img) = picture(post) {
                cover(c, img, pic, 5. * k);
            } else {
                c.icon(1, pic.x + pic.w * 0.5, pic.y + pic.h * 0.5, 34. * k);
            }
            let tx = row.x + 53. * k;
            let tw = row.w - 56. * k;
            c.text(
                r(tx, row.y + 3. * k, tw, 15. * k),
                &post.meta,
                small * 0.92,
                muted,
                false,
            );
            c.text(
                r(tx, row.y + 17. * k, tw, 16. * k),
                &post.title,
                fs,
                ink,
                true,
            );
            if let Some(block) = post
                .blocks
                .iter()
                .find(|b| matches!(b.style, Style::Paragraph))
            {
                let mut line = block.text.chars().take(13).collect::<String>();
                if block.text.chars().count() > 13 {
                    line.push('…');
                }
                c.text(
                    r(tx, row.y + 32. * k, tw, 15. * k),
                    &line,
                    small,
                    muted,
                    false,
                );
            }
        }
        let a = g.cell(6, 0, 2., 1.);
        let c = &mut self.canvas;
        tile(c, a, k, 0x315adf, 0x6921e8);
        c.alpha(
            r(a.x + side, a.y, a.w - side, a.h),
            8. * k,
            paper,
            if self.dark { 185 } else { 239 },
        );
        c.center(
            r(a.x, a.y + 7. * k, side, 16. * k),
            "책갈피",
            fs,
            WHITE,
            true,
        );
        c.center(
            r(a.x, a.y + 24. * k, side, 24. * k),
            &self.marks.iter().filter(|&&m| m).count().to_string(),
            20. * k,
            WHITE,
            false,
        );
        c.circle(a.x + side * 0.5, a.y + 68. * k, 9. * k, 0xa492ff);
        c.center(
            r(a.x, a.y + 57. * k, side, 22. * k),
            "›",
            17. * k,
            0x222467,
            true,
        );
        self.add(None, r(a.x, a.y, side, a.h), Op::Saved, "저장한 문서 열기");
        for i in 0..self.posts.len().min(3) {
            let row = r(
                a.x + side + 3. * k,
                a.y + (5. + i as f32 * 26.) * k,
                a.w - side - 6. * k,
                25. * k,
            );
            self.add(None, row, Op::Save(i), "책갈피");
            let c = &mut self.canvas;
            let cx = row.x + 10. * k;
            let cy = row.y + row.h * 0.5;
            c.circle(
                cx,
                cy,
                5. * k,
                if self.marks[i] {
                    0x53dfc8
                } else if self.dark {
                    0x404476
                } else {
                    0xadb5d8
                },
            );
            if self.marks[i] {
                c.circle(cx, cy, 2. * k, 0x204171);
            }
            c.text(
                r(row.x + 20. * k, row.y, row.w - 22. * k, row.h),
                &self.posts[i].title,
                small,
                ink,
                false,
            );
        }
        if self.posts.is_empty() {
            self.canvas.center(
                r(a.x + side, a.y, a.w - side, a.h),
                "저장할 문서 없음",
                small,
                muted,
                false,
            );
        }
        for (j, (title, n)) in [("알프스", 1), ("등대", 3)].into_iter().enumerate() {
            let b = g.cell(6 + j, 1, 1., 1.);
            self.add(None, b, Op::WallpaperChoice(n), title);
            let c = &mut self.canvas;
            cover(c, &self.photos[j], b, 8. * k);
            c.alpha(b, 8. * k, 0x110e34, 60);
            c.text(
                r(b.x + 9. * k, b.bottom() - 25. * k, b.w - 13. * k, 20. * k),
                title,
                fs,
                WHITE,
                true,
            );
        }
        let a = g.cell(5, 2, 2., 1.);
        tile(&mut self.canvas, a, k, 0x6d386e, 0xbd4f79);
        let cover_area = r(a.x, a.y, a.h, a.h);
        if let Some(post) = self.posts.get(self.preview) {
            let img = picture(post).unwrap_or(&self.photos[2]);
            cover(&mut self.canvas, img, cover_area, 8. * k);
            self.canvas.text(
                r(
                    a.x + a.h + 6. * k,
                    a.y + 19. * k,
                    a.w - a.h - 9. * k,
                    20. * k,
                ),
                &post.title,
                small,
                WHITE,
                true,
            );
        }
        let tx = a.x + a.h + 6. * k;
        let tw = a.right() - tx - 6. * k;
        self.canvas.text(
            r(tx, a.y + 5. * k, tw, 15. * k),
            "문서 미리보기",
            small,
            SOFT,
            false,
        );
        self.canvas
            .alpha(r(tx, a.y + 46. * k, tw, 3. * k), 2., WHITE, 73);
        self.canvas.panel(
            r(
                tx,
                a.y + 46. * k,
                tw * (self.preview + 1) as f32 / self.posts.len().max(1) as f32,
                3. * k,
            ),
            2.,
            0x89acff,
        );
        self.add(None, cover_area, Op::Resume, "미리보기 열기");
        for (j, (op, title)) in [
            (Op::Preview(-1), "‹"),
            (Op::Resume, "열기"),
            (Op::Preview(1), "›"),
        ]
        .into_iter()
        .enumerate()
        {
            let b = r(
                tx + j as f32 * tw / 3.,
                a.y + 57. * k,
                tw / 3. - 1.,
                21. * k,
            );
            self.canvas.alpha(b, 4. * k, WHITE, 77);
            self.canvas.center(
                b,
                title,
                if j == 1 { small } else { fs * 1.45 },
                WHITE,
                true,
            );
            self.add(
                None,
                b,
                op,
                ["이전 미리보기", "문서 열기", "다음 미리보기"][j],
            );
        }
        let a = g.cell(7, 2, 1., 1.);
        tile(&mut self.canvas, a, k, 0x414294, 0x4e3886);
        for (j, id) in [4, 3, 10, 1].into_iter().enumerate() {
            self.canvas.icon(
                id,
                a.x + (25. + 37. * (j % 2) as f32) * k,
                a.y + (25. + 37. * (j / 2) as f32) * k,
                26. * k,
            );
        }
        self.add(None, a, Op::Menu(1), "모든 앱");
        for (i, (op, name, icon)) in [
            (Op::DeskIcon(0), "홈 폴더", 0),
            (Op::Calendar, "캘린더", 12),
            (Op::DeskIcon(1), "문서 뷰어", 1),
            (Op::Saved, "책갈피", 11),
            (Op::Launch(PREFS), "설정", 4),
            (Op::Launch(MONITOR), "작업 관리자", 3),
            (Op::DeskIcon(2), "터미널", 2),
        ]
        .into_iter()
        .enumerate()
        {
            let b = if let Op::DeskIcon(id) = op {
                self.icon_area(id)
            } else {
                let (x, y) = [(2, 0), (3, 0), (4, 0), (5, 0), (4, 1), (5, 1), (4, 2)][i];
                g.cell(x, y, 1., 1.)
            };
            let hot = self.hot(op);
            self.add(None, b, op, name);
            let cx = b.x + b.w * 0.5;
            self.canvas
                .icon(icon, cx, b.y + 34. * k, if hot { 43. * k } else { 37. * k });
            self.canvas.center(
                r(b.x, b.y + 55. * k, b.w, 20. * k),
                name,
                fs,
                if !self.dark && self.wallpaper == 0 {
                    0x1a235a
                } else {
                    WHITE
                },
                false,
            );
        }
        let dots_y = (g.top + g.step * 3. + h - 46.) * 0.5;
        for i in 0..3 {
            let cx = w * 0.5 + (i as f32 - 1.) * 22.;
            let y = if g.fold {
                (g.top + g.step * 6. + h - 44.) * 0.5
            } else {
                dots_y
            };
            let active = self.wm.space == i;
            let width = if active { 18. } else { 8. };
            self.canvas.alpha(
                r(cx - width * 0.5, y - 4., width, 8.),
                4.,
                WHITE,
                if active { 212 } else { 90 },
            );
            self.add(
                None,
                r(cx - 11., y - 12., 22., 24.),
                Op::Space(i),
                ["작업 공간 1", "작업 공간 2", "작업 공간 3"][i],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_lengths() {
        assert_eq!(days(2024, 2), 29);
        assert_eq!(days(2100, 2), 28);
        assert_eq!(days(2026, 12), 31);
        assert_eq!(days(2026, 11), 30);
    }
    #[test]
    fn grid_fits_both_orientations() {
        for (w, h) in [
            (300., 440.),
            (375., 667.),
            (723., 1302.),
            (1366., 768.),
            (1920., 1080.),
        ] {
            let g = Layout::new(w, h);
            let mut cells: Vec<Rect> = vec![];
            for col in 0..8 {
                for row in 0..3 {
                    let b = g.cell(col, row, 1., 1.);
                    assert!(b.x >= 0. && b.right() <= w && b.y >= 58. && b.bottom() < h - 45.);
                    assert!(cells.iter().all(|a| !a.has(b.x, b.y)));
                    cells.push(b);
                }
            }
        }
    }
}
