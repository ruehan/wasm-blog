//! Queue and playback state live in the shell. File handles stay in the browser.
use super::*;
use Action::*;
use design::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Queue,
    Back,
    Import,
    Select(usize),
    Step(i32),
    Toggle,
    Clear,
    Page(usize),
}
#[derive(Default)]
pub(super) struct Player {
    pub open: bool,
    pub names: Vec<String>,
    index: usize,
    playing: bool,
    error: bool,
    command: i32,
    page: usize,
    seconds: u32,
    duration: u32,
}
impl Player {
    pub(super) fn summary(&self) -> String {
        let Some(name) = self.names.get(self.index) else {
            return tr!("빈 재생목록", "Empty playlist").into();
        };
        let state = if self.error {
            tr!("재생 오류", "Playback error")
        } else if self.playing {
            tr!("재생 중", "Playing")
        } else {
            tr!("일시 정지", "Pause")
        };
        tr_fmt!(
            "재생목록 {} / {} · {} · {}",
            "Playlist {} / {} · {} · {}",
            self.index + 1,
            self.names.len(),
            name,
            state
        )
    }
    fn play(&mut self, i: usize) {
        self.index = i;
        self.error = false;
        self.seconds = 0;
        self.duration = 0;
        self.command = i as i32 + 1;
        self.playing = true;
    }
}
#[wasm_bindgen]
impl Desktop {
    pub fn media_command(&mut self) -> i32 {
        std::mem::take(&mut self.player.command)
    }
    pub fn media_files(&mut self, raw: &str) {
        if self.kernel.info(MUSIC).is_none() {
            self.player.command = -4;
            return;
        }
        if let Ok(names) = serde_json::from_str::<Vec<String>>(raw)
            && !names.is_empty()
        {
            let was_empty = self.player.names.is_empty();
            self.player.names.extend(names);
            if was_empty {
                self.player.play(0);
            }
            self.invalidate();
        }
    }
    pub fn media_status(&mut self, index: usize, state: i32, current: f64, duration: f64) {
        let p = &mut self.player;
        if p.index != index || p.names.is_empty() {
            return;
        }
        let before = (p.seconds, p.duration, p.playing, p.error);
        p.seconds = current as u32;
        p.duration = duration as u32;
        p.playing = state == 1;
        p.error = state < 0;
        if state == 2 && index + 1 == p.names.len() {
            self.session_notice(
                toast::Kind::Info,
                MUSIC,
                tr!("재생목록이 끝났습니다", "End of playlist"),
                Op::Launch(MUSIC),
            );
        } else if state < 0 && !before.3 {
            self.session_notice(
                toast::Kind::Error,
                MUSIC,
                tr!("오디오를 재생할 수 없습니다", "Unable to play audio"),
                Op::Launch(MUSIC),
            );
        } else if state == 2 && index + 1 < p.names.len() {
            p.play(index + 1);
            self.invalidate();
        } else if before != (p.seconds, p.duration, p.playing, p.error)
            && (p.open || self.desk.music || before.2 != p.playing || before.3 != p.error)
        {
            self.invalidate();
        }
    }
}
impl Desktop {
    pub(super) fn player_action(&mut self, a: Action) {
        let p = &mut self.player;
        let n = p.names.len();
        match a {
            Queue => {
                p.open = true;
                self.launch(MUSIC);
            }
            Back => p.open = false,
            Import => p.command = -1,
            Select(i) if i < n => p.play(i),
            Step(d) if n > 0 => p.play((p.index as i32 + d).rem_euclid(n as i32) as usize),
            Toggle if n > 0 => {
                if p.error {
                    p.play(p.index)
                } else {
                    p.command = if p.playing { -2 } else { -3 };
                }
            }
            Clear => {
                *p = Player {
                    open: p.open,
                    command: -4,
                    ..Default::default()
                }
            }
            Page(i) => p.page = i,
            _ => (),
        }
        self.invalidate();
    }
    pub(super) fn player_button(
        &mut self,
        id: Option<usize>,
        b: Rect,
        a: Action,
        name: &'static str,
        t: Theme,
    ) {
        let op = Op::Player(a);
        self.control_face(b, op, name, Tone::Normal, t);
        self.add(id, b, op, name);
    }
    fn transport(&mut self, id: Option<usize>, b: Rect, t: Theme) {
        let w = b.w / 3.;
        for (i, act) in [Step(-1), Toggle, Step(1)].into_iter().enumerate() {
            let op = Op::Player(act);
            let area = r(b.x + w * i as f32, b.y, w, b.h);
            let (x, y) = (area.x + w / 2., area.y + area.h / 2.);
            let active = act == Toggle;
            let pause = active && self.player.playing;
            let radius = (w * 0.44).min(b.h * 0.46);
            if self.hot_at(op, area) || active {
                self.canvas.circle(x, y, radius, t.selected);
            }
            let k = (radius / 14.).min(1.);
            let fg = if active { t.accent } else { t.ink };
            if pause {
                for dx in [-3., 3.] {
                    self.canvas.line(
                        &[(x + dx * k, y - 6. * k), (x + dx * k, y + 6. * k)],
                        2.8 * k,
                        fg,
                    );
                }
            } else {
                let d = if i == 0 { -k } else { k };
                let mut path = tiny_skia::PathBuilder::new();
                path.move_to(x - 4. * d, y - 6. * k);
                path.line_to(x + 5. * d, y);
                path.line_to(x - 4. * d, y + 6. * k);
                path.close();
                self.canvas.fill(&path.finish().unwrap(), fg, 255);
                if !active {
                    self.canvas.line(
                        &[(x + 6. * d, y - 6. * k), (x + 6. * d, y + 6. * k)],
                        1.8 * k,
                        fg,
                    );
                }
            }
            self.add(
                id,
                area,
                op,
                match i {
                    0 => tr!("이전 곡", "Previous track"),
                    2 => tr!("다음 곡", "Next track"),
                    _ if pause => tr!("일시 정지", "Pause"),
                    _ => tr!("재생", "Play"),
                },
            );
        }
    }
    pub(super) fn player_widget(&mut self, b: Rect, t: Theme) {
        let p = &self.player;
        let tall = b.h > 230.;
        let d = if tall {
            (b.h - 146.).min(b.w - 38.).min(180.)
        } else {
            46.
        };
        let mid = b.y + b.h / 2.;
        let art = if tall {
            r(b.x + (b.w - d) / 2., mid - d / 2. - 56., d, d)
        } else {
            r(b.x + 12., mid - 57., d, d)
        };
        music::sleeve(&mut self.canvas, art, p.index % 6);
        let (x, y) = if tall {
            (b.x + 14., art.bottom() + 8.)
        } else {
            (art.right() + 9., art.y)
        };
        let w = b.right() - x - 12.;
        self.canvas.title_line(
            r(x, y, w, 20.),
            &format!(
                "{} · {}/{}",
                if p.error {
                    tr!("재생 오류", "Playback error")
                } else if p.playing {
                    tr!("재생 중", "Playing")
                } else {
                    tr!("일시 정지", "Pause")
                },
                p.index + 1,
                p.names.len()
            ),
            12.,
            t.accent,
            true,
        );
        self.canvas
            .title_line(r(x, y + 21., w, 25.), &p.names[p.index], 15., t.ink, true);
        let track = r(b.x + 14., y + 58., b.w - 28., 4.);
        self.canvas.panel(track, 2., t.line);
        if p.duration > 0 && p.seconds > 0 {
            self.canvas.panel(
                r(
                    track.x,
                    track.y,
                    track.w * (p.seconds as f32 / p.duration as f32).min(1.),
                    4.,
                ),
                2.,
                t.accent,
            );
        }
        self.add(
            None,
            b,
            Op::Player(Queue),
            tr!("재생목록 열기", "Open playlist"),
        );
        let width = (b.w - 20.).min(196.);
        self.transport(
            None,
            r(b.x + (b.w - width) / 2., track.bottom() + 6., width, 46.),
            t,
        );
    }
    pub(super) fn mini_player(&mut self, b: Rect, t: Theme) {
        let w = b.w.min(112.);
        if b.w > 155. {
            let text = r(b.x + 6., b.y, b.w - w - 8., b.h);
            self.canvas.title_line(
                text,
                &self.player.names[self.player.index],
                12.,
                t.ink,
                true,
            );
            self.add(
                None,
                text,
                Op::Player(Queue),
                tr!("재생목록 열기", "Open playlist"),
            );
        }
        self.transport(None, r(b.right() - w, b.y, w, b.h), t);
    }
    pub(super) fn player_window(&mut self, b: Rect, t: Theme) {
        let id = Some(MUSIC);
        self.player_button(id, r(b.x, b.y, 60., 35.), Back, tr!("돌아가기", "Back"), t);
        self.player_button(
            id,
            r(b.right() - 94., b.y, 94., 35.),
            Import,
            tr!("음원 추가", "Add audio"),
            t,
        );
        let n = self.player.names.len();
        if n == 0 {
            self.canvas.center(
                r(b.x, b.y + 46., b.w, b.h - 72.),
                tr!(
                    "이 기기에서 오디오 파일을 선택하세요",
                    "Choose audio files on this device."
                ),
                14.,
                t.ink,
                true,
            );
            self.canvas.center(
                r(b.x, b.bottom() - 40., b.w, 36.),
                tr!(
                    "음악 앱을 닫으면 재생목록이 비워집니다",
                    "Closing Music clears the playlist."
                ),
                12.,
                t.muted,
                false,
            );
            return;
        }
        self.player_button(
            id,
            r(b.right() - 166., b.y, 68., 35.),
            Clear,
            tr!("비우기", "Clear"),
            t,
        );
        let short = b.h < 255.;
        let y = b.y + 43.;
        let now = r(b.x, y, b.w, if short { 44. } else { 89. });
        self.canvas.alpha(now, 14., t.bg, 184);
        let cw = (b.w * 0.4).clamp(92., 150.);
        let x = if b.w > 450. && !short {
            music::sleeve(
                &mut self.canvas,
                r(b.x + 12., y + 12., 65., 65.),
                self.player.index % 6,
            );
            b.x + 91.
        } else {
            b.x + 12.
        };
        let w = b.right() - cw - x - 12.;
        let p = &self.player;
        self.canvas.title_line(
            r(x, y + if short { 3. } else { 12. }, w, 35.),
            if p.error {
                tr!("재생 실패", "Playback failed")
            } else {
                &p.names[p.index]
            },
            15.,
            t.ink,
            true,
        );
        if !short {
            let time = |s: u32| format!("{}:{:02}", s / 60, s % 60);
            self.canvas.text(
                r(x, y + 45., w, 23.),
                &format!("{} / {}", time(p.seconds), time(p.duration)),
                12.,
                t.muted,
                false,
            );
            self.canvas.panel(r(x, y + 72., w, 3.), 1., t.line);
            if p.duration > 0 {
                self.canvas.panel(
                    r(
                        x,
                        y + 72.,
                        w * (p.seconds as f32 / p.duration as f32).min(1.),
                        3.,
                    ),
                    1.,
                    t.accent,
                );
            }
        }
        self.transport(
            id,
            r(b.right() - cw - 6., y + (now.h - 40.) / 2., cw, 40.),
            t,
        );
        let top = now.bottom() + 6.;
        let per = (((b.bottom() - top - 35.) / 40.) as usize).max(1);
        let pages = n.div_ceil(per);
        let page = self.player.page.min(pages - 1);
        for i in (page * per..n).take(per) {
            let a = r(b.x, top + (i % per) as f32 * 40., b.w, 37.);
            let op = Op::Player(Select(i));
            if i == self.player.index || self.hot(op) {
                self.canvas.alpha(a, 10., t.selected, 170);
            }
            self.canvas.center(
                r(a.x, a.y, 44., 37.),
                &format!("{:02}", i + 1),
                12.,
                t.accent,
                true,
            );
            self.canvas.title_line(
                r(a.x + 45., a.y, a.w - 58., 37.),
                &self.player.names[i],
                13.,
                t.ink,
                i == self.player.index,
            );
            self.add(id, a, op, tr!("곡 선택", "Choose track"));
        }
        let y = b.bottom() - 32.;
        self.canvas.text(
            r(b.x, y, b.w - 121., 32.),
            &tr_fmt!("재생목록  ·  {n}곡", "Playlist · {n} tracks"),
            13.,
            t.muted,
            true,
        );
        if page > 0 {
            self.player_button(
                id,
                r(b.right() - 116., y, 55., 32.),
                Page(page - 1),
                tr!("이전", "Prev"),
                t,
            );
        }
        if page + 1 < pages {
            self.player_button(
                id,
                r(b.right() - 55., y, 55., 32.),
                Page(page + 1),
                tr!("다음", "Next"),
                t,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advance_once_ignore_old_track_and_release_on_close() {
        let mut os = Desktop::new("/", &[], true);
        os.launch(MUSIC);
        os.media_files(r#"["first","second"]"#);
        assert_eq!(os.media_command(), 1);
        os.media_status(0, 2, 4., 4.);
        assert_eq!(os.media_command(), 2);
        os.media_status(0, -1, 0., 0.);
        assert!(!os.player.error);
        os.media_status(1, 2, 4., 4.);
        assert_eq!(os.media_command(), 0);
        assert!(!os.player.playing);
        os.stop(MUSIC);
        assert_eq!(os.media_command(), -4);
        assert!(os.player.names.is_empty());
    }
}
