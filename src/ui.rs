use super::*;
use design::*;
fn stroke(c: &mut Canvas, x: f32, y: f32, points: &[(f32, f32)], col: u32) {
    c.line(
        &points
            .iter()
            .map(|(a, b)| (x + a, y + b))
            .collect::<Vec<_>>(),
        GLYPH_STROKE,
        col,
    )
}
pub(super) fn bookmark(c: &mut Canvas, x: f32, y: f32, m: u32, active: bool) {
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
    pub(super) fn empty_view(&mut self, b: Rect, app: usize, title: &str, hint: &str, t: Theme) {
        let cx = b.x + b.w / 2.;
        let cy = b.y + b.h / 2.;
        let size = if b.h >= 170. {
            64.
        } else if b.h >= 115. {
            40.
        } else {
            0.
        };
        let y = cy - (size + if size > 0. { 74. } else { 54. }) / 2.;
        if size > 0. {
            self.canvas.icon(app, cx, y + size / 2., size);
        }
        let top = y + size + if size > 0. { 14. } else { 0. };
        self.canvas.centered_title(
            r(b.x, top, b.w, 30.),
            title,
            if b.w < 300. { 15. } else { 17. },
            t.ink,
            true,
        );
        if b.h >= 58. {
            self.canvas
                .centered_title(r(b.x, top + 32., b.w, 22.), hint, 13., t.muted, false);
        }
    }
    pub(super) fn add(&mut self, win: Option<usize>, a: Rect, op: Op, name: &'static str) {
        self.hits.push(Hit {
            area: a,
            op,
            win,
            name,
        });
    }
    pub(super) fn hot(&self, op: Op) -> bool {
        self.hover == Some(op) || self.focus == Some(op)
    }
    pub(super) fn draw(&mut self) {
        self.draw_scene();
        self.draw_toast();
        self.draw_hint();
    }
    fn draw_scene(&mut self) {
        self.hits.clear();
        self.controls.clear();
        let (w, h) = (self.wm.w, self.wm.h);
        if let Some(g) = &mut self.canvas.gpu {
            g.begin(self.canvas.scale);
            self.gpu_layer(N + 1, r(0., 0., w, h));
        }
        if self.boot {
            let c = &mut self.canvas;
            c.panel(r(0., 0., w, h), 0., 0x408fba);
            c.icon(14, w / 2., h / 2. - 19., 62.);
            c.center(
                r(0., h / 2. + 29., w, 32.),
                tr!("갈피 OS", "Galpi OS"),
                21.,
                WHITE,
                true,
            );
            return;
        }
        if self.camera.active() && !self.camera_available() {
            self.camera = Default::default();
        }
        let circuit = self.live_circuit && self.circuit_state() != 0;
        if circuit {
            if self.canvas.gpu.is_none() {
                self.canvas.buf.data_mut().fill(0);
            }
        } else {
            self.canvas.clear();
        }
        self.draw_photo_wallpaper();
        if !matches!(self.wallpaper, 0 | 7) && !self.explorer.custom_wallpaper() {
            self.canvas.alpha(
                r(0., 0., w, h),
                0.,
                0x070e2b,
                if self.dark { 145 } else { 80 },
            );
        }
        self.canvas.day = self.calendar.2;
        let t = Theme::desktop(self.dark, self.palette, self.accent);
        self.reset_scene(t);
        if self.lock.active {
            self.scene.panel = None;
            self.draw_lock();
            self.refresh_controls();
            return;
        }
        if self.menu == 0
            && self.wm.front == READER
            && self.wm.visible(READER)
            && self.reading.focus
            && !self.notes.index
        {
            self.canvas.panel(r(0., 0., w, h), 0., t.bg);
            self.add(Some(READER), r(0., 0., w, h), Op::Body, "");
            self.article(r(0., -34., w, h + 34.), t);
            self.refresh_controls();
            return;
        }
        if self.menu == 0
            && self.wm.front == GALLERY
            && self.wm.visible(GALLERY)
            && self.gallery.view.full
            && self.gallery.draft.is_none()
            && let Some(i) = self.gallery.photo
        {
            self.canvas.panel(r(0., 0., w, h), 0., 0x10151d);
            self.add(Some(GALLERY), r(0., 0., w, h), Op::Body, "");
            self.photo_view(r(12., 12., w - 24., h - 24.), i, Theme::new(true));
            self.refresh_controls();
            return;
        }
        if self.menu == overview::MENU {
            self.shell(t);
            self.refresh_controls();
            return;
        }
        if circuit && self.menu == 0 && !self.camera.active() {
            self.circuit_targets();
        }
        self.desk_widgets(t);
        if self.menu == desk::EDIT {
            self.refresh_controls();
            return;
        }
        if self.shortcuts {
            self.desktop_icons();
        }
        self.draw_links();
        for i in self.wm.order {
            if self.wm.windows[i].pos.w <= 0. {
                continue;
            }
            let progress = self.reveal[i];
            if self.canvas.gpu.is_some() && progress > 0. {
                self.gpu_layer(i, self.wm.windows[i].pos.inset(-32.));
                let start = self.hits.len();
                self.window(i, t);
                if progress < 1. {
                    self.hits.truncate(start);
                }
            } else if progress == 1. {
                self.window(i, t);
            } else if progress > 0. {
                // Composite the whole window so text and controls scale together.
                let start = self.hits.len();
                self.canvas.begin_layer();
                self.window(i, t);
                self.retain_layer(i, self.wm.windows[i].pos, start);
            }
        }
        if self.wm.split() && (0..N).all(|i| !self.wm.visible(i) || self.reveal[i] == 1.) {
            for (idx, divider) in self.wm.dividers().into_iter().enumerate() {
                let Some(div) = divider else {
                    continue;
                };
                let g = div.area;
                let op = Op::Split(idx, div.vertical);
                let resizing = self.pressed == Some(op);
                self.gpu_layer(N + 4 + idx, if resizing { g.inset(-48.) } else { g });
                let touch = if div.vertical {
                    r(g.x - 4., g.y, g.w + 8., g.h)
                } else {
                    r(g.x, g.y - 4., g.w, g.h + 8.)
                };
                self.add(Some(self.wm.front), touch, op, "");
                let active = self.hot(op) || self.pressed == Some(op);
                let length = if active { 64. } else { 40. };
                let bar = if div.vertical {
                    r(g.x + 5., g.y + (g.h - length) * 0.5, 4., length)
                } else {
                    r(g.x + (g.w - length) * 0.5, g.y + 5., length, 4.)
                };
                self.canvas
                    .alpha(bar, 2., WHITE, if active { 255 } else { 142 });
                if resizing {
                    let ratio = (100. * div.offset / div.span).round() as i32;
                    let badge = r(g.x + g.w * 0.5 - 43., g.y + g.h * 0.5 - 15., 86., 30.);
                    self.canvas.alpha(badge, 15., 0x142637, 240);
                    self.canvas.center(
                        badge,
                        &format!("{ratio} : {}", 100 - ratio),
                        13.,
                        WHITE,
                        true,
                    );
                }
            }
        }
        if let Some((source, target)) = self.wm.swap_preview() {
            let area = self.wm.windows[target].pos;
            self.gpu_layer(N * 2 + 4, area);
            let frame = area.inset(3.);
            let accent = ACCENTS[self.accent];
            let c = &mut self.canvas;
            c.alpha(frame, WINDOW_RADIUS, accent, 52);
            for (dx, dy) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)] {
                let x = if dx < 0. { frame.x } else { frame.right() };
                let y = if dy < 0. { frame.y } else { frame.bottom() };
                c.line(
                    &[
                        (x - dx * 32., y),
                        (x - dx * 12., y),
                        (x - dx * 5., y - dy * 3.),
                        (x, y - dy * 12.),
                        (x, y - dy * 32.),
                    ],
                    3.,
                    WHITE,
                );
            }
            let x = area.x + area.w * 0.5;
            let y = area.y + area.h * 0.5;
            c.alpha(r(x - 98., y - 25., 196., 50.), 20., 0x10243c, 235);
            c.icon(source, x - 72., y, 30.);
            c.icon(target, x + 72., y, 30.);
            c.center(
                r(x - 53., y - 20., 106., 40.),
                tr!("위치 맞바꾸기", "Swap positions"),
                13.,
                WHITE,
                true,
            );
        }
        self.shell(t);
        self.drag_badge();
        self.scene.base_hits = self.hits.len();
        self.panel_hits();
        if self.welcome {
            self.draw_welcome(t);
        }
        self.refresh_controls();
    }
    pub(super) fn refresh_controls(&mut self) {
        self.controls.clear();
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
        let frame = r(x, y + 46., width, a.h - 46.);

        let share = self.share_url(i).is_some();
        let solo = self.wm.solo() && !self.wm.mobile && active;
        let mode_width = if solo {
            158.
        } else if self.wm.tiled && active && width >= 336. && !self.wm.mobile {
            44.
        } else {
            0.
        };
        let c = &mut self.canvas;
        c.window_glass(frame, self.motion.activation[i], t);
        c.icon(i, x + 28., y + 26., 22.);
        let title = if i == READER && !self.notes.index {
            self.posts
                .get(self.selected)
                .and_then(|p| p.path.rsplit('/').next())
                .unwrap_or(app_names()[i])
        } else {
            app_names()[i]
        };
        c.text(
            r(
                x + 46.,
                y + 2.,
                width - mode_width - if share { 213. } else { 180. },
                48.,
            ),
            title,
            14.,
            WHITE,
            false,
        );
        if mode_width > 0. {
            let left = a.right() - if share { 166. } else { 126. } - mode_width;
            let b = r(left, y + 7., mode_width - 4., 36.);
            if solo {
                let count = (0..N).filter(|&id| self.wm.open(id)).count();
                let index = (0..i).filter(|&id| self.wm.open(id)).count() + 1;
                self.canvas.alpha(b, 18., 0x102a42, 144);
                for (forward, symbol, label) in [
                    (false, "‹", tr!("이전 창", "Previous window")),
                    (true, "›", tr!("다음 창", "Next window")),
                ] {
                    let arrow = r(if forward { b.right() - 38. } else { left }, b.y, 38., 36.);
                    let op = Op::CycleWindow(forward);
                    if self.hot(op) {
                        self.canvas.alpha(arrow, 18., WHITE, 44);
                    }
                    self.canvas.center(arrow, symbol, 22., WHITE, false);
                    self.add(Some(i), arrow, op, label);
                }
                let mid = r(left + 38., b.y, b.w - 76., 36.);
                self.canvas.center(
                    mid,
                    &tr_fmt!("분할  {index}/{count}", "Split  {index}/{count}"),
                    12.,
                    WHITE,
                    true,
                );
                self.add(
                    Some(i),
                    mid,
                    Op::Monocle,
                    tr!("모노클 종료", "Exit monocle"),
                );
            } else {
                if self.hot(Op::Monocle) {
                    self.canvas.alpha(b, 11., WHITE, 64);
                }
                let cx = left + 20.;
                let cy = y + 25.;
                for dx in [-1., 1.] {
                    stroke(
                        &mut self.canvas,
                        cx,
                        cy,
                        &[(dx * 4., -6.), (dx * 9., -6.), (dx * 9., 6.), (dx * 4., 6.)],
                        WHITE,
                    );
                }
                self.canvas.circle(cx, cy, 2.6, WHITE);
                self.add(Some(i), b, Op::Monocle, tr!("모노클 모드", "Monocle"));
            }
        }
        if share {
            let bx = a.right() - if self.wm.mobile { 124. } else { 166. };
            let b = r(bx, y + 6., 40., 38.);
            let op = Op::Share(i);
            if self.hot(op) {
                self.canvas.alpha(b, 11., WHITE, 64);
            }
            let x = bx + 20.;
            let y = y + 25.;
            if let Some(ok) = self.share.status(i) {
                let mark = if ok { "✓" } else { "!" };
                self.canvas.center(b, mark, 18., WHITE, true);
            } else {
                self.canvas.line(
                    &[(x + 6., y - 7.), (x - 6., y), (x + 6., y + 7.)],
                    1.7,
                    WHITE,
                );
                for (dx, dy) in [(6., -7.), (-6., 0.), (6., 7.)] {
                    self.canvas.circle(x + dx, y + dy, 3., WHITE);
                }
            }
            self.add(Some(i), b, op, tr!("링크 복사", "Copy link"));
        }
        for (index, (op, name)) in [
            (
                Op::Close,
                [
                    tr!("파일 닫기", "Close Files"),
                    tr!("개발 노트 닫기", "Close Dev Notes"),
                    tr!("터미널 닫기", "Close Terminal"),
                    tr!("작업 관리자 닫기", "Close Task Manager"),
                    tr!("설정 닫기", "Close Settings"),
                    tr!("갤러리 닫기", "Close Gallery"),
                    tr!("음악 큐레이션 닫기", "Close Music"),
                    tr!("프로필 닫기", "Close Profile"),
                    tr!("포트폴리오 닫기", "Close Portfolio"),
                    tr!("타임라인 닫기", "Close Timeline"),
                    tr!("스튜디오 닫기", "Close Studio"),
                    tr!("개러지 닫기", "Close Garage"),
                ],
            ),
            (
                Op::Max,
                [
                    tr!("파일 최대화", "Maximize Files"),
                    tr!("개발 노트 최대화", "Maximize Dev Notes"),
                    tr!("터미널 최대화", "Maximize Terminal"),
                    tr!("작업 관리자 최대화", "Maximize Task Manager"),
                    tr!("설정 최대화", "Maximize Settings"),
                    tr!("갤러리 최대화", "Maximize Gallery"),
                    tr!("음악 큐레이션 최대화", "Maximize Music"),
                    tr!("프로필 최대화", "Maximize Profile"),
                    tr!("포트폴리오 최대화", "Maximize Portfolio"),
                    tr!("타임라인 최대화", "Maximize Timeline"),
                    tr!("스튜디오 최대화", "Maximize Studio"),
                    tr!("개러지 최대화", "Maximize Garage"),
                ],
            ),
            (
                Op::Min,
                [
                    tr!("파일 최소화", "Minimize Files"),
                    tr!("개발 노트 최소화", "Minimize Dev Notes"),
                    tr!("터미널 최소화", "Minimize Terminal"),
                    tr!("작업 관리자 최소화", "Minimize Task Manager"),
                    tr!("설정 최소화", "Minimize Settings"),
                    tr!("갤러리 최소화", "Minimize Gallery"),
                    tr!("음악 큐레이션 최소화", "Minimize Music"),
                    tr!("프로필 최소화", "Minimize Profile"),
                    tr!("포트폴리오 최소화", "Minimize Portfolio"),
                    tr!("타임라인 최소화", "Minimize Timeline"),
                    tr!("스튜디오 최소화", "Minimize Studio"),
                    tr!("개러지 최소화", "Minimize Garage"),
                ],
            ),
        ]
        .iter()
        .enumerate()
        {
            if self.wm.mobile && *op == Op::Max {
                continue;
            }
            let cx = a.right()
                - 21.
                - if self.wm.mobile && index == 2 {
                    42.
                } else {
                    index as f32 * 42.
                };
            let cy = y + 25.;
            let hit = r(cx - 20., cy - 20., 40., 40.);
            let name: &[&str; N] = name;
            self.add(Some(i), hit, *op, name[i]);
            let hot = self.hot_at(*op, hit) && (self.focus != Some(*op) || active);
            let down = self.pressed == Some(*op) && active;
            let restore = self.wm.windows[i].max;
            let c = &mut self.canvas;
            if hot || down {
                let bg = if *op == Op::Close { 0xc42e49 } else { WHITE };
                c.alpha(
                    hit.inset(if down { 6. } else { 4. }),
                    RADIUS,
                    bg,
                    if *op == Op::Close {
                        240
                    } else if down {
                        78
                    } else {
                        46
                    },
                );
            }
            match op {
                Op::Min => stroke(c, cx, cy, &[(-6., 3.), (6., 3.)], WHITE),
                Op::Max => {
                    for sign in [-1., 1.] {
                        let (outer, inner) = if restore { (2., 7.) } else { (6., 1.) };
                        stroke(
                            c,
                            cx,
                            cy,
                            &[
                                (sign * inner, -sign * outer),
                                (sign * outer, -sign * outer),
                                (sign * outer, -sign * inner),
                            ],
                            WHITE,
                        );
                    }
                }
                _ => c.close_mark(cx, cy, WHITE),
            }
        }
        if self.kernel.failed[i] {
            self.canvas.center(
                a,
                tr!(
                    "앱 실행 오류 · 작업 관리자에서 다시 실행",
                    "App failed. Restart it in Task Manager."
                ),
                14.,
                t.ink,
                true,
            );
        } else {
            match i {
                FILES => self.files(a, t),
                READER => self.article(a, t),
                TERM => self.console(a),
                GALLERY => self.gallery_window(a, t),
                MUSIC => self.music_window(a, t),
                PROFILE => self.profile_window(a, t),
                TIMELINE => self.timeline_window(frame, t),
                STUDIO => self.studio_window(frame, t),
                GARAGE => {}
                PROJECTS => self.projects_window(a, t),
                MONITOR => self.monitor_window(frame, t),
                _ => self.settings_window(frame, t),
            }
        }
        if !self.wm.tiled && !self.wm.mobile && !self.wm.windows[i].max {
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
        }
    }
    fn article(&mut self, a: Rect, t: Theme) {
        if self.notes.index {
            return self.note_index(a, t);
        }
        let i = self.selected;
        if self.posts.is_empty() {
            self.canvas.center(
                a,
                tr!("아직 글이 없습니다", "No posts yet"),
                16.,
                t.muted,
                false,
            );
            return;
        }
        let book = self.series.find(i);
        let toc = book.is_some()
            || self.posts[i]
                .blocks
                .iter()
                .any(|b| matches!(b.style, Style::Heading));
        let rail_width = (a.w * 0.26).clamp(204., 264.);
        let sidebar =
            toc && !self.reading.focus && a.w - 56. - rail_width - 32. >= 520. && a.h >= 500.;
        let pad = if sidebar {
            28.
        } else {
            (a.w * 0.05).clamp(16., 40.)
        };
        let rail = if sidebar { rail_width } else { 0. };
        let gap = if sidebar { 32. } else { 0. };
        let inner = (a.w - 2. * pad - rail - gap).min(735.);
        let x = a.x + (a.w - inner - rail - gap) * 0.5;
        if sidebar {
            self.notes.choosing = false;
        }
        let compact = a.h < 500.;
        let y = a.y + if compact { 61. } else { 74. };
        let pinned = self.marks[i];
        let b = r(x + inner - 40., y - 6., 42., 42.);
        self.add(
            Some(READER),
            b,
            Op::Pin(i),
            if pinned {
                tr!("책갈피 해제", "Remove bookmark")
            } else {
                tr!("책갈피 추가", "Bookmark")
            },
        );
        if self.hot(Op::Pin(i)) {
            self.canvas.panel(b, 10., t.hover);
        }
        if toc && !sidebar {
            let button = r(b.x - 77., b.y, 74., b.h);
            self.control_surface(button, Op::Outline, Tone::toggle(self.notes.choosing), t);
            for d in [-5., 0., 5.] {
                let y = button.y + b.h / 2. + d;
                self.canvas
                    .line(&[(button.x + 12., y), (button.x + 25., y)], 1.5, t.ink);
            }
            self.canvas.center(
                r(button.x + 26., button.y, 44., b.h),
                if self.notes.choosing {
                    tr!("닫기", "Close")
                } else {
                    tr!("목차", "Contents")
                },
                13.,
                t.ink,
                true,
            );
            self.add(
                Some(READER),
                button,
                Op::Outline,
                if self.notes.choosing {
                    tr!("목차 닫기", "Close contents")
                } else {
                    tr!("목차", "Contents")
                },
            );
        }
        let tools = b.x - if toc && !sidebar { 77. } else { 0. };
        self.read_button(
            r(tools - 47., b.y, 43., b.h),
            reading::Action::Options,
            "Aa",
            tr!("읽기 설정", "Reading settings"),
            t,
        );
        self.read_button(
            r(tools - 101., b.y, 50., b.h),
            reading::Action::Focus,
            if self.reading.focus {
                tr!("종료", "Exit")
            } else {
                tr!("집중", "Focus")
            },
            if self.reading.focus {
                tr!("집중 모드 종료", "Leave focus mode")
            } else {
                tr!("집중 모드", "Focus mode")
            },
            t,
        );
        let c = &mut self.canvas;
        bookmark(
            c,
            b.x + b.w / 2.,
            b.y + b.h / 2.,
            if pinned { t.accent } else { t.muted },
            pinned,
        );
        let title_space = tools - 110. - x;
        let inline = compact && title_space >= 320.;
        let post = &self.posts[i];
        c.title_line(
            if inline {
                r(x, b.y - 1., title_space, 17.)
            } else {
                r(x, y, title_space, 30.)
            },
            if title_space < 120. {
                &post.tag
            } else {
                &post.meta
            },
            if inline { 12. } else { SMALL },
            t.accent,
            true,
        );
        self.notes.headings.clear();
        let size = if compact {
            21.
        } else {
            (inner / 12.).clamp(18., 30.)
        };
        c.title_line(
            if inline {
                r(x, b.y + 17., title_space, 28.)
            } else {
                r(x, y + 33., inner, 40.)
            },
            &self.posts[i].title,
            size,
            t.ink,
            true,
        );
        let top = y + if inline { 47. } else { 79. };
        let footer = a.bottom() - 52.;
        let available = (footer - top - 10.).max(1.);
        self.reading.viewport = available;
        let fs = (if inner < 380. { 15. } else { 16. }) + self.reading.size as f32;
        let mut used = 0.;
        for (idx, block) in self.posts[i].blocks.iter().enumerate() {
            if matches!(block.style, Style::Heading) {
                self.notes.headings.push((idx, used));
            }
            let offset = self.scroll[i] - used;
            let mut area = r(x, top, inner, available);
            let height = match &block.style {
                Style::Image(image) => {
                    let height = inner * image.height() as f32 / image.width() as f32;
                    let region = r(x, top - offset, inner, height);
                    let start = top.max(region.y);
                    let end = area.bottom().min(region.bottom());
                    if end > start + 0.5 {
                        c.picture(
                            image,
                            region,
                            r(x, start, inner, end - start),
                            if start == region.y && end == region.bottom() {
                                RADIUS
                            } else {
                                0.
                            },
                        );
                    }
                    height
                }
                style => {
                    let (size, color, bold) = match style {
                        Style::Heading => (
                            fs + 4.,
                            if self.notes.highlight == Some(idx) {
                                t.accent
                            } else {
                                t.ink
                            },
                            true,
                        ),
                        Style::Code => {
                            area.x += 14.;
                            area.w -= 20.;
                            (fs - 1., t.accent, false)
                        }
                        Style::Link(_) => (fs, t.accent, true),
                        _ => (fs, t.ink, false),
                    };
                    let code = matches!(style, Style::Code);
                    let header = if code { 36. } else { 0. };
                    if code {
                        let cy = top - offset;
                        let start = cy.max(top);
                        let stop = (cy + 32.).min(area.bottom());
                        if stop > start {
                            c.panel(r(x, start, inner, stop - start), 7., t.head);
                        }
                        if cy >= top - 0.5 && cy + 31. <= area.bottom() {
                            c.text(r(x + 13., cy, inner - 96., 31.), "CODE", 11., t.muted, true);
                            let copy = r(x + inner - 80., cy, 80., 31.);
                            c.center(
                                copy,
                                if self.reading.copied == Some(idx) {
                                    tr!("복사됨", "Copied")
                                } else {
                                    tr!("복사", "Copy")
                                },
                                12.,
                                t.accent,
                                true,
                            );
                            self.hits.push(Hit {
                                area: copy,
                                win: Some(READER),
                                op: Op::Reading(reading::Action::Copy(idx)),
                                name: tr!("코드 복사", "Copy code"),
                            });
                        }
                    }
                    let height = header
                        + c.typeset(
                            area,
                            block.text.trim_end(),
                            size,
                            color,
                            bold,
                            false,
                            true,
                            offset - header,
                            self.reading.spacing(),
                            code.then_some(self.dark),
                        );
                    let start = top + (-offset).max(0.);
                    let end = top + (height - offset).min(available);
                    if end > start {
                        match style {
                            Style::Link(_) => {
                                self.hits.push(Hit {
                                    win: Some(READER),
                                    area: r(x, start, inner, end - start),
                                    op: Op::Link(idx),
                                    name: tr!("링크", "Link"),
                                });
                                if self.hover == Some(Op::Link(idx)) {
                                    c.panel(r(x, end - 1., inner, 1.), 0., t.accent);
                                }
                            }
                            Style::Code => c.panel(r(x, start, 3., end - start), 1., t.accent),
                            _ => {}
                        }
                    }
                    height
                }
            };
            used += height + BLOCK_GAP;
        }
        let related = reading::related(&self.posts, i);
        if !related.is_empty() {
            let y = top + used - self.scroll[i];
            if y >= top && y + 26. <= footer {
                c.text(
                    r(x, y, inner, 26.),
                    tr!("관련 글", "Related posts"),
                    14.,
                    t.muted,
                    true,
                );
            }
            used += 30.;
            for id in related {
                let row = r(x, top + used - self.scroll[i], inner, 37.);
                if row.y >= top - 0.5 && row.bottom() <= footer {
                    c.alpha(row, 10., t.head, 185);
                    c.title_line(row.inset(7.), &self.posts[id].title, 14., t.accent, true);
                    self.hits.push(Hit {
                        win: Some(READER),
                        op: Op::Result(id),
                        name: tr!("관련 글", "Related posts"),
                        area: row,
                    });
                }
                used += 43.;
            }
        }
        self.limit = (used - available).max(0.);
        // Re-anchor after a resize, including while the outline was open.
        let target = self
            .notes
            .highlight
            .and_then(|id| self.notes.headings.iter().find(|(idx, _)| *idx == id))
            .map_or(self.scroll[i], |(_, y)| *y)
            .min(self.limit);
        if self.scroll[i] != target {
            self.scroll[i] = target;
            self.dirty = true;
        }
        self.series.track(&self.posts[i], target, self.limit);
        if self.limit > 0. {
            let track = if sidebar {
                x + inner + 12.
            } else {
                a.right() - 11.
            };
            c.scroll_rail(r(track, top, 4., available), self.scroll[i], self.limit, t);
        }
        c.panel(r(x, footer, inner, 1.), 0., t.line);
        if self.limit > 0. && self.scroll[i] > 0. {
            c.panel(
                r(x, footer - 1., inner * self.scroll[i] / self.limit, 3.),
                1.5,
                t.accent,
            );
        }
        if inner > 370. {
            let percent = if self.limit > 0. {
                (self.scroll[i] * 100. / self.limit).round() as u32
            } else {
                100
            };
            c.center(
                r(x + inner * 0.5 + 44., footer + 5., 56., 42.),
                &format!("{percent}%"),
                12.,
                t.muted,
                true,
            );
        }
        let back = r(x + inner * 0.5 - 40., footer + 5., 80., 42.);
        self.add(
            Some(READER),
            back,
            Op::Notes,
            tr!("개발 글 목록", "Dev Notes"),
        );
        self.control_face(back, Op::Notes, tr!("글 목록", "Posts"), Tone::Normal, t);
        for n in [-1, 1] {
            let prev = n < 0;
            let label = if prev {
                tr!("이전 글", "Previous post")
            } else {
                tr!("다음 글", "Next post")
            };
            let a = r(
                if prev { x - 6. } else { x + inner - 80. },
                footer + 5.,
                86.,
                42.,
            );
            self.add(Some(READER), a, Op::Cycle(n), label);
            if self.hot(Op::Cycle(n)) {
                self.canvas.panel(a, 8., t.hover);
            }
            chevron(
                &mut self.canvas,
                a.x + if prev { 14. } else { 72. },
                a.y + a.h * 0.5,
                n as f32,
                t.muted,
            );
            self.canvas.center(a, label, SMALL, t.ink, true);
        }
        if sidebar || self.notes.choosing {
            let rows = (self.notes.headings.len()
                + 1
                + book.map_or(0, |k| self.series.books[k].ids.len() + 1))
                as f32;
            let w = if sidebar { rail } else { inner.min(284.) };
            let left = if sidebar {
                x + inner + gap
            } else {
                x + inner - w
            };
            let start = if sidebar { y } else { b.bottom() + 4. };
            let header = if sidebar { 44. } else { 8. };
            let h = (header + rows * 44. + 10.).min(a.bottom() - start - 14.);
            let panel = r(left, start, w, h);
            if sidebar {
                self.canvas.alpha(panel, 16., t.bg, 175);
                self.canvas.text(
                    r(left + 19., start + 5., w - 36., 36.),
                    tr!("목차", "Contents"),
                    14.,
                    t.ink,
                    true,
                );
            } else {
                self.add(
                    Some(READER),
                    r(x, start, inner, a.bottom() - start),
                    Op::Outline,
                    "",
                );
                self.canvas.shadow(panel, 16.);
                self.canvas.panel(panel, 16., t.bg);
            }
            self.add(Some(READER), panel, Op::None, "");
            self.note_choices(r(left + 8., start + header, w - 16., h - header - 8.), t);
        }
        if self.reading.options {
            self.read_options(
                r(x, b.bottom() + 4., inner, a.bottom() - b.bottom() - 6.),
                t,
            );
        }
    }
}
impl Desktop {
    fn console(&mut self, a: Rect) {
        let top = self.terminal.top.then(|| self.monitor_summary());
        if top.is_some() {
            self.add(
                Some(TERM),
                r(a.x + 12., a.bottom() - 47., a.w - 24., 36.),
                Op::Diagnostic(diagnostics::Action::ExitTop),
                tr!("top 종료", "Exit top"),
            );
        }
        let c = &mut self.canvas;
        c.panel(r(a.x, a.y + 50., a.w, a.h - 50.), WINDOW_RADIUS, 0x14142b);
        c.panel(r(a.x, a.y + 50., a.w, 24.), 0., 0x14142b);
        let sh = &mut self.terminal;
        let view = r(a.x + 17., a.y + 62., a.w - 34., a.h - 118.);
        let text = top.unwrap_or_else(|| sh.lines.join("\n"));
        let size = 14.;
        let measure = c.body(view, &text, size, 0xd4e3f8, false, f32::MAX);
        sh.limit = (measure - view.h).max(0.);
        sh.offset = sh.offset.min(sh.limit);
        c.body(view, &text, size, 0xd4e3f8, false, sh.limit - sh.offset);
        let line = if sh.top {
            tr!("top 종료  ·  q / Esc", "Exit top  ·  q / Esc").into()
        } else {
            format!("{}{}▏", sh.prompt(), sh.line)
        };
        let count = (view.w / 10.) as usize;
        let start = line.chars().count().saturating_sub(count);
        c.text(
            r(view.x, a.bottom() - 47., view.w, 34.),
            &line.chars().skip(start).collect::<String>(),
            15.,
            0xadadff,
            true,
        );
    }
    pub(super) fn readable(&self) -> String {
        if self.lock.active {
            return tr_fmt!(
                "잠금 화면 · {} {}",
                "Lock screen · {} {}",
                self.date,
                self.time
            );
        }
        if self.welcome {
            return tr!(
                "갈피 OS · 바탕화면 · 시작 안내는 Esc로 닫을 수 있습니다",
                "Galpi OS · Desktop · Press Esc to dismiss the welcome message"
            )
            .into();
        }
        if self.menu == 5 {
            return tr!("갈피 OS · 대시보드", "Galpi OS · Dashboard").into();
        }
        if self.menu == desk::EDIT {
            return tr!("바탕화면 위젯 편집", "Edit widgets").into();
        }
        if self.menu == overview::MENU {
            return tr_fmt!(
                "작업 공간 한눈에 보기 · {}",
                "Workspaces · {}",
                self.overview.name(self.wm.space)
            );
        }
        if self.menu == notifications::MENU {
            return tr_fmt!(
                "알림 센터 · 읽지 않은 알림 {}개",
                "Notifications · {} unread",
                self.inbox.unread()
            );
        }
        if self.menu == 1 {
            return self.search.summary();
        }
        if !self.wm.open(self.wm.front) {
            return tr_fmt!(
                "갈피 OS · {}",
                "Galpi OS · {}",
                self.overview.name(self.wm.space)
            );
        }
        match self.wm.front {
            READER if self.notes.index && self.notes.series != series::View::Off => {
                self.series.description(self.notes.series, &self.posts)
            }
            READER if self.notes.index => {
                let ids = self.dev_posts();
                if ids.is_empty() {
                    return if self.notes.topic.is_some() || !self.notes.query.is_empty() {
                        tr!("조건에 맞는 글이 없습니다", "No matching posts")
                    } else if self.notes.saved {
                        tr!("아직 책갈피가 없습니다", "No bookmarks yet")
                    } else {
                        tr!("아직 개발 글이 없습니다", "No posts yet")
                    }
                    .into();
                }
                ids.iter()
                    .map(|&i| self.posts[i].title.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            }
            GALLERY if self.gallery.albums.is_empty() => {
                tr!("아직 앨범이 없습니다", "No albums yet").into()
            }
            GALLERY
                if self.gallery.album.is_some()
                    && self.gallery.album().photos.is_empty()
                    && self.gallery.draft.is_none() =>
            {
                tr!("아직 사진이 없습니다", "No photos yet").into()
            }
            READER => self
                .posts
                .get(self.selected)
                .map(|p| p.source.clone())
                .unwrap_or_else(|| tr!("문서 없음", "No documents").into()),
            TIMELINE => self.timeline.summary(),
            PROJECTS => self.projects_description(),
            PROFILE => self.profile.description(),
            MUSIC if self.player.open => self.player.summary(),
            MUSIC => self.music.description(),
            TERM if self.terminal.top => self.monitor_summary(),
            TERM => format!(
                "{}\n{}{}",
                self.terminal.lines.join("\n"),
                self.terminal.prompt(),
                self.terminal.line
            ),
            MONITOR => self.diagnostic_summary(),
            id => app_names()[id].into(),
        }
    }
}
