use super::*;
use design::*;

impl Desktop {
    pub(super) fn magnifier(&mut self, x: f32, y: f32, ink: u32) {
        let path: Vec<_> = (0..=24)
            .map(|i| {
                let angle = i as f32 * std::f32::consts::TAU / 24.;
                (x - 1.5 + 6. * angle.cos(), y - 1.5 + 6. * angle.sin())
            })
            .collect();
        self.canvas.line(&path, 1.65, ink);
        self.canvas
            .line(&[(x + 3., y + 3.), (x + 7., y + 7.)], 1.8, ink);
    }
    fn launcher(&mut self, t: Theme) {
        let width = (self.wm.w - 24.).min(456.);
        let height = (self.wm.h - 100.).min(390.);
        let a = r(
            (self.wm.w - width) * 0.5,
            self.wm.h - height - 82.,
            width,
            height,
        );
        let x = a.x;
        let content = width;
        self.frosted(a, DOCK_RADIUS);
        let search = r(x + 10., a.bottom() - 45., content - 20., 35.);
        self.canvas.alpha(search, 10., t.bg, 186);
        self.magnifier(search.x + 18., search.y + 18., t.muted);
        self.canvas.text(
            r(search.x + 37., search.y, search.w - 44., 36.),
            if self.query.is_empty() {
                "앱 및 문서 검색"
            } else {
                &self.query
            },
            14.,
            t.muted,
            false,
        );
        if self.query.is_empty() {
            self.canvas.text(
                r(x + 22., a.y + 9., content - 42., 27.),
                "모든 앱",
                13.,
                t.ink,
                true,
            );
            let slot = (content - 22.) / 3.;
            for (idx, &name) in APPS.iter().enumerate() {
                let op = Op::Launch(idx);
                let area = r(
                    x + 11. + slot * (idx % 3) as f32,
                    a.y + 39. + (idx / 3) as f32 * 87.,
                    slot,
                    84.,
                );
                if self.hot(op) {
                    self.canvas.alpha(area, 11., t.bg, 152);
                }
                self.canvas
                    .icon(idx, area.x + slot * 0.5, area.y + 29., 44.);
                self.canvas
                    .center(r(area.x, area.y + 55., slot, 25.), name, 13., t.ink, false);
                self.add(None, area, op, name);
            }
            let recent_y = a.y + 217.;
            if height > 330. && !self.posts.is_empty() {
                self.canvas
                    .alpha(r(x + 18., recent_y - 7., content - 36., 1.), 0., t.ink, 26);
                self.canvas.text(
                    r(x + 21., recent_y, 150., 27.),
                    "최근 문서",
                    13.,
                    t.ink,
                    true,
                );
                for i in 0..self.posts.len().min(3) {
                    let cell = r(x + 10. + slot * i as f32, recent_y + 29., slot, 78.);
                    if self.hot(Op::Result(i)) {
                        self.canvas.alpha(cell, 10., t.bg, 145);
                    }
                    self.canvas.icon(1, cell.x + slot * 0.5, cell.y + 22., 34.);
                    self.canvas.center(
                        r(cell.x, cell.y + 44., slot, 24.),
                        self.posts[i].path.rsplit('/').next().unwrap(),
                        12.,
                        t.ink,
                        false,
                    );
                    self.add(None, cell, Op::Result(i), "문서 열기");
                }
            }
        } else {
            let matches = self.matches();
            if matches.is_empty() {
                self.canvas.center(
                    r(x, a.y + 10., content, 50.),
                    "검색 결과 없음",
                    14.,
                    t.muted,
                    false,
                );
            }
            for (idx, op) in matches
                .into_iter()
                .take(((height - 70.) / 43.) as usize)
                .enumerate()
            {
                let row = r(x + 15., a.y + 10. + idx as f32 * 43., content - 30., 41.);
                if self.hot(op) || idx == 0 {
                    self.canvas.alpha(row, 9., t.bg, 162);
                }
                let (icon, label) = match op {
                    Op::Launch(id) => (id, APPS[id]),
                    Op::Result(id) => (1, self.posts[id].title.as_str()),
                    _ => continue,
                };
                self.canvas.icon(icon, row.x + 23., row.y + 20., 29.);
                self.canvas.text(
                    r(row.x + 49., row.y, row.w - 58., row.h),
                    label,
                    14.,
                    t.ink,
                    false,
                );
                self.add(
                    None,
                    row,
                    op,
                    if let Op::Launch(id) = op {
                        APPS[id]
                    } else {
                        "문서 열기"
                    },
                );
            }
        }
    }
    pub(super) fn shell(&mut self, t: Theme) {
        let (w, h) = (self.wm.w, self.wm.h);
        if self.menu != 0 {
            self.hits.clear();
            self.add(None, r(0., 0., w, h), Op::None, "");
        }
        let open = matches!(self.menu, 5 | 6);
        if self.motion.panel > 0. && (open || self.menu == 0) {
            let phase = self.motion.panel;
            let start = self.hits.len();
            if phase < 1. {
                self.canvas.begin_layer();
            }
            self.dashboard(t);
            if phase < 1. {
                let ease = phase * phase * (3. - 2. * phase);
                let scale = 0.92 + 0.08 * ease;
                let dx = (1. - scale) * w * 0.5;
                let dy = (1. - scale) * (h - 76.) + 32. * (1. - ease);
                self.canvas.composite(scale, dx, dy, ease);
                if open {
                    for hit in &mut self.hits[start..] {
                        let a = hit.area;
                        hit.area = r(dx + a.x * scale, dy + a.y * scale, a.w * scale, a.h * scale);
                    }
                } else {
                    self.hits.truncate(start);
                }
            }
        }
        self.dock(t);
        if self.menu == 0 || open {
            return;
        }
        if self.menu == 1 {
            self.launcher(t);
            return;
        }
        if self.menu == 4 {
            let a = r((w - 286.) / 2., (h - 284.) / 2., 286., 284.);
            self.frosted(a, 18.);
            let (year, month, day, weekday) = self.calendar;
            self.canvas.center(
                r(a.x, a.y + 7., a.w, 43.),
                &format!("{year}년 {month}월"),
                17.,
                t.ink,
                true,
            );
            let start = (weekday + 7 - (day as usize - 1) % 7) % 7;
            for (i, name) in ["일", "월", "화", "수", "목", "금", "토"]
                .iter()
                .enumerate()
            {
                self.canvas.center(
                    r(a.x + 17. + 36. * i as f32, a.y + 51., 36., 22.),
                    name,
                    12.,
                    t.muted,
                    true,
                );
            }
            for d in 1..=crate::widgets::days(year, month) {
                let pos = start + d as usize - 1;
                let b = r(
                    a.x + 17. + (pos % 7) as f32 * 36.,
                    a.y + 77. + (pos / 7) as f32 * 32.,
                    36.,
                    32.,
                );
                if d == day as i32 {
                    self.canvas.circle(b.x + 18., b.y + 16., 14., 0x7657f2);
                }
                self.canvas.center(
                    b,
                    &d.to_string(),
                    13.,
                    if d == day as i32 { WHITE } else { t.ink },
                    true,
                );
            }
            return;
        }
        if self.menu == 2 {
            let width = (w - 24.).min(255.);
            let height = (h - 74.).min(338.);
            let a = r(w - width - 12., h - height - 78., width, height);
            self.frosted(a, 16.);
            let header = r(a.x + 10., a.y + 10., width - 20., 44.);
            self.canvas.alpha(header, 10., t.bg, 155);
            self.canvas.icon(7, a.x + 32., a.y + 32., 27.);
            self.canvas.text(
                r(a.x + 54., a.y + 10., width - 110., 44.),
                "Galpi OS",
                14.,
                t.ink,
                true,
            );
            self.canvas.icon(4, a.right() - 33., a.y + 32., 23.);
            self.add(None, header, Op::Launch(PREFS), "시스템 설정");
            let dy = (height - 64.) / 4.;
            for (idx, (op, title, on, icon)) in [
                (Op::Dark, "다크 모드", self.dark, 9),
                (Op::Motion, "애니메이션", self.wm.motion, 7),
                (Op::Tile, "자동 타일링", self.wm.tiled, 3),
                (Op::Wallpaper, "배경 변경", false, 4),
                (Op::Focus, "집중 타이머", self.focus_start.is_some(), 9),
                (Op::Calendar, "달력", false, 12),
                (Op::Launch(MONITOR), "작업 관리자", false, 3),
                (Op::Reboot, "다시 시작", false, 2),
            ]
            .into_iter()
            .enumerate()
            {
                let col = (width - 14.) * 0.5;
                let b = r(
                    a.x + 10. + col * (idx % 2) as f32,
                    a.y + 62. + dy * (idx / 2) as f32,
                    col - 6.,
                    dy - 6.,
                );
                if on {
                    self.canvas.alpha(b, 10., t.selected, 218);
                } else {
                    self.canvas.alpha(b, 10., t.bg, 162);
                }
                if self.hot(op) {
                    self.canvas.alpha(b, 10., t.accent, 58);
                }
                self.canvas.reflection(b, 10., self.dark);
                self.canvas.icon(icon, b.x + 20., b.y + b.h / 2., 20.);
                self.canvas
                    .text(r(b.x + 36., b.y, b.w - 39., b.h), title, 12., t.ink, false);
                self.add(None, b, op, title);
            }
            return;
        }
        let entries = [
            (Op::Documents, "문서 폴더 열기"),
            (Op::Launch(TERM), "터미널 열기"),
            (Op::Shortcuts, "바탕화면 아이콘 전환"),
            (Op::Align, "아이콘 정렬"),
            (Op::Reset, "창 정돈"),
            (Op::Wallpaper, "배경화면 변경"),
            (Op::Launch(PREFS), "시스템 설정"),
        ];
        let (x, y) = (self.context.0.min(w - 245.), self.context.1.min(h - 302.));
        self.frosted(r(x, y, 235., 294.), 17.);
        for (idx, (op, title)) in entries.into_iter().enumerate() {
            let a = r(x + 8., y + 7. + idx as f32 * 40., 219., 39.);
            if self.hot(op) {
                self.canvas.alpha(a, 9., t.ink, 20);
            }
            self.canvas
                .text(r(a.x + 12., a.y, 159., a.h), title, 14., t.ink, true);

            self.add(None, a, op, title);
        }
    }
}
