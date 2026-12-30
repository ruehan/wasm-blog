//! Process lifecycle and renderer telemetry for the task manager.
use super::*;
use Action::*;
use design::*;
use std::collections::VecDeque;

const HISTORY: usize = 30;

pub(super) fn memory_kib() -> usize {
    #[cfg(target_arch = "wasm32")]
    {
        core::arch::wasm32::memory_size(0) * 64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Filter(bool),
    Page(usize),
    Start(usize),
    Ask(usize, bool),
    Confirm,
    Cancel,
}
impl Action {
    pub(super) fn label(self, name: &str) -> String {
        match self {
            Start(i) | Ask(i, _) => format!("{} {name}", app_names()[i]),
            _ => name.to_owned(),
        }
    }
}

#[derive(Default)]
pub(super) struct Monitor {
    pub frames: u32,
    pub fps: u32,
    sampling: bool,
    last_ms: f64,
    last_events: u64,
    history: VecDeque<[f32; 3]>,
    page: usize,
    running_only: bool,
    confirm: Option<(usize, u64, bool)>,
}
impl Monitor {
    pub fn frame(&mut self) {
        // Ignore refreshes requested exclusively by telemetry.
        if !std::mem::take(&mut self.sampling) {
            self.frames += 1;
        }
    }
    pub fn cancel(&mut self) {
        self.confirm = None;
    }
    pub fn reset_view(&mut self) {
        self.page = 0;
        self.running_only = false;
        self.confirm = None;
    }
    fn sample(&mut self, now: f64, events: u64) -> bool {
        let elapsed = now - self.last_ms;
        if elapsed <= 0. || !elapsed.is_finite() {
            return false;
        }
        self.last_ms = now;
        let count = events.saturating_sub(self.last_events);
        self.last_events = events;
        let frames = std::mem::take(&mut self.frames);
        let old = self.fps;
        // Do not splice measurements across background tab suspension.
        if elapsed > 2500. {
            self.history.clear();
            self.fps = 0;
        } else {
            let seconds = elapsed / 1000.;
            self.fps = (frames as f64 / seconds).round() as u32;
            if self.history.len() == HISTORY {
                self.history.pop_front();
            }
            self.history.push_back([
                memory_kib() as f32 / 1024.,
                self.fps as f32,
                (count as f64 / seconds) as f32,
            ]);
        }
        old != self.fps
    }
}
#[wasm_bindgen]
impl Desktop {
    pub fn widget_sample(&mut self, now: f64) -> bool {
        let changed = self.monitor.sample(now, self.kernel.events);
        self.sample_rendering();
        if self.lock.active
            || self.menu != 0
            || !(self.wm.visible(MONITOR)
                || self.wm.visible(TERM) && self.terminal.top
                || self.desk.monitor && changed)
        {
            return false;
        }
        self.monitor.sampling = !self.dirty && !self.animating;
        self.invalidate();
        true
    }
}

pub(super) fn duration(secs: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs / 60) % 60,
        secs % 60
    )
}
impl Desktop {
    pub(super) fn renderer(&self) -> &'static str {
        if self.canvas.gpu.is_some() {
            "WebGPU"
        } else {
            "Canvas 2D"
        }
    }
    pub(super) fn monitor_summary(&self) -> String {
        let now = kernel::now_ms();
        let mut summary = format!(
            "{} · {} FPS · Wasm {:.1} MiB",
            self.renderer(),
            self.monitor.fps,
            memory_kib() as f32 / 1024.
        );
        for (id, name) in app_names().iter().enumerate() {
            if let Some((pid, bytes, events)) = self.kernel.info(id) {
                summary.push_str(&tr_fmt!(
                    "\n{name} PID {pid} · {} KiB · 이벤트 {events} · {}",
                    "\n{name} PID {pid} · {} KiB · events {events} · {}",
                    bytes / 1024,
                    duration(self.kernel.uptime(id, now).unwrap())
                ));
            }
        }
        summary
    }
    pub(super) fn monitor_action(&mut self, a: Action) {
        let pending = self.monitor.confirm.take();
        match a {
            Filter(running) => {
                self.monitor.running_only = running;
                self.monitor.page = 0;
            }
            Page(p) => self.monitor.page = p,
            Start(id) if self.kernel.info(id).is_none() => {
                self.dispatch(MONITOR, abi::CONTROL, id as i32)
            }
            Ask(id, restart) => {
                if let Some((pid, ..)) = self.kernel.info(id) {
                    self.monitor.confirm = Some((id, pid, restart));
                }
            }
            Confirm => {
                if let Some((id, pid, restart)) = pending
                    && self.kernel.info(id).is_some_and(|info| info.0 == pid)
                {
                    self.dispatch(
                        MONITOR,
                        if restart { abi::RESTART } else { abi::CONTROL },
                        id as i32,
                    );
                }
            }
            _ => {}
        }
        self.invalidate();
    }

    fn monitor_button(&mut self, b: Rect, a: Action, name: &'static str, active: bool, t: Theme) {
        self.monitor_control(b, Op::Monitor(a), name, active, t);
    }
    pub(super) fn monitor_control(
        &mut self,
        b: Rect,
        op: Op,
        name: &'static str,
        active: bool,
        t: Theme,
    ) {
        let tone = if matches!(op, Op::Monitor(Ask(_, false) | Confirm)) {
            Tone::Danger
        } else {
            Tone::toggle(active)
        };
        self.control_face(b, op, name, tone, t);
        self.add(Some(MONITOR), b, op, name);
    }

    fn graph(&mut self, b: Rect, index: usize, t: Theme) {
        let (name, value, color) = match index {
            0 => (
                tr!("Wasm 메모리", "Wasm memory"),
                format!("{:.1} MiB", memory_kib() as f32 / 1024.),
                t.accent,
            ),
            1 => (
                tr!("렌더링", "Render"),
                format!("{} FPS", self.monitor.fps),
                if self.dark { 0x5ceac6 } else { 0x008873 },
            ),
            _ => (
                tr!("앱 이벤트", "App events"),
                self.monitor
                    .history
                    .back()
                    .map_or_else(|| "—".into(), |v| format!("{:.1} /s", v[2])),
                if self.dark { 0xd6afff } else { 0x7853cb },
            ),
        };
        let c = &mut self.canvas;
        c.alpha(b, 17., t.bg, 174);
        c.reflection(b, 17., self.dark);
        let pad = if b.w > 160. { 16. } else { 9. };
        let compact = b.h < 88.;
        let large = if b.w > 180. {
            24.
        } else if b.w > 114. {
            18.
        } else {
            14.
        };
        c.text(
            r(b.x + pad, b.y + 6., b.w - 2. * pad, 21.),
            name,
            if b.w < 115. { 11. } else { 13. },
            t.muted,
            true,
        );
        c.title_line(
            r(b.x + pad, b.y + 25., b.w - pad - 3., large + 7.),
            &value,
            large,
            t.ink,
            true,
        );
        let g = r(
            b.x + pad,
            b.y + if compact { 49. } else { 60. },
            b.w - 2. * pad,
            b.h - if compact { 59. } else { 73. },
        );
        if g.h < 6. {
            return;
        }
        for frac in [0., 0.5, 1.] {
            c.alpha(r(g.x, g.y + g.h * frac, g.w, 1.), 0., t.ink, 22);
        }
        let values = &self.monitor.history;
        if values.is_empty() {
            return;
        }
        if b.w >= 210. && index == 1 && self.monitor.fps == 0 {
            c.text(
                r(b.right() - 65., b.y + 7., 56., 20.),
                tr!("유휴 상태", "Idle"),
                11.,
                t.muted,
                false,
            );
        }
        let max = values.iter().map(|s| s[index]).fold(1_f32, f32::max) * 1.12;
        let points: Vec<_> = values
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let x = g.right()
                    - (values.len() - 1 - i) as f32 * g.w / (values.len().max(2) - 1) as f32;
                (x, g.bottom() - s[index] / max * g.h)
            })
            .collect();
        if points.len() > 1 {
            let mut path = tiny_skia::PathBuilder::new();
            path.move_to(points[0].0, g.bottom());
            for &(x, y) in &points {
                path.line_to(x, y);
            }
            path.line_to(g.right(), g.bottom());
            path.close();
            if let Some(path) = path.finish() {
                c.fill(&path, color, 28);
            }
            c.line(&points, 1.8, color);
        }
        let &(x, y) = points.last().unwrap();
        c.circle(x, y, 3.2, color);
    }

    pub(super) fn monitor_window(&mut self, frame: Rect, t: Theme) {
        let a = frame.inset(if frame.w >= 640. { 20. } else { 10. });
        let narrow = a.w < 560.;
        let tiny = a.w < 350.;
        if self.diagnostic_tabs(a, t) {
            return;
        }
        let now = kernel::now_ms();
        let mut ids: Vec<_> = (0..N)
            .filter(|&id| id != STUDIO || self.studio_active)
            .filter(|&i| !self.monitor.running_only || self.kernel.info(i).is_some())
            .collect();
        ids.sort_by_key(|&i| self.kernel.info(i).is_none());
        let count = ids
            .iter()
            .filter(|&&i| self.kernel.info(i).is_some())
            .count();
        let mut y = a.y + 46.;
        if a.h >= 300. {
            let gap = if narrow { 6. } else { 12. };
            let n = if tiny { 2 } else { 3 };
            let w = (a.w - gap * (n - 1) as f32) / n as f32;
            let h = (a.h * 0.21).clamp(74., 136.);
            for i in 0..n {
                self.graph(r(a.x + i as f32 * (w + gap), y, w, h), i, t);
            }
            y += h + if narrow { 10. } else { 18. };
        }
        if a.w >= 640. && !self.monitor.history.is_empty() && a.h >= 300. {
            self.canvas.text(
                r(a.x + 145., y, a.w - 300., 36.),
                &tr_fmt!(
                    "최근 {}초  ·  1초 간격",
                    "Last {}s · 1s intervals",
                    self.monitor.history.len()
                ),
                12.,
                t.muted,
                false,
            );
        }
        let current = self.monitor.running_only;
        let filter_w = if tiny { 52. } else { 65. };
        self.canvas.text(
            r(a.x + 4., y, a.w - filter_w * 2. - 12., 36.),
            &tr_fmt!("프로세스  {count} / {N}", "Processes  {count} / {N}"),
            if tiny { 13. } else { 16. },
            t.ink,
            true,
        );
        for (i, label) in [tr!("전체", "All"), tr!("실행 중", "Running")]
            .into_iter()
            .enumerate()
        {
            self.monitor_button(
                r(
                    a.right() - (2 - i) as f32 * (filter_w + 4.),
                    y,
                    filter_w,
                    34.,
                ),
                Filter(i == 1),
                label,
                current == (i == 1),
                t,
            );
        }
        y += 42.;
        let cols = if a.w >= 700. {
            [0.01, 0.25, 0.39, 0.49, 0.64, 0.74]
        } else {
            [0.01, 0.26, 0.26, 0.38, 0.54, 0.65]
        };
        let actions = if narrow { 108. } else { 119. };
        let span = a.w - actions;
        if !narrow {
            for (j, name) in [
                tr!("앱", "App"),
                tr!("상태", "Status"),
                "PID",
                tr!("메모리", "Memory"),
                tr!("이벤트", "Events"),
                tr!("실행 시간", "Uptime"),
            ]
            .into_iter()
            .enumerate()
            {
                if j == 1 && a.w < 700. {
                    continue;
                }
                self.canvas.text(
                    r(a.x + cols[j] * span + 6., y, 92., 26.),
                    name,
                    12.,
                    t.muted,
                    true,
                );
            }
            y += 29.;
        }
        let min_h = if narrow { 66. } else { 42. };
        let available = a.bottom() - y;
        let paged = available < ids.len() as f32 * min_h;
        let space = available - if paged { 38. } else { 0. };
        let per = ((space / min_h) as usize).max(1);
        let pages = ids.len().div_ceil(per).max(1);
        let page = self.monitor.page.min(pages - 1);
        self.monitor.page = page;
        let step = (space / per as f32).min(if narrow { 78. } else { 58. });
        for (row, &id) in ids.iter().skip(page * per).take(per).enumerate() {
            let b = r(a.x, y + step * row as f32, a.w, step);
            self.process_row(id, b, cols, span, now, t);
        }
        if pages > 1 {
            let x = a.x + a.w / 2.;
            let y = a.bottom() - 34.;
            self.canvas.center(
                r(x - 30., y, 60., 34.),
                &format!("{} / {}", page + 1, pages),
                13.,
                t.ink,
                true,
            );
            if page > 0 {
                self.monitor_button(
                    r(x - 83., y, 46., 34.),
                    Page(page - 1),
                    tr!("이전", "Prev"),
                    false,
                    t,
                );
            }
            if page + 1 < pages {
                self.monitor_button(
                    r(x + 37., y, 46., 34.),
                    Page(page + 1),
                    tr!("다음", "Next"),
                    false,
                    t,
                );
            }
        }
    }

    fn process_row(&mut self, id: usize, b: Rect, cols: [f32; 6], span: f32, now: f64, t: Theme) {
        let info = self.kernel.info(id);
        let narrow = b.w < 560.;
        let tiny = b.w < 370.;
        let cy = b.y + b.h / 2.;
        let x = b.x + 6.;
        let button = |right: f32, width: f32| r(b.right() - right, cy - 17., width, 34.);
        self.canvas.alpha(r(b.x, b.y, b.w, 1.), 0., t.ink, 23);
        if let Some((app, pid, restart)) = self.monitor.confirm
            && app == id
            && info.is_some_and(|v| v.0 == pid)
        {
            self.canvas.alpha(b.inset(1.), 12., t.selected, 184);
            let question = if restart {
                tr!("재시작", "Restart")
            } else {
                tr!("종료", "Exit")
            };
            let draft = match id {
                GALLERY => self.gallery.draft.is_some(),
                MUSIC => self.music.editing(),
                TERM => !self.terminal.line.is_empty(),
                _ => false,
            };
            let label = if draft {
                tr_fmt!("입력 삭제 후 {question}?", "Discard input and {question}?")
            } else {
                format!("{} {question}?", app_names()[id])
            };
            self.canvas
                .title_line(r(x + 4., b.y, span - 14., b.h), &label, 14., t.ink, true);
            self.monitor_button(button(106., 48.), Cancel, tr!("취소", "Cancel"), false, t);
            self.monitor_button(button(54., 52.), Confirm, tr!("확인", "Confirm"), false, t);
            return;
        }
        let status = if self.kernel.failed[id] {
            tr!("오류", "Error")
        } else if info.is_none() {
            tr!("종료됨", "Stopped")
        } else if self.wm.windows[id].state == State::Hidden {
            tr!("최소화", "Minimized")
        } else if self.wm.windows[id].space != self.wm.space {
            tr!("다른 공간", "Other space")
        } else {
            tr!("실행 중", "Running")
        };
        let line = info.map(|(pid, bytes, events)| {
            [
                pid.to_string(),
                format!("{} KiB", bytes / 1024),
                events.to_string(),
                duration(self.kernel.uptime(id, now).unwrap()),
            ]
        });
        let left = if narrow { x } else { x + cols[0] * span };
        self.canvas.icon(id, left + 13., cy, 26.);
        if narrow {
            let label = match &line {
                Some(v) if b.w >= 340. => format!("{}    PID {}", app_names()[id], v[0]),
                _ => app_names()[id].into(),
            };
            self.canvas.title_line(
                r(left + 34., cy - 24., span - 42., 23.),
                &label,
                13.,
                t.ink,
                true,
            );
            let detail = match line {
                Some(v) if b.w < 340. => format!("#{}  {}  {}", v[0], v[1], v[3]),
                Some(v) => tr_fmt!(
                    "{}   ·   {}건   ·   {}",
                    "{}   ·   {}   ·   {}",
                    v[1],
                    v[2],
                    v[3]
                ),
                None => status.into(),
            };
            self.canvas.title_line(
                r(left + 34., cy, span - 38., 21.),
                &detail,
                if tiny { 11. } else { 12. },
                t.muted,
                false,
            );
        } else {
            self.canvas.title_line(
                r(left + 34., b.y, (cols[1] - cols[0]) * span - 35., b.h),
                app_names()[id],
                13.,
                t.ink,
                true,
            );
            if b.w >= 700. {
                let sx = x + cols[1] * span;
                self.canvas.circle(
                    sx + 3.,
                    cy,
                    3.,
                    if info.is_some() { 0x15ac82 } else { t.muted },
                );
                self.canvas.text(
                    r(sx + 12., b.y, cols[2] * span - cols[1] * span - 11., b.h),
                    status,
                    12.,
                    t.muted,
                    false,
                );
            }
            if let Some(values) = line {
                for (i, v) in values.iter().enumerate() {
                    let dx = cols[i + 2];
                    let width = (cols.get(i + 3).copied().unwrap_or(1.) - dx) * span - 4.;
                    self.canvas
                        .title_line(r(x + span * dx, b.y, width, b.h), v, 12., t.ink, false);
                }
            } else if b.w < 700. {
                self.canvas.text(
                    r(x + span * cols[2], b.y, 84., b.h),
                    status,
                    12.,
                    t.muted,
                    false,
                );
            }
        }
        if info.is_some() {
            self.monitor_button(
                button(106., 57.),
                Ask(id, true),
                tr!("재시작", "Restart"),
                false,
                t,
            );
            self.monitor_button(
                button(45., 44.),
                Ask(id, false),
                tr!("종료", "Exit"),
                false,
                t,
            );
        } else {
            self.monitor_button(button(58., 57.), Start(id), tr!("실행", "Run"), false, t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_uses_elapsed_time_and_excludes_meter_frames() {
        let mut m = Monitor {
            frames: 48,
            ..Default::default()
        };
        assert!(m.sample(1200., 12));
        assert_eq!(m.fps, 40);
        assert_eq!(m.history[0][2], 10.);
        for n in 1..40 {
            m.sampling = true;
            m.frame();
            m.sample(1200. + n as f64 * 1000., 12);
        }
        assert_eq!(m.history.len(), HISTORY);
        assert_eq!(m.fps, 0);
        assert_eq!(m.history.back().unwrap()[2], 0.);
        m.sample(48000., 22);
        assert!(m.history.is_empty());
        assert_eq!(duration(3671), "01:01:11");
    }

    #[test]
    fn restart_preserves_hidden_window_and_replaces_only_its_guest() {
        let mut os = Desktop::new("/", &[], true);
        os.resize(1280., 800., 1.);
        os.launch(TERM);
        os.wm.hide(TERM, false);
        os.launch(MONITOR);
        let old = os.kernel.info(TERM).unwrap().0;
        let monitor = os.kernel.info(MONITOR).unwrap().0;
        os.monitor_action(Ask(TERM, true));
        os.monitor_action(Cancel);
        assert_eq!(os.kernel.info(TERM).unwrap().0, old);
        os.monitor_action(Ask(TERM, true));
        os.monitor_action(Confirm);
        assert!(os.kernel.info(TERM).unwrap().0 > old);
        assert_eq!(os.kernel.info(MONITOR).unwrap().0, monitor);
        assert_eq!(os.wm.front, MONITOR);
        assert_eq!(os.wm.windows[TERM].state, State::Hidden);
        os.monitor_action(Ask(TERM, false));
        os.monitor_action(Confirm);
        assert!(os.kernel.info(TERM).is_none());
        assert_eq!(os.wm.windows[TERM].state, State::Closed);
    }

    #[test]
    fn stale_confirmation_cannot_stop_replacement() {
        let mut os = Desktop::new("/", &[], true);
        os.launch(TERM);
        os.launch(MONITOR);
        os.monitor_action(Ask(TERM, false));
        os.stop(TERM);
        os.launch(TERM);
        let pid = os.kernel.info(TERM).unwrap().0;
        os.monitor_action(Confirm);
        assert_eq!(os.kernel.info(TERM).unwrap().0, pid);
    }

    #[test]
    fn refresh_is_limited_to_visible_monitor() {
        let mut os = Desktop::new("/", &[], true);
        os.resize(1440., 900., 1.);
        assert!(os.key("4", true));
        os.frame(0.);
        os.frame(16.);
        assert!(os.widget_sample(1000.));
        os.wm.hide(MONITOR, false);
        assert!(!os.widget_sample(2000.));
        os.wm.show(MONITOR);
        os.lock_screen();
        assert!(!os.widget_sample(3000.));
    }
}
