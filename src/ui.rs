use super::*;
const WHITE: u32 = 0xffffff;
const TITLES: [&str; 3] = [
    "산이 겹치는 저녁",
    "한 정거장 먼저 내리기",
    "창을 나누는 기준",
];
const DATES: [&str; 3] = ["2026. 12. 18", "2026. 12. 07", "2026. 11. 24"];
const TAGS: [&str; 3] = ["풍경", "일상", "제작기"];
const STORIES: [&str; 3] = [
    "해가 지면 산과 산 사이에 거리가 생긴다. 낮에는 한 덩어리로 보이던 능선이 푸른 종이를 한 장씩 겹쳐 놓은 것처럼 갈라진다.",
    "요즘은 버스에서 한 정거장 먼저 내린다. 집까지 걷는 십 분 동안, 유리창 너머로 스쳐 지나가던 가게들의 이름을 하나씩 외운다.",
    "처음에는 화면을 반으로 나눴다. 며칠 읽다 보니 제목은 짧고 문장은 길었다. 이제 목록은 조금만 남겨 두고 글에 넓은 자리를 준다.",
];
const MORE: [&str; 3] = [
    "맨 뒤의 산부터 차례로 색을 골라 보았다. 마지막 능선을 그릴 즈음에는 창밖이 벌써 어두워졌다.",
    "오늘은 유리창에 손으로 쓴 ‘귤 한 봉지’라는 글씨를 봤다. 집에 도착했을 때 손에는 귤이 있었고, 아는 골목이 하나 더 생겼다.",
    "두 창 사이를 잡아 움직여 보면 각자의 편한 자리가 있다. 이 작은 데스크톱을 만드는 동안 가장 자주 만졌던 부분이다.",
];
#[derive(Clone, Copy)]
struct Theme {
    bg: u32,
    head: u32,
    ink: u32,
    muted: u32,
    line: u32,
    hover: u32,
    selected: u32,
    accent: u32,
}
impl Theme {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0x22242c,
                head: 0x2b2e37,
                ink: 0xf7f8fc,
                muted: 0xb6bece,
                line: 0x3a3d47,
                hover: 0x404450,
                selected: 0x344967,
                accent: 0x93c1ff,
            }
        } else {
            Self {
                bg: 0xffffff,
                head: 0xf8f9fc,
                ink: 0x1c2230,
                muted: 0x616b7d,
                line: 0xe4e7ef,
                hover: 0xe9edf5,
                selected: 0xe4efff,
                accent: 0x1c5dbb,
            }
        }
    }
}
fn stroke(c: &mut Canvas, x: f32, y: f32, points: &[(f32, f32)], col: u32) {
    c.line(
        &points
            .iter()
            .map(|(a, b)| (x + a, y + b))
            .collect::<Vec<_>>(),
        1.7,
        col,
    )
}
fn bookmark(c: &mut Canvas, x: f32, y: f32, m: u32, active: bool) {
    if active {
        c.panel(r(x - 5., y - 7., 10., 11.), 1., m);
    }
    stroke(
        c,
        x,
        y,
        &[
            (-5., 7.),
            (-5., -7.),
            (5., -7.),
            (5., 7.),
            (0., 3.),
            (-5., 7.),
        ],
        m,
    );
}
fn chevron(c: &mut Canvas, x: f32, y: f32, n: f32, col: u32) {
    stroke(c, x, y, &[(-2. * n, -5.), (3. * n, 0.), (-2. * n, 5.)], col);
}
impl Desktop {
    fn add(&mut self, win: Option<usize>, a: Rect, op: Op, name: &'static str) {
        self.hits.push(Hit {
            area: a,
            op,
            win,
            name,
        });
    }
    fn hot(&self, op: Op) -> bool {
        self.hover == Some(op) || self.focus == Some(op)
    }
    pub(super) fn draw(&mut self) {
        self.hits.clear();
        self.controls.clear();
        let (w, h) = (self.wm.w, self.wm.h);
        if self.boot {
            let c = &mut self.canvas;
            c.panel(r(0., 0., w, h), 0., 0x121827);
            c.icon(1, w / 2., h / 2. - 19., 62.);
            c.center(r(0., h / 2. + 29., w, 32.), "갈피 OS", 21., WHITE, true);
            return;
        }
        self.canvas.clear();
        if self.dark {
            self.canvas.alpha(r(0., 0., w, h), 0., 0x070e2b, 138);
        }
        let t = Theme::new(self.dark);
        if !self.wm.open(0) && !self.wm.open(1) {
            self.canvas
                .center(r(0., h / 2. - 22., w, 44.), "갈피 OS", 31., WHITE, true);
        }
        for i in [1 - self.wm.front, self.wm.front] {
            if self.wm.visible(i) {
                self.window(i, t);
            }
        }
        if self.wm.split() {
            let a = self.wm.windows[FILES].pos;
            let g = r(a.right(), a.y, GAP, a.h);
            self.add(Some(FILES), g, Op::Split, "");
            self.canvas.alpha(
                r(g.x + 5., g.y + g.h / 2. - 20., 4., 40.),
                2.,
                WHITE,
                if self.hot(Op::Split) { 255 } else { 142 },
            );
        }
        self.shell(t);
        let menu = self.menu;
        for b in &self.hits {
            let a = b.area;
            if b.name.is_empty() || (menu != 0 && b.win.is_some()) {
                continue;
            }
            if self.at(a.x + a.w / 2., a.y + a.h / 2.).map(|h| h.op) != Some(b.op) {
                continue;
            }
            self.controls.push(*b);
            if self.focus == Some(b.op) {
                self.canvas.alpha(a, 7., 0x498fff, 54);
                self.canvas
                    .panel(r(a.x + 3., a.bottom() - 3., a.w - 6., 2.), 1., 0x58a3fb);
            }
        }
    }
    fn window(&mut self, i: usize, t: Theme) {
        let a = self.wm.windows[i].pos;
        let active = self.wm.front == i;
        let x = a.x;
        let y = a.y;
        let width = a.w;
        self.add(Some(i), a, Op::Body, "");
        let header = r(x, y, width, 50.);
        self.add(Some(i), header, Op::Move, "");
        if active {
            self.canvas.shadow(a, 16.);
        } else {
            self.canvas.alpha(a.inset(-2.), 17., 0x192341, 65);
        }
        let c = &mut self.canvas;
        c.panel(a, 16., t.bg);
        c.panel(header, 16., t.head);
        c.panel(r(x, y + 28., width, 22.), 0., t.head);
        c.panel(r(x, y + 49., width, 1.), 0., t.line);
        c.icon(i, x + 27., y + 25., 23.);
        c.text(
            r(x + 47., y, width - 141., 50.),
            if i == 0 { "글 서랍" } else { "리더" },
            15.,
            if active { t.ink } else { t.muted },
            true,
        );
        for (index, (op, name)) in [
            (Op::Close, ["글 서랍 닫기", "리더 닫기"]),
            (Op::Max, ["글 서랍 크기 전환", "리더 크기 전환"]),
            (Op::Min, ["글 서랍 최소화", "리더 최소화"]),
        ]
        .iter()
        .enumerate()
        {
            if self.wm.mobile && *op == Op::Max {
                continue;
            }
            let cx = a.right()
                - 24.
                - if self.wm.mobile && index == 2 {
                    36.
                } else {
                    index as f32 * 32.
                };
            let cy = y + 25.;
            self.add(Some(i), r(cx - 15., cy - 18., 30., 36.), *op, name[i]);
            let hot = self.hot(*op) && active;
            let fg = if hot && *op == Op::Close {
                WHITE
            } else {
                t.ink
            };
            let c = &mut self.canvas;
            if hot || *op == Op::Close {
                c.circle(
                    cx,
                    cy,
                    12.,
                    if hot && *op == Op::Close {
                        0xda4857
                    } else {
                        t.hover
                    },
                );
            }
            match op {
                Op::Min => stroke(c, cx, cy, &[(-4., 3.), (4., 3.)], fg),
                Op::Max => stroke(
                    c,
                    cx,
                    cy,
                    &[(-4., -4.), (4., -4.), (4., 4.), (-4., 4.), (-4., -4.)],
                    fg,
                ),
                _ => {
                    stroke(c, cx, cy, &[(-3.5, -3.5), (3.5, 3.5)], fg);
                    stroke(c, cx, cy, &[(-3.5, 3.5), (3.5, -3.5)], fg);
                }
            }
        }
        if i == FILES {
            self.files(a, t);
        } else {
            self.article(a, t);
        }
        if !self.wm.mobile && !self.wm.windows[i].max {
            let u = a.right();
            let v = a.bottom();
            for (rect, side) in [
                (r(x - 3., y + 7., 8., a.h - 14.), LEFT),
                (r(u - 5., y + 7., 8., a.h - 14.), RIGHT),
                (r(x + 7., y - 3., width - 14., 8.), TOP),
                (r(x + 7., v - 5., width - 14., 8.), BOTTOM),
                (r(x - 2., y - 2., 14., 14.), LEFT | TOP),
                (r(u - 12., y - 2., 14., 14.), RIGHT | TOP),
                (r(x - 2., v - 12., 14., 14.), LEFT | BOTTOM),
                (r(u - 15., v - 15., 17., 17.), RIGHT | BOTTOM),
            ] {
                self.add(Some(i), rect, Op::Size(side), "");
            }
            for k in [6., 10.] {
                self.canvas
                    .line(&[(u - 6. - k, v - 6.), (u - 6., v - 6. - k)], 1.2, t.line);
            }
        }
    }
    fn files(&mut self, a: Rect, t: Theme) {
        let x = a.x;
        let y = a.y + 50.;
        let n = self.marks.count_ones();
        let tag = r(a.right() - 78., y + 11., 64., 30.);
        self.add(Some(FILES), tag, Op::Filter, "책갈피 필터");
        let bg = if self.hot(Op::Filter) {
            t.hover
        } else {
            t.head
        };
        let c = &mut self.canvas;
        c.text(
            r(x + 20., y, a.w - 108., 51.),
            if self.filter {
                "책갈피"
            } else {
                "모든 글"
            },
            14.,
            t.ink,
            true,
        );
        c.panel(tag, 10., if self.filter { t.selected } else { bg });
        bookmark(c, tag.x + 18., tag.y + 15., t.accent, self.filter);
        c.center(
            r(tag.x + 28., tag.y, 28., 30.),
            &n.to_string(),
            13.,
            t.accent,
            true,
        );
        if self.filter && n == 0 {
            c.center(
                r(x, y + 72., a.w, 40.),
                "저장한 글이 없습니다",
                14.,
                t.muted,
                false,
            );
        }
        let row_height = ((a.h - 139.) / 3.).clamp(41., 79.);
        let mut ty = y + 53.;
        for i in 0..3 {
            if self.filter && self.marks & (1 << i) == 0 {
                continue;
            }
            let row = r(x + 10., ty, a.w - 20., row_height - 3.);
            self.add(Some(FILES), row, Op::Pick(i), TITLES[i]);
            let hot = self.hot(Op::Pick(i));
            let c = &mut self.canvas;
            let selected = self.selected == i;
            if selected || hot {
                c.panel(row, 11., if selected { t.selected } else { t.hover });
            }
            let title_x = row.x + 12.;
            let cy = ty + row.h / 2.;
            let extra = row.h >= 53.;
            c.text(
                r(
                    title_x,
                    cy - if extra { 23. } else { 13. },
                    row.w - 40.,
                    26.,
                ),
                TITLES[i],
                if a.w > 300. { 15. } else { 14. },
                if selected { t.accent } else { t.ink },
                true,
            );
            if extra {
                c.text(
                    r(title_x, cy + 3., row.w - 32., 22.),
                    &format!("{}    ·    {}", TAGS[i], DATES[i]),
                    12.,
                    if selected { t.accent } else { t.muted },
                    false,
                );
            }
            if self.marks & (1 << i) != 0 {
                bookmark(c, row.right() - 19., cy, t.accent, true);
            } else if selected {
                chevron(c, row.right() - 19., cy, 1., t.accent);
            }
            ty += row_height;
        }
        let c = &mut self.canvas;
        c.panel(r(x + 16., a.bottom() - 38., a.w - 32., 1.), 0., t.line);
        c.text(
            r(x + 20., a.bottom() - 37., a.w - 44., 34.),
            &format!("{}개의 문서", if self.filter { n } else { 3 }),
            12.,
            t.muted,
            false,
        );
    }
    fn article(&mut self, a: Rect, t: Theme) {
        let i = self.selected;
        let pad = (a.w * 0.064).clamp(19., 50.);
        let inner = (a.w - 2. * pad).min(735.);
        let x = a.x + (a.w - inner) * 0.5;
        let y = a.y + if a.h < 420. { 60. } else { 74. };
        let pinned = self.marks & (1 << i) != 0;
        let b = r(x + inner - 34., y - 4., 36., 36.);
        self.add(
            Some(READER),
            b,
            Op::Pin(i),
            if pinned {
                "책갈피 해제"
            } else {
                "책갈피 추가"
            },
        );
        if self.hot(Op::Pin(i)) {
            self.canvas.panel(b, 10., t.hover);
        }
        let c = &mut self.canvas;
        bookmark(
            c,
            b.x + 18.,
            b.y + 18.,
            if pinned { t.accent } else { t.muted },
            pinned,
        );
        c.text(
            r(x, y, inner - 40., 25.),
            &format!("{}    /    {}", TAGS[i], DATES[i]),
            13.,
            t.accent,
            true,
        );
        let size = (inner / 12.).clamp(21., 30.);
        c.text(r(x, y + 26., inner, 43.), TITLES[i], size, t.ink, true);
        let mut top = y + 79.;
        let footer = a.bottom() - 52.;
        if a.h >= 382. {
            let ph = (inner * 0.365).min((a.h - 324.).max(72.)).min(240.);
            c.scenery(r(x, top, inner, ph), i);
            top += ph + 16.;
        }
        let fs = if inner < 380. { 15. } else { 16. };
        let available = footer - top - 10.;
        let text = format!("{}\n{}", STORIES[i], MORE[i]);
        let used = c.body(
            r(x, top, inner, available),
            &text,
            fs,
            t.ink,
            self.scroll[i],
        );
        self.limit = (used - available).max(0.);
        self.scroll[i] = self.scroll[i].min(self.limit);
        if self.limit > 0. {
            let handle = available * available / used;
            let offset = (available - handle) * self.scroll[i] / self.limit;
            c.panel(r(a.right() - 11., top, 4., available), 2., t.line);
            c.panel(r(a.right() - 11., top + offset, 4., handle), 2., t.muted);
        }
        c.panel(r(x, footer, inner, 1.), 0., t.line);
        c.center(
            r(x, footer + 2., inner, 46.),
            &format!("{}   /   3", i + 1),
            13.,
            t.muted,
            true,
        );
        for n in [-1, 1] {
            let prev = n < 0;
            let label = if prev { "이전 글" } else { "다음 글" };
            let a = r(
                if prev { x - 6. } else { x + inner - 80. },
                footer + 7.,
                86.,
                34.,
            );
            self.add(Some(READER), a, Op::Cycle(n), label);
            if self.hot(Op::Cycle(n)) {
                self.canvas.panel(a, 8., t.hover);
            }
            chevron(
                &mut self.canvas,
                a.x + if prev { 14. } else { 72. },
                a.y + 17.,
                n as f32,
                t.muted,
            );
            self.canvas.center(a, label, 13., t.ink, true);
        }
    }

