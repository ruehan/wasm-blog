use super::*;
use design::*;
const INK: u32 = 0x101727;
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
        let width = (self.wm.w - 22.).min(492.);
        let height = (self.wm.h - 82.).min(382.);
        let a = r(11., self.wm.h - height - 51., width, height);
        let side = if width > 420. { 193. } else { 0. };
        let x = a.x;
        let content = width - side;
        self.frosted(r(x, a.y, content, height), DOCK_RADIUS);
        if side > 0. {
            let sx = x + content + 9.;
            let sw = side - 9.;
            let monitor = r(sx, a.y, sw, 109.);
            self.frosted(monitor, 12.);
            self.canvas.text(
                r(sx + 12., a.y + 5., sw - 24., 25.),
                "시스템 상태",
                12.,
                t.ink,
                true,
            );
            let count = (0..N).filter(|&i| self.kernel.info(i).is_some()).count();
            for (i, (value, name)) in [
                (count, "앱"),
                (self.posts.len(), "문서"),
                (self.marks.iter().filter(|&&m| m).count(), "책갈피"),
            ]
            .into_iter()
            .enumerate()
            {
                let cx = sx + sw * (i as f32 + 0.5) / 3.;
                self.canvas.circle(cx, a.y + 55., 21., t.selected);
                self.canvas.center(
                    r(cx - 22., a.y + 33., 44., 44.),
                    &value.to_string(),
                    16.,
                    t.ink,
                    false,
                );
                self.canvas
                    .center(r(cx - 28., a.y + 77., 56., 23.), name, 11., t.muted, false);
            }
            self.add(None, monitor, Op::Launch(MONITOR), "작업 관리자 열기");
            for (j, (op, name, id)) in [
                (Op::Home, "홈 폴더", 0),
                (Op::Documents, "문서", 1),
                (Op::Desktop, "바탕화면 보기", 7),
                (Op::Reboot, "다시 시작", 9),
                (Op::Saved, "책갈피", 11),
                (Op::Calendar, "캘린더", 12),
            ]
            .into_iter()
            .enumerate()
            {
                let dy = (height - 118.) / 3.;
                let b = r(
                    sx + (sw + 8.) * 0.5 * (j % 2) as f32,
                    a.y + 118. + dy * (j / 2) as f32,
                    (sw - 8.) * 0.5,
                    dy - 5.,
                );
                self.frosted(b, 10.);
                if self.hot(op) {
                    self.canvas.alpha(b, 10., t.accent, 50);
                }
                self.canvas
                    .icon(id, b.x + b.w / 2., b.y + b.h * 0.36, b.h * 0.38);
                self.canvas.center(
                    r(b.x, b.y + b.h * 0.58, b.w, b.h * 0.4),
                    name,
                    11.,
                    t.ink,
                    false,
                );
                self.add(None, b, op, name);
            }
        }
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
        let wide = w >= 670.;
        let cy = h - 17.;
        let fg = if !self.dark && self.wallpaper == 0 {
            0x29325e
        } else {
            WHITE
        };
        let bar = r(6., cy - 12., 26., 24.);
        self.canvas.alpha(bar, 12., WHITE, 32);
        let labels = [
            "앱 런처",
            "파일 열기",
            "문서 뷰어 열기",
            "터미널 열기",
            "작업 관리자 열기",
            "시스템 설정 열기",
            "달력 열기",
            "저장한 글",
            "바탕화면 보기",
            "미리보기 열기",
        ];
        if wide {
            let b = r(34., cy - 12., 145., 24.);
            self.canvas.alpha(b, 12., WHITE, 32);
            self.magnifier(49., cy, 0xcaccff);
            self.canvas
                .text(r(64., b.y, 88., 24.), "빠른 검색", 10., 0xdee0ff, false);
            self.canvas
                .center(r(145., b.y, 32., 24.), "/", 12., WHITE, false);
            self.add(None, b, Op::Search, "빠른 검색");
            if !(0..N).any(|i| self.wm.open(i)) {
                let model = r(w - 181., cy - 12., 56., 24.);
                self.canvas.alpha(model, 10., WHITE, 32);
                let total = (0..N).filter(|&i| self.kernel.info(i).is_some()).count();
                self.canvas
                    .center(model, &format!("앱  {total} / {N}"), 10., fg, false);
                self.add(None, model, Op::Launch(MONITOR), "실행 중인 앱");
            }
            let date = r(w - 123., cy - 12., 48., 24.);
            self.canvas.alpha(date, 4., WHITE, 33);
            self.canvas.center(
                date,
                &format!("{}/{}", self.calendar.1, self.calendar.2),
                10.,
                fg,
                false,
            );
            self.add(None, date, Op::Calendar, "오늘 날짜");
        }
        if w > 405. {
            let time = r(w - 73., cy - 12., 42., 24.);
            self.canvas.alpha(time, 6., WHITE, 34);
            self.canvas.center(time, &self.time, 10., fg, false);
            self.add(None, time, Op::Menu(2), "제어 센터");
        }
        let sys = r(w - 29., cy - 12., 25., 24.);
        self.canvas.alpha(sys, 12., WHITE, 38);
        for j in 0..2 {
            let y = cy - 3.5 + 7. * j as f32;
            let tx = sys.x + 12.5;
            self.canvas.line(&[(tx - 7., y), (tx + 7., y)], 1.5, fg);
            self.canvas
                .circle(tx + if j == 0 { -2.5 } else { 2.5 }, y, 2.4, fg);
        }
        self.add(
            None,
            sys,
            Op::Menu(2),
            if w > 405. {
                "빠른 설정"
            } else {
                "제어 센터"
            },
        );
        let step = dock_step(w);
        for (i, op) in DOCK.into_iter().enumerate() {
            if i > 5 && w < 900. {
                continue;
            }
            let x = dock_x(w, i);
            let lift = if self.wm.motion { self.lift[i] } else { 0. };
            let size = if i == 0 { 16. } else { step * 0.56 + lift * 7. };
            self.canvas.icon(
                [8, 0, 1, 2, 3, 4, 12, 11, 7, 10][i],
                x,
                cy - lift * 6.,
                size,
            );
            if (1..=N).contains(&i) && self.kernel.info(i - 1).is_some() {
                self.canvas.circle(x, cy + 13., 1.8, WHITE);
            }
            if self.hot(op) && self.menu == 0 && !self.wm.mobile {
                let tip = r((x - 52.).clamp(3., w - 107.), cy - 61., 104., 28.);
                self.canvas.alpha(tip, 8., INK, 225);
                self.canvas.center(tip, labels[i], 12., WHITE, true);
            }
            self.add(None, r(x - step * 0.5, cy - 18., step, 36.), op, labels[i]);
        }
        if (0..N).any(|i| self.wm.open(i)) {
            for j in 0..3 {
                let cx = if wide {
                    w - 173. + j as f32 * 19.
                } else {
                    49. + j as f32 * 17.
                };
                let y = if wide { cy } else { 21. };
                self.canvas.circle(
                    cx,
                    y,
                    if j == self.wm.space { 5. } else { 3. },
                    if j == self.wm.space { WHITE } else { 0x9793c4 },
                );
                self.add(
                    None,
                    r(cx - 8., y - 11., 16., 22.),
                    Op::Space(j),
                    ["작업 공간 1", "작업 공간 2", "작업 공간 3"][j],
                );
            }
        }
        if self.menu == 0 {
            return;
        }
        self.hits.clear();
        self.add(None, r(0., 0., w, h), Op::None, "");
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
            let a = r(w - width - 12., h - height - 50., width, height);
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
                    self.canvas.enamel(b, 10., 0x545ece, 0x3934a5);
                } else {
                    self.canvas.alpha(b, 10., t.bg, 162);
                }
                if self.hot(op) {
                    self.canvas.alpha(b, 10., t.accent, 58);
                }
                self.canvas.icon(icon, b.x + 20., b.y + b.h / 2., 20.);
                self.canvas.text(
                    r(b.x + 36., b.y, b.w - 39., b.h),
                    title,
                    12.,
                    if on { WHITE } else { t.ink },
                    false,
                );
                self.add(None, b, op, title);
            }
            return;
        }
        let entries = [
            (Op::Documents, "문서 폴더 열기"),
            (Op::Launch(TERM), "터미널 열기"),
            (Op::Align, "아이콘 정렬"),
            (Op::Reset, "창 정돈"),
            (Op::Wallpaper, "배경화면 변경"),
            (Op::Launch(PREFS), "시스템 설정"),
        ];
        let (x, y) = (self.context.0.min(w - 245.), self.context.1.min(h - 265.));
        self.frosted(r(x, y, 235., 254.), 17.);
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
