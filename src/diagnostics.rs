//! Session-only telemetry. Record operations, never document contents or shell input.
use super::*;
use Action::*;
use design::*;
use std::collections::VecDeque;

const LIMIT: usize = 256;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Kernel,
    Process,
    Ipc,
    Render,
}
impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Kernel => tr!("커널", "Kernel"),
            Self::Process => tr!("앱", "App"),
            Self::Ipc => "IPC",
            Self::Render => tr!("렌더링", "Render"),
        }
    }
}
#[derive(Clone)]
struct Record {
    time: String,
    kind: Kind,
    text: String,
}
impl Record {
    fn line(&self) -> String {
        format!("{}  [{}]  {}", self.time, self.kind.label(), self.text)
    }
}
pub(super) struct Journal {
    start: f64,
    entries: VecDeque<Record>,
}
impl Journal {
    pub fn boot() -> Self {
        let mut j = Self {
            start: kernel::now_ms(),
            entries: VecDeque::new(),
        };
        j.record(
            Kind::Kernel,
            tr_fmt!(
                "Galpi OS {} · 커널 시작",
                "Galpi OS {} · Kernel started",
                env!("CARGO_PKG_VERSION")
            ),
        );
        j
    }
    pub fn uptime(&self) -> String {
        monitor::duration(((kernel::now_ms() - self.start) / 1000.) as u64)
    }
    pub fn record(&mut self, kind: Kind, text: String) {
        if self.entries.len() == LIMIT {
            self.entries.pop_front();
        }
        self.entries.push_back(Record {
            time: self.uptime(),
            kind,
            text,
        });
    }
    pub fn ipc(&mut self, from: usize, to: usize, file: usize) {
        self.record(
            Kind::Ipc,
            format!("{} → {} · OPEN #{file}", app_names()[from], app_names()[to]),
        );
    }
    pub fn dump(&self, q: &str) -> String {
        let q = q.to_lowercase();
        let logs = self
            .entries
            .iter()
            .map(Record::line)
            .filter(|s| s.to_lowercase().contains(&q))
            .collect::<Vec<_>>();
        if logs.is_empty() {
            tr!("일치하는 로그가 없습니다", "No matching logs").into()
        } else {
            logs.join("\n")
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Tab(usize),
    Filter(Option<Kind>),
    Search,
    Clear,
    Pause,
    Page(usize),
    ExitTop,
}
#[derive(Default)]
struct CircuitSample {
    fps: f64,
    simulation: f64,
    gpu: f64,
    calls: u32,
    triangles: u32,
}
#[derive(Default)]
pub(super) struct Diagnostics {
    pub dpr: f32,
    pub editing: bool,
    webgpu: bool,
    tab: usize,
    filter: Option<Kind>,
    query: String,
    page: usize,
    paused: Option<VecDeque<Record>>,
    renderer: &'static str,
    frames: u32,
    total: f64,
    peak: f64,
    circuit: CircuitSample,
}
impl Diagnostics {
    pub fn reboot(&mut self) {
        *self = Self {
            webgpu: self.webgpu,
            dpr: self.dpr,
            ..Default::default()
        };
    }
    pub fn reset_view(&mut self) {
        self.tab = 0;
        self.filter = None;
        self.query.clear();
        self.editing = false;
        self.page = 0;
        self.paused = None;
    }
    pub fn measure(&mut self, ms: f64) {
        self.frames += 1;
        self.total += ms;
        self.peak = self.peak.max(ms);
    }
    fn logs<'a>(&'a self, j: &'a Journal) -> Vec<&'a Record> {
        let q = self.query.to_lowercase();
        self.paused
            .as_ref()
            .unwrap_or(&j.entries)
            .iter()
            .rev()
            .filter(|e| {
                self.filter.is_none_or(|k| k == e.kind)
                    && (q.is_empty() || e.line().to_lowercase().contains(&q))
            })
            .collect()
    }
}
#[wasm_bindgen]
impl Desktop {
    pub fn circuit_sample(
        &mut self,
        fps: f64,
        simulation: f64,
        gpu: f64,
        calls: u32,
        triangles: u32,
    ) {
        self.diagnostics.circuit = CircuitSample {
            fps,
            simulation,
            gpu,
            calls,
            triangles,
        };
    }
    pub fn webgpu_api(&mut self, available: bool) {
        self.diagnostics.webgpu = available;
    }
}
impl Desktop {
    pub(super) fn sample_rendering(&mut self) {
        let renderer = self.renderer();
        let d = &mut self.diagnostics;
        if d.renderer != renderer {
            d.renderer = renderer;
            self.kernel.journal.record(
                Kind::Render,
                tr_fmt!("{renderer} 활성화", "{renderer} enabled"),
            );
        }
        if d.frames > 0 && self.monitor.fps > 0 {
            self.kernel.journal.record(
                Kind::Render,
                tr_fmt!(
                    "{renderer} · {} FPS · 프레임 준비 평균 {:.1} ms · 최대 {:.1} ms",
                    "{renderer} · {} FPS · avg {:.1} ms · peak {:.1} ms",
                    self.monitor.fps,
                    d.total / d.frames as f64,
                    d.peak
                ),
            );
        }
        d.frames = 0;
        d.total = 0.;
        d.peak = 0.;
    }
    pub(super) fn memory_report(&self) -> String {
        let bytes: usize = (0..N)
            .filter_map(|i| self.kernel.info(i))
            .map(|(_, n, _)| n)
            .sum();
        tr_fmt!(
            "Wasm 선형 메모리  {} KiB\n앱 선형 메모리 합계  {} KiB",
            "Wasm linear memory  {} KiB\nApp linear memory  {} KiB",
            monitor::memory_kib(),
            bytes / 1024
        )
    }
    fn performance_properties(&self) -> [(&'static str, String); 10] {
        let c = &self.diagnostics.circuit;
        let state = if self.live_circuit {
            self.circuit_state()
        } else {
            0
        };
        let cap = state >> 2;
        let running = cap > 0 && c.fps > 0.;
        let live = |s: String| if running { s } else { "—".into() };
        [
            (tr!("UI 렌더러", "Renderer"), self.renderer().into()),
            (
                tr!("UI 갱신", "UI refresh"),
                if self.monitor.fps == 0 {
                    tr!("대기 · 0 FPS", "Idle · 0 FPS").into()
                } else {
                    format!("{} FPS", self.monitor.fps)
                },
            ),
            (
                tr!("서킷", "Circuit"),
                if cap == 0 {
                    tr!("정지", "Paused").into()
                } else if !running {
                    tr!("측정 대기", "Waiting").into()
                } else {
                    format!("{:.1} FPS", c.fps)
                },
            ),
            (tr!("주행 상한", "FPS cap"), format!("{cap} FPS")),
            (
                tr!("평균 간격", "Interval"),
                live(format!("{:.2} ms", 1000. / c.fps)),
            ),
            (
                tr!("주행 계산", "Simulation"),
                live(format!("{:.3} ms", c.simulation)),
            ),
            (
                tr!("차량 GPU", "Car GPU"),
                live(if c.gpu == -2. {
                    tr!("측정 미지원", "Unavailable").into()
                } else if c.gpu < 0. {
                    tr!("측정 중", "Measuring").into()
                } else {
                    format!("{:.3} ms", c.gpu)
                }),
            ),
            (
                tr!("트랙 캐시", "Track cache"),
                if state != 0 {
                    tr!("색상 · 깊이", "Color + depth").into()
                } else {
                    "—".into()
                },
            ),
            (
                tr!("그리기 호출", "Draw calls"),
                live(tr_fmt!("{} 회 / 프레임", "{} / frame", c.calls)),
            ),
            (
                tr!("삼각형", "Triangles"),
                live(tr_fmt!("{} 개 / 프레임", "{} / frame", c.triangles)),
            ),
        ]
    }
    fn properties(&self) -> [(&'static str, String); 10] {
        [
            (
                tr!("운영체제", "OS"),
                format!("Galpi OS {}", env!("CARGO_PKG_VERSION")),
            ),
            (tr!("가동 시간", "Uptime"), self.kernel.journal.uptime()),
            (tr!("커널", "Kernel"), "Galpi · wasm32".into()),
            (tr!("앱 런타임", "Runtime"), "wasmi".into()),
            (tr!("렌더러", "Renderer"), self.renderer().into()),
            (
                "WebGPU API",
                if self.diagnostics.webgpu {
                    tr!("사용 가능", "Available")
                } else {
                    tr!("사용 불가", "Unavailable")
                }
                .into(),
            ),
            (
                tr!("캔버스", "Canvas"),
                format!("{} × {} px", self.width(), self.height()),
            ),
            (
                tr!("픽셀 비율", "Pixel ratio"),
                format!("{:.2}×", self.diagnostics.dpr),
            ),
            (
                tr!("가상 파일", "Files"),
                tr_fmt!("{}개", "{}", self.vfs.files.len()),
            ),
            (
                tr!("폴더 경로", "Path"),
                tr_fmt!("{}개", "{}", self.vfs.folders.len()),
            ),
        ]
    }
    pub(super) fn neofetch(&self) -> String {
        // Match the advance widths of Galpi Text's proportional ASCII glyphs.
        let logo = [
            "|--------|",
            "| ##### |",
            "| #           |",
            "| # ### |",
            "| #        # |",
            "| ##### |",
            "|      ^      |",
            "|    /   \\    |",
            "|  /       \\  |",
            "|/           \\|",
        ];
        self.properties()
            .into_iter()
            .zip(logo)
            .map(|((k, v), s)| format!("{s}     {k}   {v}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub(super) fn diagnostic_summary(&self) -> String {
        match self.diagnostics.tab {
            1 | 3 => (if self.diagnostics.tab == 3 {
                self.performance_properties()
            } else {
                self.properties()
            })
            .into_iter()
            .map(|(k, v)| format!("{k}  {v}"))
            .collect::<Vec<_>>()
            .join("\n"),
            2 => tr_fmt!(
                "개발자 콘솔 · {}\n{}",
                "Console · {}\n{}",
                self.diagnostics.query,
                self.diagnostics
                    .logs(&self.kernel.journal)
                    .iter()
                    .map(|e| e.line())
                    .collect::<Vec<_>>()
                    .join("\n")
            ),
            _ => self.monitor_summary(),
        }
    }
    pub(super) fn diagnostic_input(&self) -> bool {
        self.menu == 0
            && self.wm.front == MONITOR
            && self.wm.visible(MONITOR)
            && self.diagnostics.editing
    }
    pub(super) fn diagnostic_key(&mut self, key: &str) -> bool {
        let d = &mut self.diagnostics;
        match key {
            "Escape" | "Enter" => d.editing = false,
            "Backspace" => {
                d.query.pop();
            }
            _ if key.chars().count() == 1 => {
                if d.query.len() < 96 {
                    d.query.push_str(key)
                }
            }
            _ => return false,
        }
        d.page = 0;
        self.invalidate();
        true
    }
    pub(super) fn diagnostic_action(&mut self, a: Action) {
        self.monitor.cancel();
        let d = &mut self.diagnostics;
        d.editing = a == Search;
        d.page = 0;
        match a {
            Tab(i) => d.tab = i,
            Filter(k) => d.filter = k,
            Search => (),
            Clear => d.query.clear(),
            Pause => {
                if d.paused.take().is_none() {
                    d.paused = Some(self.kernel.journal.entries.clone())
                }
            }
            Page(p) => d.page = p,
            ExitTop => {
                self.terminal.top = false;
                self.terminal.offset = 0.;
            }
        }
        self.invalidate();
    }
    fn diag_button(&mut self, b: Rect, a: Action, name: &'static str, active: bool, t: Theme) {
        self.monitor_control(b, Op::Diagnostic(a), name, active, t)
    }
    pub(super) fn diagnostic_tabs(&mut self, a: Rect, t: Theme) -> bool {
        let w = (a.w.min(416.) - 18.) / 4.;
        let tab = self.diagnostics.tab;
        for (i, name) in (if a.w < 370. {
            [
                tr!("프로세스", "Processes"),
                tr!("시스템", "System"),
                tr!("콘솔", "Console"),
                tr!("성능", "Performance"),
            ]
        } else {
            [
                tr!("프로세스", "Processes"),
                tr!("시스템 정보", "System info"),
                tr!("개발자 콘솔", "Dev console"),
                tr!("성능", "Performance"),
            ]
        })
        .into_iter()
        .enumerate()
        {
            self.diag_button(
                r(a.x + i as f32 * (w + 6.), a.y, w, 34.),
                Tab(i),
                name,
                i == tab,
                t,
            );
        }
        if a.w >= 620. {
            let b = r(a.right() - 186., a.y, 186., 34.);
            self.canvas.alpha(b, 12., t.bg, 145);
            self.canvas.circle(b.x + 14., b.y + 17., 4., t.accent);
            self.canvas.center(
                r(b.x + 12., b.y, b.w - 12., 34.),
                &format!(
                    "{}  ·  {} × {}",
                    self.renderer(),
                    self.width(),
                    self.height()
                ),
                12.,
                t.ink,
                true,
            );
        }
        let b = r(a.x, a.y + 46., a.w, a.h - 46.);
        match tab {
            1 | 3 => self.system_view(b, t),
            2 => self.log_view(b, t),
            _ => return false,
        }
        true
    }
    fn diag_page(&mut self, a: Rect, pages: usize, t: Theme) -> usize {
        let p = self.diagnostics.page.min(pages.saturating_sub(1));
        self.diagnostics.page = p;
        if pages > 1 {
            let x = a.right() - 154.;
            let y = a.bottom() - 32.;
            if p > 0 {
                self.diag_button(
                    r(x, y, 46., 32.),
                    Page(p - 1),
                    tr!("이전", "Prev"),
                    false,
                    t,
                );
            }
            self.canvas.center(
                r(x + 46., y, 62., 32.),
                &format!("{} / {pages}", p + 1),
                11.,
                t.muted,
                true,
            );
            if p + 1 < pages {
                self.diag_button(
                    r(x + 108., y, 46., 32.),
                    Page(p + 1),
                    tr!("다음", "Next"),
                    false,
                    t,
                );
            }
        }
        p
    }
    fn system_view(&mut self, a: Rect, t: Theme) {
        let cols = if a.w >= 540. { 2 } else { 1 };
        let banner = if a.h > 350. { 80. } else { 0. };
        if banner > 0. {
            let b = r(a.x, a.y, a.w, 68.);
            self.canvas.alpha(b, 16., t.selected, 185);
            icons::ribbon(&mut self.canvas, b.x + 34., b.y + 34., 33., t.accent);
            self.canvas.title_line(
                r(b.x + 65., b.y, b.w - 75., 68.),
                if self.diagnostics.tab == 3 {
                    tr!("렌더링 성능", "Rendering performance")
                } else {
                    "Galpi OS"
                },
                23.,
                t.ink,
                true,
            );
        }
        let rows = (((a.h - banner) / 48.) as usize).max(1);
        let props = if self.diagnostics.tab == 3 {
            self.performance_properties()
        } else {
            self.properties()
        };
        let rows = if rows * cols < props.len() {
            (((a.h - banner - 40.) / 48.) as usize).max(1)
        } else {
            rows
        };
        let per = rows * cols;
        let p = self.diag_page(a, props.len().div_ceil(per), t);
        let w = (a.w + 10.) / cols as f32;
        let h = ((a.h - banner - if per < props.len() { 40. } else { 0. })
            / rows.min(props.len() / cols) as f32)
            .clamp(48., 78.);
        for (i, (k, v)) in props.into_iter().skip(p * per).take(per).enumerate() {
            let b = r(
                a.x + (i % cols) as f32 * w,
                a.y + banner + (i / cols) as f32 * h,
                w - 10.,
                h - 6.,
            );
            self.canvas.alpha(b, 13., t.bg, 166);
            self.canvas.reflection(b, 13., self.dark);
            self.canvas
                .text(r(b.x + 14., b.y, 80., b.h), k, 12., t.muted, true);
            self.canvas
                .title_line(r(b.x + 96., b.y, b.w - 105., b.h), &v, 14., t.ink, true);
        }
    }
    fn log_view(&mut self, a: Rect, t: Theme) {
        let stacked = a.w < 640. && a.h >= 170.;
        let fw = if stacked { a.w } else { (a.w * 0.55).min(365.) };
        let w = (fw + 4.) / 5.;
        for (i, k) in [
            None,
            Some(Kind::Kernel),
            Some(Kind::Process),
            Some(Kind::Ipc),
            Some(Kind::Render),
        ]
        .into_iter()
        .enumerate()
        {
            self.diag_button(
                r(a.x + i as f32 * w, a.y, w - 4., 32.),
                Filter(k),
                k.map_or(tr!("전체", "All"), Kind::label),
                self.diagnostics.filter == k,
                t,
            );
        }
        let x = if stacked { a.x } else { a.x + fw + 8. };
        let y = a.y + if stacked { 40. } else { 0. };
        let b = r(x, y, a.right() - x - 42., 32.);
        let d = &self.diagnostics;
        self.canvas
            .alpha(b, 10., if d.editing { t.selected } else { t.bg }, 190);
        let value = if d.editing {
            format!("{}▏", d.query)
        } else if d.query.is_empty() {
            tr!("로그 검색", "Filter logs").into()
        } else {
            d.query.clone()
        };
        self.canvas.text(b.inset(6.), &value, 12., t.ink, false);
        self.add(
            Some(MONITOR),
            b,
            Op::Diagnostic(Search),
            tr!("로그 검색", "Filter logs"),
        );
        self.diag_button(
            r(a.right() - 38., y, 38., 32.),
            Clear,
            tr!("지움", "Clear"),
            false,
            t,
        );
        let paused = self.diagnostics.paused.is_some();
        self.diag_button(
            r(a.x, a.bottom() - 32., 80., 32.),
            Pause,
            if paused {
                tr!("실시간 복귀", "Resume")
            } else {
                tr!("일시 정지", "Pause")
            },
            paused,
            t,
        );
        let list = r(a.x, y + 40., a.w, (a.bottom() - y - 80.).max(24.));
        self.canvas.alpha(list, 14., t.bg, 154);
        let narrow = list.w < 480.;
        let row = if list.w < 365. && list.h >= 70. {
            70.
        } else if narrow && list.h >= 56. {
            56.
        } else {
            list.h.min(40.)
        };
        let per = (list.h / row) as usize;
        let logs = self.diagnostics.logs(&self.kernel.journal);
        let n = logs.len();
        if a.w >= 320. {
            self.canvas.text(
                r(a.x + 90., a.bottom() - 32., 72., 32.),
                &tr_fmt!("{n}건", "{n}"),
                12.,
                t.muted,
                true,
            );
        }
        if n == 0 {
            self.canvas.center(
                list,
                tr!("일치하는 로그가 없습니다", "No matching logs"),
                13.,
                t.muted,
                false,
            );
        }
        let pages = n.div_ceil(per);
        let p = self.diagnostics.page.min(pages.saturating_sub(1));
        for (i, e) in logs.into_iter().skip(p * per).take(per).enumerate() {
            let y = list.y + i as f32 * row;
            if i > 0 {
                self.canvas
                    .line(&[(a.x + 12., y), (a.right() - 12., y)], 1., t.line);
            }
            let h = if row >= 56. { 26. } else { row };
            self.canvas
                .text(r(a.x + 12., y, 64., h), &e.time, 11., t.muted, false);
            self.canvas
                .center(r(a.x + 74., y, 48., h), e.kind.label(), 12., t.accent, true);
            let (x, y) = if row >= 56. {
                (a.x + 12., y + 23.)
            } else {
                (a.x + 130., y)
            };
            if row == 70. {
                self.canvas.body(
                    r(x, y, a.right() - x - 9., 44.),
                    &e.text,
                    11.,
                    t.ink,
                    false,
                    0.,
                );
            } else {
                self.canvas
                    .text(r(x, y, a.right() - x - 9., h), &e.text, 12., t.ink, false);
            }
        }
        self.diag_page(a, pages, t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtered_snapshot_survives_log_rotation() {
        let mut j = Journal::boot();
        j.ipc(TERM, READER, 8);
        let mut d = Diagnostics {
            filter: Some(Kind::Ipc),
            query: "open #8".into(),
            paused: Some(j.entries.clone()),
            ..Default::default()
        };
        for i in 0..LIMIT {
            j.record(Kind::Render, i.to_string());
        }
        assert_eq!(j.entries.len(), LIMIT);
        assert_eq!(d.logs(&j).len(), 1);
        d.paused = None;
        assert!(d.logs(&j).is_empty());
    }

    #[test]
    fn commands_use_guest_dispatch_without_logging_input() {
        let mut os = Desktop::new("/", &[], true);
        os.resize(1280., 800., 2.);
        os.launch(TERM);
        for name in [
            "echo confidential",
            "tree /home/galpi/System",
            "free",
            "neofetch",
            "uptime",
            "dmesg",
            "top",
        ] {
            for c in name.chars() {
                os.type_key(&c.to_string());
            }
            os.type_key("Enter");
        }
        let history = os.terminal.lines.join("\n");
        for value in [
            "Monitor.app",
            "앱 선형 메모리",
            "Galpi OS",
            "2.00×",
            "[커널]",
        ] {
            assert!(history.contains(value), "{value}");
        }
        assert!(!os.kernel.journal.dump("").contains("confidential"));
        assert!(os.terminal.top);
        os.type_key("q");
        assert!(!os.terminal.top);
        assert_eq!(history, os.terminal.lines.join("\n"));
    }

    #[test]
    fn journal_tracks_delivery_and_process_exit() {
        let mut kernel = Kernel::new(3, 2);
        kernel.send(FILES, abi::OPEN, 1);
        kernel.stop(FILES);
        assert!(kernel.journal.dump("ipc").contains("OPEN #1"));
        assert!(kernel.journal.dump("종료").contains(app_names()[FILES]));
    }
}