    fn shell(&mut self, t: Theme) {
        let (w, h) = (self.wm.w, self.wm.h);
        let c = &mut self.canvas;
        c.alpha(r(0., 0., w, 36.), 0., 0x10182e, 211);
        c.panel(r(16., 10., 16., 16.), 5., 0x559cff);
        bookmark(c, 24., 18., WHITE, false);
        c.text(r(41., 0., 65., 36.), "갈피 OS", 14., WHITE, true);
        c.center(
            r(w * 0.5 - 70., 0., 140., 36.),
            &self.time,
            if w < 370. { 11. } else { 13. },
            WHITE,
            true,
        );
        for (j, n) in [0., 1.].iter().enumerate() {
            let x = w - 55.;
            let y = 14. + *n * 8.;
            c.line(&[(x - 8., y), (x + 8., y)], 1.6, WHITE);
            c.circle(x + if j == 0 { 3. } else { -3. }, y, 2.8, WHITE);
        }
        stroke(c, w - 23., 18., &[(-4., -2.), (0., 2.), (4., -2.)], WHITE);
        self.add(None, r(0., 0., 109., 36.), Op::Menu(1), "갈피 메뉴");
        self.add(None, r(w - 81., 0., 81., 36.), Op::Menu(2), "빠른 설정");
        let bar = r((w - 256.) / 2., h - 77., 256., 65.);
        self.canvas.shadow(bar, 21.);
        self.canvas
            .alpha(bar, 21., if self.dark { 0x222837 } else { 0xf4f6ff }, 215);
        let names = ["글 서랍 열기", "리더 열기", "자동 배치 전환", "설정"];
        for (i, op) in [Op::Launch(0), Op::Launch(1), Op::Tile, Op::Menu(2)]
            .into_iter()
            .enumerate()
        {
            let x = bar.x + 38. + (i as f32) * 58. + if i > 1 { 6. } else { 0. };
            let y = bar.y + 30.;
            let hot = self.hot(op);
            if hot {
                self.canvas
                    .alpha(r(x - 26., y - 25., 52., 52.), 15., WHITE, 95);
            }
            self.canvas.icon(
                i,
                x,
                y - if hot { 2. } else { 0. },
                if hot { 43. } else { 39. },
            );
            if (i < 2 && self.wm.windows[i].state != State::Closed) || (i == 2 && self.wm.tiled) {
                let len = if self.wm.front == i && self.wm.open(i) {
                    12.
                } else {
                    5.
                };
                self.canvas.panel(
                    r(x - len / 2., y + 24., len, 4.),
                    2.,
                    if i == 2 { t.accent } else { t.ink },
                );
            }
            self.add(None, r(x - 28., bar.y, 56., bar.h), op, names[i]);
            if hot && self.menu == 0 {
                let tip = r((x - 61.).clamp(4., w - 126.), bar.y - 41., 122., 31.);
                self.canvas.alpha(tip, 9., 0x151928, 234);
                self.canvas.center(
                    tip,
                    if i == 2 && self.wm.tiled {
                        "자유 배치"
                    } else {
                        names[i]
                    },
                    13.,
                    WHITE,
                    true,
                );
            }
        }
        self.canvas
            .alpha(r(bar.x + 128., bar.y + 15., 1., 35.), 0., t.ink, 55);
        if self.menu != 0 {
            self.hits.clear();
            self.add(None, r(0., 0., w, h), Op::None, "");
            let pot = if self.menu == 1 {
                vec![
                    (Op::Launch(0), "글 서랍", "Alt 1"),
                    (Op::Launch(1), "리더", "Alt 2"),
                    (Op::Desktop, "바탕화면 전환", "Alt D"),
                    (Op::Reset, "창 정돈", ""),
                    (Op::Reboot, "다시 부팅", ""),
                ]
            } else {
                vec![
                    (
                        Op::Tile,
                        "자동 배치",
                        if self.wm.tiled { "켬" } else { "끔" },
                    ),
                    (Op::Dark, "어두운 모드", if self.dark { "켬" } else { "끔" }),
                    (
                        Op::Motion,
                        "창 애니메이션",
                        if self.wm.motion { "켬" } else { "끔" },
                    ),
                    (Op::Reset, "창 정돈", ""),
                ]
            };
            let menu = r(
                if self.menu == 1 { 10. } else { w - 241. },
                43.,
                231.,
                pot.len() as f32 * 43. + 18.,
            );
            self.canvas.shadow(menu, 16.);
            self.canvas.alpha(menu, 16., t.bg, 249);
            for (idx, (op, name, key)) in pot.into_iter().enumerate() {
                let row = r(
                    menu.x + 9.,
                    menu.y + 9. + idx as f32 * 43.,
                    menu.w - 18.,
                    42.,
                );
                if self.hot(op) {
                    self.canvas.panel(row, 10., t.hover);
                }
                self.canvas.text(
                    r(row.x + 12., row.y, row.w - 65., row.h),
                    name,
                    14.,
                    t.ink,
                    true,
                );
                self.canvas.center(
                    r(row.right() - 60., row.y, 56., row.h),
                    key,
                    12.,
                    t.accent,
                    true,
                );
                self.add(None, row, op, name);
            }
        }
    }
}

impl Desktop {
    pub(super) fn readable(&self) -> String {
        if self.wm.visible(READER) {
            format!(
                "{} {} {}",
                TITLES[self.selected], STORIES[self.selected], MORE[self.selected]
            )
        } else if self.wm.visible(FILES) {
            "글 서랍".into()
        } else {
            "갈피 OS".into()
        }
    }
}
