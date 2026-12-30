#[macro_use]
mod lang;
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn set_english(enabled: bool) {
    lang::set_english(enabled);
}
mod article;
mod circuit;
mod dashboard;
mod desk;
mod diagnostics;
mod draft;
mod explorer;
mod gallery;
mod garage;
mod hints;
mod lock;
mod mix;
mod monitor;
mod music;
mod notes;
mod notifications;
mod overview;
mod personal;
mod player;
mod profile;
mod projects;
mod quick;
mod series;
mod share;
mod storage;
mod studio;
mod toast;
mod welcome;
#[derive(Default)]
struct Notes {
    series: series::View,
    index: bool,
    saved: bool,
    topic: Option<usize>,
    query: String,
    editing: bool,
    choosing: bool,
    choice_page: usize,
    current_section: Option<usize>,
    headings: Vec<(usize, f32)>,
    highlight: Option<usize>,
    page: usize,
}
mod compositor;
mod gpu;
mod icons;
mod kernel;
mod motion;
mod preview;
mod revision;
mod search;
mod session;
mod settings;
mod shell;
mod terminal;
mod tiling;
mod timeline;
mod vfs;
mod viewer;
mod widgets;
use kernel::{Effect, Kernel, abi};
mod content;
mod design;
mod reading;
mod routes;
use content::{Post, Style};
mod graphics;
mod ui;
mod wallpaper;
mod wm;
use graphics::Canvas;
use wasm_bindgen::prelude::*;
use wm::*;

// Fit the minimum workspace on narrow viewports without stretching the
// framebuffer. The product of each logical dimension and scale stays native.
fn display_size(w: f32, h: f32, dpr: f32) -> Option<(f32, f32, f32)> {
    if [w, h, dpr].iter().any(|n| !n.is_finite() || *n <= 0.) {
        return None;
    }
    let fit = (w / 300.).min(h / 440.).min(1.);
    Some((w / fit, h / fit, dpr * fit))
}

// A wheel or swipe at the edge should not schedule a new desktop frame.
fn scroll_offset(offset: &mut f32, delta: f32, limit: f32) -> bool {
    let next = (*offset + delta).clamp(0., limit);
    if !next.is_finite() || next == *offset {
        return false;
    }
    *offset = next;
    true
}

#[wasm_bindgen]
pub struct Desktop {
    wm: Manager,
    saved_session: String,
    canvas: Canvas,
    scene: compositor::Scene,
    hits: Vec<Hit>,
    controls: Vec<Hit>,
    hover: Option<Op>,
    focus: Option<Op>,
    posts: Vec<Post>,
    series: series::Library,
    vfs: vfs::Volume,
    explorer: explorer::Explorer,
    folder: Option<usize>,
    page: usize,
    list_view: bool,
    search: search::Search,
    link: String,
    scroll: Vec<f32>,
    limit: f32,
    swipe: Option<(usize, f32)>,
    music: music::Music,
    projects: projects::Portfolio,
    profile: profile::Profile,
    desk: desk::Desk,
    board: dashboard::Board,
    inbox: notifications::Inbox,
    lock: lock::Screen,
    language_change: bool,
    overview: overview::Overview,
    gallery: gallery::Gallery,
    reading: reading::Reading,
    notes: Notes,
    selected: usize,
    marks: Vec<bool>,
    filter: bool,
    menu: u8,
    player: player::Player,
    personal: personal::Personal,
    share: share::Share,
    toast: toast::Toast,
    hint: Option<hints::Hint>,
    timeline: timeline::Timeline,
    diagnostics: diagnostics::Diagnostics,
    monitor: monitor::Monitor,
    palette: usize,
    accent: usize,
    shortcuts: bool,
    motion: motion::Motion,
    lift: [f32; design::DOCK.len()],
    terminal: terminal::Terminal,
    context: (f32, f32),
    icons: [Option<(f32, f32)>; 3],
    icon_drag: Option<(usize, f32, f32)>,
    moved: bool,
    selection: Option<usize>,
    date: String,
    calendar: (i32, u8, u8, usize),
    minutes: u32,
    brightness: u8,
    focus_start: Option<u32>,
    photos: Vec<tiny_skia::Pixmap>,
    kernel: Kernel,
    reveal: [f32; N],
    wallpaper: usize,
    live_circuit: bool,
    camera: circuit::Camera,
    dark: bool,
    time: String,
    boot: bool,
    welcome: bool,
    studio_active: bool,
    editor: studio::Editor,
    garage: (i32, i32),
    dirty: bool,
    animating: bool,
    pressed: Option<Op>,
    last: f64,
}
#[wasm_bindgen]
impl Desktop {
    #[wasm_bindgen(constructor)]
    pub fn new(path: &str, data: &[u8], reduced: bool) -> Self {
        let posts = content::mount(data);
        let n = posts.len();
        let gallery = gallery::Gallery::mount(data);
        let profile = profile::Profile::mount(data);
        let music = music::Music::mount(data);
        let vfs = vfs::Volume::mount(&posts, &gallery, &music, &profile);
        let mut kernel = Kernel::new(n, vfs.folders.len());
        kernel.set_volume_len(vfs.files.len());
        let selected = posts.iter().position(|p| p.url == path).unwrap_or_default();
        let mut wm = Manager::new();
        wm.motion = !reduced;
        let (board, mut scroll) = dashboard::Board::load(&posts);
        let series = series::Library::load(&posts, &mut scroll);
        let mut desktop = Self {
            desk: desk::Desk::load(),
            board,
            inbox: Default::default(),
            lock: Default::default(),
            language_change: false,
            overview: Default::default(),
            kernel,
            wm,
            saved_session: String::new(),
            canvas: Canvas::new(),
            scene: Default::default(),
            hits: vec![],
            controls: vec![],
            hover: None,
            focus: None,
            reading: reading::Reading::load(),
            notes: Notes::default(),
            gallery,
            profile,
            projects: Default::default(),
            music,
            selected,
            posts,
            series,
            explorer: explorer::Explorer::load(&vfs),
            vfs,
            folder: None,
            page: 0,
            list_view: false,
            search: Default::default(),
            link: String::new(),
            scroll,
            limit: 0.,
            swipe: None,
            marks: vec![false; n],
            filter: false,
            menu: if path == "/" { 5 } else { 0 },
            player: Default::default(),
            personal: personal::Personal::load(),
            share: Default::default(),
            toast: Default::default(),
            hint: None,
            timeline: Default::default(),
            diagnostics: Default::default(),
            monitor: Default::default(),
            palette: 0,
            accent: 3,
            shortcuts: false,
            motion: Default::default(),
            lift: [0.; design::DOCK.len()],
            terminal: Default::default(),
            context: (0., 0.),
            icons: [None; 3],
            icon_drag: None,
            moved: false,
            selection: None,
            date: String::new(),
            calendar: (2026, 1, 1, 0),
            minutes: 0,
            brightness: 100,
            focus_start: None,
            photos: [1, 3, 2]
                .map(|n| {
                    let mut p = tiny_skia::Pixmap::new(350, 210).unwrap();
                    wallpaper::paint(&mut p, n);
                    p
                })
                .into(),

            reveal: [0.; N],
            wallpaper: 0,
            live_circuit: false,
            camera: Default::default(),
            dark: false,
            time: String::new(),
            boot: true,
            welcome: false,
            studio_active: false,
            garage: (-1, -1),
            editor: Default::default(),
            dirty: true,
            animating: false,
            pressed: None,
            last: 0.,
        };
        desktop.init_timeline();
        desktop.init_links();
        desktop.init_inbox();
        let restored = desktop.restore_session(&storage::read(session::KEY), reduced);
        if path == "/" && cfg!(target_arch = "wasm32") {
            desktop.home_cover(restored);
            return desktop;
        }
        if restored && (path == "/" || (desktop.address() == path && desktop.menu == 0)) {
            return desktop;
        }
        if path != "/" {
            desktop.menu = 0;
        }
        if let Some(op) = desktop.share.find(path) {
            desktop.open_content(op);
        } else if path == "/garage/" {
            desktop.launch(GARAGE);
        } else if path == "/timeline/" {
            desktop.launch(TIMELINE);
        } else if path == "/projects/" {
            desktop.launch(PROJECTS);
            desktop.dispatch(PROJECTS, abi::BACK, 0);
        } else if path == "/profile/" {
            desktop.launch(PROFILE);
        } else if path == "/music/" {
            desktop.launch(MUSIC);
            desktop.dispatch(MUSIC, abi::BACK, 0);
        } else if path == "/gallery/" {
            desktop.launch(GALLERY);
            desktop.album_root();
        } else if path == "/dev/" {
            desktop.show_notes();
        } else if path != "/" && path != "/studio/" {
            desktop.pick(selected);
        }
        desktop
    }
    pub fn resize(&mut self, w: f32, h: f32, dpr: f32) {
        self.clear_hint();
        let Some((w, h, scale)) = display_size(w, h, dpr) else {
            return;
        };
        // Discard size-dependent snapshots before allocating the new buffers.
        self.diagnostics.dpr = dpr;
        self.scene = compositor::Scene::default();
        self.motion.drag = None;
        self.clear_preview();
        self.wm.size(w, h);
        self.reveal = std::array::from_fn(|i| u8::from(self.wm.visible(i)) as f32);
        self.canvas.resize(w, h, scale, self.wallpaper);
        self.invalidate();
    }
    pub fn clock(&mut self, year: i32, month: u8, day: u8, hour: u8, minute: u8, weekday: usize) {
        self.calendar = (year, month, day, weekday % 7);
        self.time = format!("{hour:02}:{minute:02}");
        self.minutes = hour as u32 * 60 + minute as u32;
        if self
            .focus_start
            .is_some_and(|start| (self.minutes + 1440 - start) % 1440 >= 25)
        {
            self.focus_start = None;
            self.session_notice(
                toast::Kind::Info,
                PREFS,
                tr!("25분 집중을 마쳤습니다", "Focus session complete"),
                Op::Menu(2),
            );
        }
        self.date = if lang::english() {
            let name = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ][(month.clamp(1, 12) - 1) as usize];
            let day_name = [
                "Sunday",
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
            ][weekday % 7];
            format!("{day_name}, {name} {day}")
        } else {
            format!(
                "{month}월 {day}일  {}",
                [
                    "일요일",
                    "월요일",
                    "화요일",
                    "수요일",
                    "목요일",
                    "금요일",
                    "토요일"
                ][weekday % 7]
            )
        };
        self.invalidate();
    }
    fn invalidate(&mut self) {
        self.scene.hover_only = false;
        self.dirty = true;
    }
    pub fn save_session(&mut self) {
        self.remember_reading();
        self.store_session();
    }
    pub fn studio_session(&mut self, active: bool) {
        if self.studio_active != active {
            self.studio_active = active;
            if !active {
                self.stop(STUDIO);
                self.clear_hint();
                if self.menu == 1 {
                    self.close_search();
                }
            }
            self.invalidate();
        }
    }
    pub fn brightness(&self) -> u8 {
        self.brightness
    }
    pub fn dashboard_tick(&mut self) -> bool {
        if self.welcome
            && !self.lock.active
            && self.pressed.is_none()
            && self.focus.is_none()
            && !matches!(self.hover, Some(Op::Welcome(_)))
        {
            self.dismiss_welcome();
            self.board_tick();
            return true;
        }
        !self.lock.active && self.board_tick()
    }
    pub fn frame(&mut self, ms: f64) -> bool {
        if !self.dirty && !self.animating {
            return false;
        }
        let start = kernel::now_ms();
        let frames = self.monitor.frames;
        let rendered = self.render_frame(ms);
        if self.monitor.frames != frames {
            self.diagnostics.measure(kernel::now_ms() - start);
        }
        rendered
    }
    fn render_frame(&mut self, ms: f64) -> bool {
        let dt = if self.animating {
            (ms - self.last).clamp(1., 48.) as f32
        } else {
            16.
        };
        self.last = ms;
        self.monitor.frame();
        if self.lock.active && self.lock_frame(dt) {
            return true;
        }
        let step = 1. - (-dt / 44.).exp();
        let layout = self.wm.tick(dt / design::WINDOW_MS);
        let old_lift = self.lift;
        let reuse = !self.dirty;
        let hover_only = self.scene.hover_only;
        self.scene.hover_only = false;
        self.animating = layout;
        let rate = if self.wm.motion { step } else { 1. };
        if self.menu != 0 || self.lock.active {
            self.dismiss_welcome();
        }
        self.tick_shell(dt);
        self.tick_preview(dt);
        let was_visible = self.toast.visible();
        self.animating |= self.toast.tick(dt, self.wm.motion);
        let feedback =
            self.tick_feedback(dt) || self.hint.is_some() || was_visible || self.toast.visible();
        for (i, op) in self.dock_order().iter().enumerate() {
            let target = if self.wm.motion
                && matches!(self.menu, 0 | 5)
                && self.hot_at(
                    *op,
                    r(
                        design::dock_x(self.wm.w, i) - design::dock_step(self.wm.w) * 0.5,
                        self.wm.h - 67.,
                        design::dock_step(self.wm.w),
                        64.,
                    ),
                ) {
                1.
            } else {
                0.
            };
            self.animating |= design::animate(&mut self.lift[i], target, rate);
        }
        self.tick_windows(dt);
        self.dirty = false;
        self.tick_viewer(dt);
        let stable = !feedback
            && self.motion.popup_phase == 0.
            && !self.preview_visible()
            && !self.gallery.view.full
            && !self.reading.focus
            && !layout
            && matches!(self.menu, 0 | 5)
            && !self.boot
            && self.reveal.iter().all(|&p| p == 0. || p == 1.)
            && (self.motion.panel == 0. || self.motion.panel == 1.)
            && self.motion.bookmark.is_none();
        if self.canvas.gpu.is_some() {
            self.draw();
            if self.boot {
                self.boot = false;
                self.invalidate();
            }
            return true;
        }
        if reuse && stable && self.finish_transition() {
            return true;
        }
        if !layout && !feedback && reuse && !self.preview_visible() && self.reuse_transition() {
            return true;
        }
        let partial = stable && (reuse || hover_only) && self.repaint_hover(old_lift);
        if !partial {
            self.draw();
            self.scene.stable = stable && self.focus.is_none() && self.pressed.is_none();
        }
        self.scene.previous_hover = self.hover;
        if self.boot {
            self.boot = false;
            self.invalidate();
        }
        true
    }
    pub fn take_language_change(&mut self) -> bool {
        std::mem::take(&mut self.language_change)
    }
    pub fn pending(&self) -> bool {
        self.dirty || self.animating
    }
    pub fn pixels(&self) -> *const u8 {
        self.canvas.buf.data().as_ptr()
    }
    pub fn logical_width(&self) -> f32 {
        self.wm.w
    }
    pub fn logical_height(&self) -> f32 {
        self.wm.h
    }
    pub fn width(&self) -> u32 {
        self.canvas.size.0
    }
    pub fn height(&self) -> u32 {
        self.canvas.size.1
    }
    pub fn active(&self) -> usize {
        if self.wm.visible(TIMELINE)
            && (self.wm.front == TIMELINE
                || ![READER, GALLERY, PROJECTS, PROFILE, MUSIC]
                    .into_iter()
                    .any(|i| self.wm.visible(i)))
        {
            return self.posts.len() + 6;
        }
        if self.wm.visible(PROJECTS)
            && (self.wm.front == PROJECTS
                || ![READER, GALLERY, MUSIC, PROFILE]
                    .into_iter()
                    .any(|i| self.wm.visible(i)))
        {
            return self.posts.len() + 5;
        }
        if self.wm.visible(PROFILE)
            && (self.wm.front == PROFILE
                || !(self.wm.visible(READER) || self.wm.visible(GALLERY) || self.wm.visible(MUSIC)))
        {
            return self.posts.len() + 4;
        }
        if self.wm.visible(MUSIC)
            && (self.wm.front == MUSIC || !(self.wm.visible(READER) || self.wm.visible(GALLERY)))
        {
            return self.posts.len() + 3;
        }
        if self.wm.visible(GALLERY) && (self.wm.front == GALLERY || !self.wm.visible(READER)) {
            return self.posts.len() + 2;
        }
        if self.wm.visible(READER) && self.notes.index {
            self.posts.len() + 1
        } else if self.wm.visible(READER) && !self.posts.is_empty() {
            self.selected + 1
        } else {
            0
        }
    }
    pub fn count(&self) -> usize {
        self.controls.len()
    }
    pub fn label(&self, index: usize) -> String {
        let hit = self.controls[index];
        match hit.op {
            Op::Personal(personal::Action::Swap(i)) => {
                tr_fmt!(
                    "독 위치 변경 · {}",
                    "Reorder dock · {}",
                    app_names()[self.personal.finish.order[i]]
                )
            }
            Op::Player(player::Action::Select(i)) => {
                self.player.names.get(i).cloned().unwrap_or_default()
            }
            Op::Viewer(viewer::Action::Play) => {
                if self.gallery.view.playing {
                    tr!("슬라이드쇼 정지", "Stop slideshow").into()
                } else {
                    tr!("슬라이드쇼", "Slideshow").into()
                }
            }
            Op::Viewer(viewer::Action::Full) => {
                if self.gallery.view.full {
                    tr!("전체 화면 종료", "Exit full screen").into()
                } else {
                    tr!("전체 화면", "Full screen").into()
                }
            }
            Op::Share(id) => tr_fmt!("{} 링크 복사", "Copy link to {}", app_names()[id]),
            Op::Timeline(timeline::Action::Month(i)) => {
                if i > 0 {
                    tr!("다음 기간", "Next period").into()
                } else {
                    tr!("이전 기간", "Previous period").into()
                }
            }
            Op::Timeline(timeline::Action::Open(i)) => self.timeline.items[i].title.clone(),
            Op::Widget(desk::Action::Place(x, y)) => {
                tr_fmt!("{}행 {}열로 이동", "Move to row {} column {}", y + 1, x + 1)
            }
            Op::Widget(desk::Action::Page(i)) => tr_fmt!(
                "바탕화면 위젯 {}쪽으로 이동",
                "Go to desktop widget page {}",
                i + 1
            ),
            Op::File(_, explorer::Action::Open(i)) if hit.name == tr!("바로가기", "Shortcut") =>
            {
                tr_fmt!("{} 바로가기", "{} shortcut", self.vfs.files[i].title)
            }
            Op::File(_, explorer::Action::Open(i)) if hit.name == tr!("항목", "Item") => {
                self.vfs.files[i].title.clone()
            }
            Op::File(_, explorer::Action::Info(i)) => {
                tr_fmt!("{} 속성", "{} properties", self.vfs.files[i].title)
            }
            Op::File(_, explorer::Action::Go(explorer::Place::Dir(i)))
                if hit.name == tr!("항목", "Item") =>
            {
                self.vfs.folders[i].clone()
            }
            Op::File(_, explorer::Action::Go(explorer::Place::Dir(i)))
                if hit.name == tr!("폴더 바로가기", "Folder shortcut") =>
            {
                tr_fmt!("{} 바로가기", "{} shortcut", self.vfs.folders[i])
            }
            Op::Brightness => tr_fmt!("화면 밝기 {}%", "Brightness {}%", self.brightness),
            Op::Overview(a) => self.overview.label(a, hit.name),
            Op::Space(i) => self.overview.name(i),
            Op::Notice(notifications::Action::Open(i)) => self.inbox.label(i),
            Op::Found(i) if hit.name == tr!("결과 열기", "Open result") => self.search.label(i),
            Op::Board(action) => self.board.label(action, hit.name),
            Op::Mix(action) => self.music.label(action, hit.name),
            Op::Project(i) => self.profile.label(true, i),
            Op::ProfileLink(project, i) => self.profile.label(project, i),
            Op::Album(i) => self.gallery.albums[i].title.clone(),
            Op::Photo(i) => self.gallery.album().photos[i].title.clone(),
            Op::Topic(Some(i)) => self.posts[i].tag.clone(),
            Op::Section(i) => tr_fmt!(
                "{} 링크 복사",
                "Copy link to {}",
                self.posts[self.selected].blocks[i].text
            ),
            Op::Jump(Some(i)) => self.posts[self.selected].blocks[i].text.clone(),
            Op::Monitor(action) => action.label(hit.name),
            Op::Pick(i) => self.vfs.files[i].title.clone(),
            Op::Series(Some(k)) => tr_fmt!("{} 시리즈", "{} series", self.series.books[k].name),
            Op::Chapter(i) | Op::ResumeSeries(i) => {
                format!("{} · {}", hit.name, self.posts[i].title)
            }
            Op::Note(i) | Op::Result(i) => self.posts[i].title.clone(),
            Op::Link(i) => self.posts[self.selected]
                .blocks
                .get(i)
                .map(|b| b.text.clone())
                .unwrap_or_default(),
            Op::Save(i) => tr_fmt!(
                "{} 책갈피 {}",
                "{} bookmark {}",
                self.posts[i].title,
                if self.marks[i] {
                    tr!("해제", "Remove")
                } else {
                    tr!("추가", "Add")
                }
            ),
            Op::Folder(i) if hit.name == tr!("폴더", "Folder") => {
                tr_fmt!("{} 바로가기", "{} shortcut", self.vfs.folders[i])
            }
            Op::Folder(i) => self.vfs.folders[i].clone(),
            _ => hit.name.into(),
        }
    }
    pub fn bounds(&self, index: usize) -> Vec<f32> {
        let a = self.controls[index].area;
        vec![
            a.x / self.wm.w,
            a.y / self.wm.h,
            a.w / self.wm.w,
            a.h / self.wm.h,
        ]
    }
    pub fn activate(&mut self, index: usize) {
        self.clear_hint();
        if let Some(b) = self.controls.get(index).copied() {
            self.run(b);
        }
    }
    pub fn highlight(&mut self, index: i32) {
        let hit = self.controls.get(index as usize).copied();
        self.focus = hit.map(|a| a.op);
        self.hint = hit
            .filter(|&h| self.hintable(h))
            .map(|hit| hints::Hint { hit, touch: false });
        self.invalidate();
    }
    pub fn cursor(&self, x: f32, y: f32) -> String {
        if self.explorer.dragging() {
            return if self.accepts_drop(x, y) {
                "grabbing"
            } else {
                "not-allowed"
            }
            .into();
        }
        if matches!(
            self.pressed,
            Some(Op::Board(dashboard::Action::Select(_))) | Some(Op::DeskIcon(_))
        ) || self.wm.moving()
            || (self.menu == desk::EDIT && self.desk.dragging())
        {
            return "grabbing".into();
        }
        let s = match self.at(x, y).map(|b| b.op) {
            Some(
                Op::Widget(desk::Action::Select(_))
                | Op::Board(dashboard::Action::Select(_))
                | Op::DeskIcon(_)
                | Op::File(_, explorer::Action::Open(_)),
            ) => "grab",
            Some(Op::Split(_, true) | Op::Size(1 | 2)) => "ew-resize",
            Some(Op::Split(_, false) | Op::Size(4 | 8)) => "ns-resize",
            Some(Op::Size(5 | 10)) => "nwse-resize",
            Some(Op::Size(_)) => "nesw-resize",
            Some(Op::Move) if !self.wm.mobile && (!self.wm.tiled || self.wm.split()) => "grab",
            None if self.camera_cursor(x, y) => "pointer",
            Some(Op::None | Op::Body | Op::Move) | None => "default",
            _ => "pointer",
        };
        s.into()
    }
    pub fn leave(&mut self) {
        if self.motion.preview.is_some_and(|p| !p.pinned) {
            self.clear_preview();
        }
        if self.hint.is_some_and(|h| !h.touch) {
            self.clear_hint();
        }
        self.motion.pointer = None;
        if !self.dirty {
            self.scene.hover_only = true;
        }
        self.dirty |= self.hover.take().is_some();
    }
    pub fn context_menu(&mut self, x: f32, y: f32) {
        self.clear_hint();
        if self.lock.active {
            return;
        }
        if self.file_context(x, y) {
            return;
        }
        self.context = (x, y);
        self.menu = 3;
        self.invalidate();
    }
    // Grow tap targets only into unused space within the same window.
    pub fn touch(&mut self, phase: u8, x: f32, y: f32) {
        if phase == 0 {
            self.hover = None;
        }
        if matches!(phase, 0 | 2)
            && !self.lock.active
            && self.menu == 0
            && let Some(hit) = self.at(x, y)
            && hit.op == Op::Body
            && hit.win.is_some()
            && let Some(b) = self
                .hits
                .iter()
                .rev()
                .filter(|b| {
                    b.win == hit.win
                        && !b.name.is_empty()
                        && b.area.h <= 44.
                        && b.area.w <= 180.
                        && b.area.inset(-5.).has(x, y)
                })
                .min_by(|a, b| {
                    let d = |h: &Hit| {
                        (x - x.clamp(h.area.x, h.area.right()))
                            .hypot(y - y.clamp(h.area.y, h.area.bottom()))
                    };
                    d(a).total_cmp(&d(b))
                })
        {
            let a = b.area;
            self.pointer(phase, a.x + a.w / 2., a.y + a.h / 2.);
        } else {
            self.pointer(phase, x, y);
        }
        if phase == 2 && self.hover.take().is_some() {
            self.invalidate();
        }
    }
    pub fn pointer(&mut self, phase: u8, x: f32, y: f32) {
        let hit = self.at(x, y);
        let op = hit.map(|b| b.op);
        if phase == 1 {
            self.hint_move(hit);
        } else if phase != 2 {
            self.clear_hint();
        }
        let old_pointer = self.motion.pointer.replace((x, y));
        if phase == 0 {
            self.motion.origin = hit;
            self.camera.press = None;
            if hit.is_none() {
                self.camera_down(x, y);
            }
        } else if phase == 1
            && let Some(origin) = self.motion.origin
            && self.pressed.is_some()
            && origin.area.has(x, y) != old_pointer.is_some_and(|(px, py)| origin.area.has(px, py))
        {
            self.invalidate();
        }
        if self.lock.active {
            self.lock_pointer(phase, op, x, y);
            return;
        }
        if self.preview_pointer(phase, op, x, y) {
            return;
        }
        if phase == 0 {
            self.diagnostics.editing = false;
        }
        if self.photo_pointer(phase, op, x, y) {
            return;
        }
        if self.file_pointer(phase, hit, x, y) {
            return;
        }
        if self.menu == desk::EDIT && self.desk_pointer(phase, hit, x, y) {
            return;
        }
        if self.menu == 2 && self.brightness_pointer(phase, hit, x) {
            return;
        }
        if self.menu == overview::MENU && self.overview_pointer(phase, op, x, y) {
            return;
        }
        if phase == 1
            && self.menu == 1
            && let Some(Op::Found(i)) = op
        {
            self.preview_result(i);
        }
        match phase {
            0 => {
                self.motion.release = None;
                self.icon_drag = None;
                self.moved = false;
                self.selection = None;
                if let Some(Hit {
                    area,
                    op: Op::DeskIcon(id),
                    ..
                }) = hit
                {
                    self.icon_drag = Some((id, x - area.x, y - area.y));
                    self.selection = Some(id);
                }
                self.motion.drag = hit
                    .filter(|h| {
                        matches!(h.op, Op::Board(dashboard::Action::Photo(..)))
                            && h.win.is_none()
                            && matches!(self.menu, 0 | 5)
                    })
                    .map(|_| (x, y));
                self.pressed = op;
                self.swipe = hit
                    .filter(|b| {
                        (b.win == Some(PROJECTS) && b.op == Op::Body)
                            || (b.win == Some(PROFILE)
                                && matches!(
                                    b.op,
                                    Op::Body
                                        | Op::ProfileTab(_)
                                        | Op::ProfileLink(..)
                                        | Op::Career(_)
                                        | Op::Launch(_)
                                ))
                            || (b.win == Some(MUSIC)
                                && matches!(b.op, Op::Body | Op::Mix(music::Action::Track(_))))
                            || b.op == Op::Body
                                && (b.win == Some(READER)
                                    || (b.win == Some(GALLERY) && self.gallery.info))
                    })
                    .and_then(|b| b.win.map(|win| (win, y)));
                self.focus = None;
                if let Some(b) = hit
                    && let Some(i) = b.win
                {
                    self.wm.begin(i, b.op, x, y);
                }
                self.invalidate();
            }
            1 => {
                if let Some((id, dx, dy)) = self.icon_drag {
                    let a = self.icon_area(id);
                    if self.moved || (x - dx - a.x).abs() + (y - dy - a.y).abs() > 5. {
                        self.moved = true;
                        self.icons[id] = Some((x - dx, y - dy));
                        self.invalidate();
                    }
                } else if let Some((win, previous)) = self.swipe {
                    if matches!(win, MUSIC | PROFILE | PROJECTS) {
                        if !self.moved && (previous - y).abs() < 4. {
                            return;
                        }
                        if win == PROJECTS {
                            self.projects_scroll(previous - y)
                        } else if win == PROFILE {
                            self.profile_scroll(previous - y)
                        } else {
                            self.music_scroll(previous - y)
                        }
                        self.moved = true;
                    } else if win == GALLERY {
                        self.gallery_scroll(previous - y);
                    } else {
                        self.scroll_by(previous - y);
                    }
                    self.swipe = Some((win, y));
                } else if self.wm.dragging() {
                    let previous = self.wm.swap_preview();
                    self.wm.update(x, y);
                    if !self.wm.tiled || !self.wm.moving() || previous != self.wm.swap_preview() {
                        self.invalidate();
                    }
                } else if self.hover != op
                    || hit.is_some_and(|h| old_pointer.is_none_or(|(px, py)| !h.area.has(px, py)))
                {
                    self.motion.hover_level = 0.18;
                    self.hover = op;
                    if !self.dirty {
                        self.scene.hover_only = true;
                    }
                    self.dirty = true;
                }
            }
            2 => {
                self.icon_drag = None;
                if self.board_drop(op) {
                    self.pressed = None;
                    self.invalidate();
                    return;
                }
                if self.finish_swipe(x, y) {
                    self.pressed = None;
                    self.invalidate();
                    return;
                }
                if self.moved {
                    self.swipe = None;
                    self.pressed = None;
                    self.moved = false;
                    return;
                }
                if self.wm.dragging() {
                    self.wm.update(x, y);
                    self.wm.end(false);
                } else if self.pressed == op
                    && self.motion.origin.is_none_or(|start| {
                        hit.is_some_and(|end| start.win == end.win && start.area.has(x, y))
                    })
                {
                    if let Some(b) = hit {
                        self.button_release(b);
                        self.run(b);
                        if matches!(b.op, Op::Mix(music::Action::Field(_))) {
                            self.music_cursor(b.area, x, y);
                        }
                    } else {
                        self.camera_up(x, y);
                        self.menu = 0;
                    }
                }
                self.pressed = None;
                self.swipe = None;
                self.invalidate();
            }
            3 => {
                self.camera.press = None;
                self.icon_drag = None;
                self.motion.drag = None;
                self.wm.end(true);
                self.pressed = None;
                self.swipe = None;
                self.invalidate();
            }
            4 if matches!(op, Some(Op::DeskIcon(_))) => {
                if let Some(b) = hit {
                    self.run(b);
                }
            }
            4 if matches!(op, Some(Op::Split(..))) => {
                if let Some(Op::Split(idx, _)) = op {
                    self.wm.reset_split(idx);
                }
                self.invalidate();
            }
            4 if !self.wm.mobile && op == Some(Op::Move) => {
                self.wm.maximize(self.wm.front);
                self.invalidate();
            }
            _ => {}
        }
    }
    pub fn toggle_search(&mut self) {
        self.clear_hint();
        if self.lock.active {
            return;
        }
        if self.menu == 1 {
            self.close_search();
        } else {
            self.open_search();
        }
    }
    pub fn accepts_text(&self) -> bool {
        if self.lock.active {
            return false;
        }
        (self.menu == overview::MENU && self.overview.editing.is_some())
            || self.diagnostic_input()
            || self.file_input()
            || self.music_input()
            || self.gallery_input()
            || self.note_input()
            || self.menu == 1
            || (self.menu == 0 && self.wm.front == TERM && self.wm.visible(TERM))
    }
    pub fn key(&mut self, key: &str, alt: bool) -> bool {
        self.clear_hint();
        if key == "Escape" && self.camera.active() {
            self.camera.exit();
            self.invalidate();
            return true;
        }
        if self.welcome && !self.lock.active && key == "Escape" {
            self.dismiss_welcome();
            return true;
        }
        if self.lock.active {
            if !alt && matches!(key, "Enter" | " ") {
                self.lock_click(self.focus.unwrap_or(Op::Unlock));
            }
            return key != "Tab";
        }
        if self.motion.preview.is_some() {
            let consume = key == "Escape" && self.preview_visible();
            self.clear_preview();
            if consume {
                return true;
            }
        }
        if self.menu == explorer::INFO {
            if key == "Escape" {
                self.menu = 0;
                self.invalidate();
            }
            return !matches!(key, "Tab" | "Enter" | " ");
        }
        if key == "Escape"
            && (self.explorer.dragging()
                || matches!(self.pressed, Some(Op::Board(dashboard::Action::Select(_)))))
        {
            self.pointer(3, 0., 0.);
            return true;
        }
        if key == "Escape" && self.wm.dragging() {
            self.wm.end(true);
            self.pressed = None;
            self.invalidate();
            return true;
        }
        if !alt && self.diagnostic_input() && self.diagnostic_key(key) {
            return true;
        }
        if !alt && self.file_input() {
            return self.file_key(key);
        }
        if self.menu == desk::EDIT {
            if key == "Escape" {
                self.desk_action(desk::Action::Done);
            }
            return !matches!(key, "Tab" | "Enter" | " ");
        }
        if alt && matches!(key, "H" | "h") && matches!(self.menu, 0 | 5) {
            self.desk_action(desk::Action::Visibility);
            return true;
        }
        if alt && matches!(key, "E" | "e") {
            self.desk_action(desk::Action::Edit);
            return true;
        }
        if alt && matches!(key, "Q" | "q") {
            self.menu = if self.menu == 2 { 0 } else { 2 };
            self.invalidate();
            return true;
        }
        if self.menu == 2 && !alt && key != "Escape" {
            if self.focus == Some(Op::Brightness) && self.brightness_key(key) {
                return true;
            }
            return !matches!(key, "Tab" | "Enter" | " ");
        }
        if alt && matches!(key, "L" | "l") {
            self.lock_screen();
            return true;
        }

        let f = self.wm.front;
        if alt && matches!(key, "W" | "w") {
            self.overview_action(overview::Action::Toggle);
            return true;
        }
        if self.menu == overview::MENU && !alt {
            return self.overview_key(key);
        }
        if alt {
            self.menu = 0;
        }
        if !alt && self.menu == 0 && f == MUSIC && self.wm.visible(f) && self.music_key(key) {
            return true;
        }
        if !alt && self.menu == 0 && f == GALLERY && self.wm.visible(f) && self.gallery_key(key) {
            self.invalidate();
            return true;
        }
        if !alt && self.menu == 0 && f == READER && self.wm.visible(f) {
            if !self.notes.index && self.read_key(key) {
                return true;
            }
            if key == "Escape" && self.notes.choosing {
                self.notes.choosing = false;
                self.invalidate();
                return true;
            }
            if self.note_input() {
                match key {
                    "Escape" => {
                        self.notes.query.clear();
                        self.notes.editing = false;
                    }
                    "Backspace" => {
                        self.notes.query.pop();
                    }
                    "Enter" => {
                        self.notes.editing = false;
                        if let Some(&i) = self.dev_posts().first() {
                            self.pick(i);
                        }
                    }
                    _ if key.chars().count() == 1 && self.notes.query.len() < 128 => {
                        self.notes.query.push_str(key)
                    }
                    _ => return false,
                }
                self.notes.page = 0;
                self.invalidate();
                return true;
            }
        }
        if self.menu == notifications::MENU && !alt {
            return self.notice_key(key);
        }
        if self.menu == 1 && !alt {
            return self.search_key(key);
        }
        if !alt && self.menu == 0 && f == TERM && self.wm.open(TERM) && self.type_key(key) {
            return true;
        }
        match (key, alt) {
            ("/", false) if matches!(self.menu, 0 | 5) => {
                self.open_search();
            }
            ("Enter", false) if self.selection.is_some() => self.shortcut(self.selection.unwrap()),
            ("3", true) => self.launch(TERM),
            ("4", true) => self.launch(MONITOR),
            ("5", true) => self.launch(PREFS),
            ("6", true) => self.launch(GALLERY),
            ("7", true) => self.launch(MUSIC),
            ("8", true) => self.launch(PROFILE),
            ("[" | "]", true) => self.wm.cycle_window(key == "]"),
            ("Z" | "z", true) if self.menu == 0 && self.wm.open(f) => self.wm.toggle_monocle(),
            ("0", true) => self.launch(TIMELINE),
            ("9", true) => self.launch(PROJECTS),
            ("ArrowDown" | "ArrowUp", false) => {
                let delta = if key == "ArrowDown" { 48. } else { -48. };
                match f {
                    PROJECTS => self.projects_scroll(delta),
                    PROFILE => self.profile_scroll(delta),
                    READER if self.wm.visible(f) => self.scroll_by(delta),
                    _ => return false,
                }
                return true;
            }
            ("ArrowRight", false) if self.menu == 5 => self.dashboard_turn(1),
            ("ArrowLeft", false) if self.menu == 5 => self.dashboard_turn(-1),
            ("MoveLeft" | "MoveRight", true) => {
                let dest = (self.wm.space + if key == "MoveLeft" { 2 } else { 1 }) % 3;
                if self.wm.open(f) {
                    self.wm.transfer(f, dest);
                    self.switch_space(dest);
                }
            }
            ("ArrowRight", true) => self.switch_space((self.wm.space + 1) % 3),
            ("ArrowLeft", true) => self.switch_space((self.wm.space + 2) % 3),
            ("Escape", _) => {
                self.board.exit_edit();
                self.explorer.cancel();
                self.monitor.cancel();
                self.menu = 0;
                self.pressed = None;
                self.swipe = None;
                self.motion.drag = None;
                self.wm.end(true);
            }
            ("1", true) => self.launch(FILES),
            ("2", true) => self.launch(READER),
            ("t" | "T", true) => self.wm.tile(),
            ("d" | "D", true) => self.wm.desktop(),
            ("m" | "M", true) if self.wm.open(f) => self.wm.hide(f, false),
            ("Enter", true) if self.wm.open(f) && !self.wm.mobile => self.wm.maximize(f),
            ("ArrowRight", false) if f == READER && self.wm.visible(f) => self.cycle(1),
            ("ArrowLeft", false) if f == READER && self.wm.visible(f) => self.cycle(-1),
            _ => return false,
        }
        self.invalidate();
        true
    }
    pub fn wheel(&mut self, x: f32, y: f32, dy: f32) {
        self.clear_hint();
        if self.lock.active {
            return;
        }
        if matches!(self.menu, 2 | desk::EDIT | explorer::INFO) {
            return;
        }
        if self.menu == notifications::MENU {
            self.notice_wheel(dy);
            return;
        }
        if self.menu == 1 {
            self.search_wheel(dy);
            return;
        }
        if self
            .at(x, y)
            .is_some_and(|b| b.op == Op::Viewer(viewer::Action::Photo))
        {
            self.zoom_photo(x, y, (-dy * 0.002).exp());
            return;
        }
        let win = self.at(x, y).and_then(|b| b.win);
        if win == Some(PROJECTS) {
            self.projects_scroll(dy);
        }
        if win == Some(PROFILE) {
            self.profile_scroll(dy);
        }
        if win == Some(MUSIC) {
            self.music_scroll(dy);
        }
        if win == Some(GALLERY) {
            self.gallery_scroll(dy);
        }
        if win == Some(TERM) && scroll_offset(&mut self.terminal.offset, -dy, self.terminal.limit) {
            self.invalidate();
        }
        if win == Some(READER) {
            self.scroll_by(dy);
        }
    }
    pub fn address(&self) -> String {
        if self.wm.front == GARAGE && self.wm.visible(GARAGE) {
            return "/garage/".into();
        }
        if self.wm.front == STUDIO && self.wm.visible(STUDIO) && self.studio_active {
            return "/studio/".into();
        }
        if self.active() == self.posts.len() + 6 {
            return "/timeline/".into();
        }
        if self.active() == self.posts.len() + 5 {
            return self.share_url(PROJECTS).unwrap_or("/projects/").into();
        }
        if self.active() == self.posts.len() + 4 {
            return "/profile/".into();
        }
        if self.active() == self.posts.len() + 3 {
            return self.share_url(MUSIC).unwrap_or("/music/").into();
        }
        if self.active() == self.posts.len() + 2 {
            return self.share_url(GALLERY).unwrap_or("/gallery/").into();
        }
        if self.active() == 0 {
            return "/".into();
        }
        if self.notes.index {
            return "/dev/".into();
        }
        self.posts
            .get(self.selected)
            .map(|p| p.url.clone())
            .unwrap_or_else(|| "/".into())
    }
    pub fn take_link(&mut self) -> String {
        std::mem::take(&mut self.link)
    }
    pub fn navigate(&mut self, path: &str) {
        self.dismiss_welcome();
        if let Some(op) = self.share.find(path) {
            self.menu = 0;
            self.open_content(op);
            self.invalidate();
            return;
        }

        if path == "/garage/" {
            self.menu = 0;
            self.launch(GARAGE);
            self.invalidate();
            return;
        }
        if self.wm.front == GARAGE {
            self.wm.hide(GARAGE, false);
        }
        if path == "/studio/" && self.studio_active {
            self.open_studio();
            return;
        }
        if path == "/timeline/" {
            self.launch(TIMELINE);
            self.menu = 0;
            self.invalidate();
            return;
        }
        if self.wm.visible(TIMELINE) {
            self.wm.hide(TIMELINE, false);
        }
        if path == "/projects/" {
            self.launch(PROJECTS);
            self.dispatch(PROJECTS, abi::BACK, 0);
            self.menu = 0;
            self.invalidate();
            return;
        }
        if self.wm.visible(PROJECTS) {
            self.wm.hide(PROJECTS, false);
        }
        if path == "/profile/" {
            self.launch(PROFILE);
            self.menu = 0;
            self.invalidate();
            return;
        }
        if self.wm.visible(PROFILE) {
            self.wm.hide(PROFILE, false);
        }
        if path == "/music/" {
            self.launch(MUSIC);
            if !self.music.editing() {
                self.dispatch(MUSIC, abi::BACK, 0);
            }
            self.menu = 0;
            self.invalidate();
            return;
        }
        if self.wm.visible(MUSIC) {
            self.wm.hide(MUSIC, false);
        }
        if path == "/gallery/" {
            self.launch(GALLERY);
            self.album_root();
            self.menu = 0;
            self.invalidate();
            return;
        }
        if self.wm.visible(GALLERY) {
            self.wm.hide(GALLERY, false);
        }
        if path == "/dev/" {
            self.show_notes();
            self.invalidate();
            return;
        }
        if path == "/" {
            self.wm.hide(READER, false);
            self.invalidate();
            return;
        }
        let i = self
            .posts
            .iter()
            .position(|p| p.url == path)
            .unwrap_or_default();
        self.pick(i);
        self.invalidate();
    }
}
impl Desktop {
    fn scroll_by(&mut self, dy: f32) {
        if self.notes.index || self.notes.choosing {
            return;
        }
        if !self.posts.is_empty() && self.wm.visible(READER) {
            let offset = self.scroll[self.selected];
            if (offset + dy).clamp(0., self.limit) != offset {
                self.dispatch(READER, abi::SCROLL, dy.to_bits() as i32);
                self.invalidate();
            }
            if self.notes.highlight.take().is_some() {
                self.invalidate();
            }
        }
    }
    fn at(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits.iter().rev().find(|b| b.area.has(x, y)).copied()
    }
    fn stop(&mut self, id: usize) {
        if id == STUDIO {
            self.editor = Default::default();
        }
        if id == MUSIC {
            self.player_action(player::Action::Clear);
            self.player.open = false;
        }
        if id == READER {
            self.reading.focus = false;
            self.reading.options = false;
        }
        if id == PREFS {
            self.personal.reset_view();
        }
        if id == TIMELINE {
            self.timeline.filter(0);
        }
        if id == MONITOR {
            self.monitor.reset_view();
            self.diagnostics.reset_view();
        }
        if id == FILES {
            self.explorer.cancel();
        }
        self.kernel.stop(id);
        if id == PROJECTS {
            self.projects = Default::default();
        }
        if id == PROFILE {
            self.profile.select(0);
        }
        if id == GALLERY {
            self.gallery.navigate(None, None);
        }
        self.wm.hide(id, true);
        if id == TERM {
            self.terminal = Default::default();
        }
    }
    fn shortcut(&mut self, id: usize) {
        match id {
            0 => self.home_folder(),
            1 => self.launch(READER),
            _ => self.launch(TERM),
        }
    }
    fn home_folder(&mut self) {
        self.launch(FILES);
        self.dispatch(FILES, abi::LIST, 0);
        self.dispatch(FILES, abi::FOLDER, self.vfs.home() as i32);
    }
    fn documents(&mut self) {
        self.launch(FILES);
        self.dispatch(FILES, abi::LIST, 0);
    }
    fn configure(&mut self, id: i32) {
        match id {
            0 => {
                self.dark = !self.dark;
                self.palette = usize::from(self.dark);
                self.notify(
                    toast::Kind::Info,
                    if self.dark {
                        tr!("다크 모드를 켰습니다", "Dark mode enabled")
                    } else {
                        tr!("다크 모드를 껐습니다", "Dark mode disabled")
                    },
                );
            }
            1 => {
                self.wm.motion = !self.wm.motion;
                self.notify(
                    toast::Kind::Info,
                    if self.wm.motion {
                        tr!("동작 효과를 켰습니다", "Motion enabled")
                    } else {
                        tr!("동작 효과를 껐습니다", "Motion disabled")
                    },
                );
            }
            2 => self.wm.tile(),
            _ => {
                self.wallpaper = (self.wallpaper + 1) % wallpaper::names().len();
                self.explorer.reset_wallpaper();
                self.canvas.set_wallpaper(self.wallpaper);
                self.notify(
                    toast::Kind::Info,
                    &tr_fmt!(
                        "배경화면 변경 · {}",
                        "Wallpaper · {}",
                        wallpaper::names()[self.wallpaper]
                    ),
                );
            }
        }
    }
    fn dispatch(&mut self, id: usize, op: i32, value: i32) {
        self.send_event(id, op, value);
        if id == FILES && op != abi::OPEN {
            self.explorer.sync(self.folder, self.filter, self.page);
        }
    }
    fn send_event(&mut self, id: usize, op: i32, value: i32) {
        if id == STUDIO && !self.studio_active {
            return;
        }
        for effect in self.kernel.send(id, op, value) {
            match effect {
                Effect::Studio(kind, mode) => {
                    self.editor.kind = kind;
                    self.editor.mode = mode;
                }
                Effect::Garage(car, frame) => self.garage = (car, frame),
                Effect::StudioCommand(action) => self.editor.command = action,
                Effect::Command(id) => self.command(id),
                Effect::Restart(app) => {
                    let layout = self.wm.clone();
                    self.stop(app);
                    if app == MUSIC {
                        self.music.navigate(None);
                    }
                    self.launch(app);
                    self.wm = layout;
                }
                Effect::Control(app) => {
                    if self.kernel.info(app).is_some() {
                        self.stop(app)
                    } else {
                        self.launch(app)
                    }
                }
                Effect::Mix(i) => {
                    self.player.open = false;
                    self.music.navigate(i)
                }
                Effect::Project(id) => self
                    .projects
                    .select(id.filter(|&i| i < self.profile.projects().len())),
                Effect::Profile(tab) => self.profile.select(tab),
                Effect::Gallery(a, p) => self.gallery.navigate(a, p),
                Effect::Configure(id) => self.configure(id),
                Effect::Resource(from, i) => {
                    self.kernel.journal.ipc(from, self.vfs.files[i].icon, i);
                    self.explorer.opened(&self.vfs.files[i].path);
                    self.open_content(self.vfs.files[i].target)
                }
                Effect::Open(i) => {
                    self.reading.options = false;
                    self.reading.copied = None;
                    self.explorer.opened(&self.vfs.files[i].path);
                    if !matches!(self.notes.series,series::View::Detail(k) if self.series.books[k].ids.contains(&i))
                    {
                        self.notes.series = series::View::Off;
                    }
                    self.series.visit(i, &self.posts);
                    self.notes.index = false;
                    self.notes.choosing = false;
                    self.notes.editing = false;
                    self.notes.highlight = None;
                    self.notes.current_section = None;
                    self.notes.choice_page = 0;
                    if self.posts[i].dev {
                        self.board.last = Some(i);
                    }
                    self.selected = i;
                    self.wm.show(READER);
                    self.menu = 0;
                }
                Effect::Timeline(k) => self.timeline.filter(k),
                Effect::Bookmark(i) => self.marks[i] = !self.marks[i],
                Effect::Scroll(i, delta) => {
                    self.scroll[i] = (self.scroll[i] + delta).clamp(0., self.limit)
                }
                Effect::View(dir, marked) => {
                    self.folder = dir;
                    self.filter = marked;
                }
                Effect::Page(page) => self.page = page,
            }
        }
    }
    fn launch(&mut self, id: usize) {
        if id == STUDIO && !self.studio_active {
            return;
        }
        if !self.wm.tiled && matches!(id, PREFS | MONITOR) {
            let other = if id == PREFS { MONITOR } else { PREFS };
            if self.wm.open(other) {
                self.wm.hide(other, false);
            }
        }
        if self.kernel.info(id).is_none() {
            self.kernel.stop(id);
            match id {
                GALLERY => {
                    self.dispatch(GALLERY, 0, 0);
                    self.gallery.map = true;
                }
                FILES => self.dispatch(FILES, abi::FOLDER, self.vfs.home() as i32),
                READER => {
                    self.notes = Notes {
                        index: true,
                        ..Default::default()
                    };
                    self.dispatch(READER, 0, 0);
                }
                TERM => {
                    self.terminal.lines.push(
                        tr!(
                            "Galpi OS   ·   help 로 명령어 보기",
                            "Galpi OS   ·   Type help for commands"
                        )
                        .into(),
                    );
                    self.dispatch(id, 0, 0);
                }
                _ => self.dispatch(id, 0, 0),
            }
        }
        self.wm.show(id)
    }
    fn show_notes(&mut self) {
        self.reading.focus = false;
        self.reading.options = false;
        self.launch(READER);
        self.notes.choosing = false;
        self.notes.index = true;
        self.menu = 0;
    }
    fn note_input(&self) -> bool {
        self.menu == 0
            && self.wm.front == READER
            && self.wm.visible(READER)
            && self.notes.index
            && self.notes.editing
    }
    fn dev_posts(&self) -> Vec<usize> {
        let needle = self.notes.query.trim().to_lowercase();
        self.posts
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                (p.dev
                    && (!self.notes.saved || self.marks[i])
                    && self
                        .notes
                        .topic
                        .is_none_or(|id| self.posts[id].tag == p.tag)
                    && (needle.is_empty()
                        || p.title.to_lowercase().contains(&needle)
                        || p.tag.to_lowercase().contains(&needle)
                        || p.blocks
                            .iter()
                            .any(|b| b.text.to_lowercase().contains(&needle))))
                .then_some(i)
            })
            .collect()
    }
    fn cycle(&mut self, d: i32) {
        if self.notes.index || self.notes.choosing {
            return;
        }
        if self.posts.get(self.selected).is_some_and(|p| p.dev) {
            if let series::View::Detail(k) = self.notes.series {
                let ids = &self.series.books[k].ids;
                if let Some(pos) = ids.iter().position(|&i| i == self.selected) {
                    self.pick(ids[(pos as i32 + d).rem_euclid(ids.len() as i32) as usize]);
                    return;
                }
            }
            // The saved tab filters the index only. Unpinning the current
            // article must not break previous/next navigation.
            let n = self.posts.len() as i32;
            let next = (1..=n)
                .map(|step| (self.selected as i32 + step * d).rem_euclid(n) as usize)
                .find(|&i| self.posts[i].dev);
            if let Some(i) = next {
                self.pick(i);
            }
            return;
        }
        self.launch(READER);
        self.dispatch(READER, abi::CYCLE, d);
    }
    fn follow(&mut self, i: usize) {
        let Some(post) = self.posts.get(self.selected) else {
            return;
        };
        let Some(Style::Link(dest)) = post.blocks.get(i).map(|b| &b.style) else {
            return;
        };
        if dest.starts_with("https://") || dest.starts_with("http://") {
            self.link = dest.clone();
            return;
        }
        let path = content::resolve(&post.path, dest);
        if let Some(idx) = self
            .posts
            .iter()
            .position(|p| p.url == *dest || path.as_deref() == Some(&p.path))
        {
            self.pick(idx)
        }
    }
    fn open_content(&mut self, op: Op) {
        match op {
            Op::Album(a) => {
                self.launch(GALLERY);
                if self.gallery.draft.is_none() {
                    self.dispatch(GALLERY, abi::FOLDER, a as i32);
                }
            }
            Op::Launch(READER) => self.show_notes(),
            _ => self.run(Hit {
                op,
                area: Rect::default(),
                win: None,
                name: "",
            }),
        }
    }
    fn pick(&mut self, i: usize) {
        self.dispatch(READER, abi::OPEN, i as i32);
    }
    fn run(&mut self, b: Hit) {
        if self.welcome && !self.lock.active && b.op != Op::Body {
            self.dismiss_welcome();
        }
        self.clear_preview();
        if self.lock.active {
            self.lock_click(b.op);
            return;
        }
        let f = b.win.unwrap_or(self.wm.front);
        if let Some(i) = b.win {
            self.wm.show(i);
        }
        self.invalidate();
        if b.op != Op::NoteSearch {
            self.notes.editing = false;
        }
        match b.op {
            Op::Welcome(target) => {
                match target {
                    Some(READER) => self.navigate("/dev/"),
                    Some(GALLERY) => self.navigate("/gallery/"),
                    Some(MUSIC) => self.navigate("/music/"),
                    _ => {}
                }
                return;
            }
            Op::Widget(action) => {
                self.desk_action(action);
                return;
            }
            Op::Studio => self.launch(STUDIO),
            Op::StudioView(event, arg) => self.dispatch(STUDIO, event, arg),
            Op::Lock => {
                self.lock_screen();
                return;
            }
            Op::Language => {
                self.language_change = true;
                self.invalidate();
            }
            Op::Unlock => return,
            Op::Palette(i) => {
                self.palette = i;
                self.dark = matches!(i, 1 | 2 | 3 | 4 | 10);
                self.accent = design::PALETTES[i].3;
                self.notify(
                    toast::Kind::Info,
                    &tr_fmt!(
                        "{} 테마를 적용했습니다",
                        "{} theme applied",
                        design::PALETTES[i].0
                    ),
                );
            }
            Op::Accent(i) => {
                self.accent = i;
                self.notify(
                    toast::Kind::Info,
                    tr!("강조 색상을 변경했습니다", "Accent color changed"),
                );
            }
            Op::Shortcuts => self.shortcuts = !self.shortcuts,
            Op::Calendar => {
                self.menu = 4;
                return;
            }
            Op::Brightness => {
                self.brightness = 100;
                return;
            }
            Op::Focus => {
                self.focus_start = if self.focus_start.is_some() {
                    None
                } else {
                    Some(self.minutes)
                };
                if self.menu == 2 {
                    return;
                }
            }
            Op::Save(i) => {
                self.marks[i] = !self.marks[i];
                self.motion.bookmark = Some((i, 0.));
                return;
            }
            Op::Resume => {
                if self.posts.is_empty() {
                    self.documents()
                } else {
                    self.pick(self.selected)
                }
            }
            Op::File(p, action) => {
                self.file_action(p, action);
                return;
            }
            Op::Inbox => {
                self.toggle_inbox();
                return;
            }
            Op::Notice(action) => {
                self.notice_action(action);
                return;
            }
            Op::Found(i) => {
                self.open_result(i);
                return;
            }
            Op::SearchStep(d) => {
                self.move_result(d as isize);
                return;
            }
            Op::Search => {
                self.toggle_search();
                return;
            }
            Op::Result(i) => self.pick(i),
            Op::Space(n) => self.switch_space(n),
            Op::Overview(action) => {
                self.overview_action(action);
                return;
            }
            Op::Align => self.icons = [None; 3],
            Op::Documents => self.documents(),
            Op::DeskIcon(id) => {
                self.selection = None;
                self.shortcut(id);
            }
            Op::Timeline(a) => self.timeline_action(a),
            Op::Personal(a) => self.personal_action(a),
            Op::Share(id) => self.copy_address(id),
            Op::Diagnostic(a) => self.diagnostic_action(a),
            Op::Monitor(a) => self.monitor_action(a),
            Op::Dock(id) => {
                if self.wm.open(id) && self.wm.front == id {
                    self.wm.hide(id, false);
                } else {
                    self.launch(id);
                }
            }
            Op::Body if b.win.is_none() => return,
            Op::Menu(i) => {
                if i == 5 {
                    self.board.exit_edit();
                }
                self.menu = if self.menu == i { 0 } else { i };
                return;
            }
            Op::None | Op::Move | Op::Body | Op::Size(_) | Op::Split(..) => {}
            Op::Min => self.wm.hide(f, false),
            Op::Max => self.wm.maximize(f),
            Op::Monocle => self.wm.toggle_monocle(),
            Op::CycleWindow(forward) => self.wm.cycle_window(forward),
            Op::Close => {
                self.stop(f);
            }
            Op::Pick(i) => self.dispatch(FILES, abi::OPEN, i as i32),
            Op::Notes => self.show_notes(),
            Op::Board(action) => {
                self.board_action(action);
                return;
            }
            Op::Mix(action) => self.music_action(action),
            Op::Project(i) => self.dispatch(PROJECTS, abi::OPEN, i as i32),
            Op::ProjectBack => self.dispatch(PROJECTS, abi::BACK, 0),
            Op::ProjectPage(p) => self.projects.page = p,
            Op::ProjectLaunch(i) => self.profile_link(true, i),
            Op::ProjectRepo(i) => self.link = self.profile.projects()[i].repo.clone(),
            Op::Career(i) => self.profile.toggle(i),
            Op::ProfileTab(tab) => self.dispatch(PROFILE, abi::OPEN, tab as i32),
            Op::ProfileLink(true, i) => {
                self.launch(PROJECTS);
                self.dispatch(PROJECTS, abi::OPEN, i as i32);
            }
            Op::ProfileLink(false, i) => self.profile_link(false, i),
            Op::Album(i) => self.dispatch(GALLERY, abi::FOLDER, i as i32),
            Op::Photo(i) => self.dispatch(GALLERY, abi::OPEN, i as i32),
            Op::Player(a) => self.player_action(a),
            Op::Reading(a) => self.read_action(a),
            Op::Viewer(a) => self.viewer_action(a),
            Op::GalleryMap => self.gallery.map = !self.gallery.map,
            Op::GalleryBack => self.dispatch(GALLERY, abi::BACK, 0),
            Op::GalleryPage(p) => self.gallery.page = p,
            Op::Slide(d) => self.slide(d),
            Op::Info => {
                self.gallery.view.playing = false;
                self.gallery.info = !self.gallery.info;
            }
            Op::Caption => {
                self.gallery.view.playing = false;
                self.gallery.edit()
            }
            Op::CaptionCancel => self.gallery.draft = None,
            Op::CaptionSave => self.gallery.save(),
            Op::SeriesBack => {
                self.notes.series = series::View::List;
                self.notes.page = 0;
            }
            Op::Series(book) => {
                self.show_notes();
                self.notes.series = book.map_or(series::View::List, series::View::Detail);
                self.notes.page = 0;
            }
            Op::Chapter(i) | Op::ResumeSeries(i) => {
                if let Some(k) = self.series.find(i) {
                    self.notes.series = series::View::Detail(k);
                    self.pick(i);
                }
            }
            Op::Note(i) => self.pick(i),
            Op::NoteSearch => {
                self.notes.editing = true;
                self.notes.choosing = false;
            }
            Op::ClearSearch => {
                self.notes.query.clear();
                self.notes.page = 0;
            }
            Op::Topics | Op::Outline => {
                self.notes.choosing = !self.notes.choosing;
                self.notes.current_section = None;
                self.notes.choice_page = 0;
            }
            Op::Choices(page) => self.notes.choice_page = page,
            Op::Topic(id) => {
                self.notes.topic = id;
                self.notes.choosing = false;
                self.notes.page = 0;
            }
            Op::Section(i) => self.copy_section(i),
            Op::PlainArticle => self.link = format!("/read{}", self.posts[self.selected].url),
            Op::Jump(id) => {
                self.notes.choosing = false;
                self.notes.highlight = id;
                let y = self
                    .notes
                    .headings
                    .iter()
                    .find(|(idx, _)| Some(*idx) == id)
                    .map_or(0., |(_, y)| *y);
                self.scroll[self.selected] = y.min(self.limit);
            }
            Op::NotePage(page) => self.notes.page = page,
            Op::NoteSaved(saved) => {
                if b.win.is_none() {
                    self.show_notes();
                    self.notes.query.clear();
                    self.notes.topic = None;
                    self.notes.editing = false;
                }
                self.notes.series = series::View::Off;
                self.notes.saved = saved;
                self.notes.choosing = false;
                self.notes.page = 0;
            }
            Op::Cycle(d) => self.cycle(d),
            Op::Pin(_) => self.dispatch(READER, abi::PIN, 0),
            Op::Folder(i) => self.dispatch(FILES, abi::FOLDER, i as i32),
            Op::Link(i) => self.follow(i),
            Op::Launch(i) => {
                self.hover = None;
                self.launch(i)
            }
            Op::Desktop => self.wm.desktop(),
            Op::Dark | Op::Motion | Op::Tile | Op::Wallpaper => {
                let action = match b.op {
                    Op::Dark => 0,
                    Op::Motion => 1,
                    Op::Tile => 2,
                    _ => 3,
                };
                if b.win == Some(PREFS) {
                    self.dispatch(PREFS, abi::CONFIGURE, action)
                } else {
                    self.configure(action)
                }
                if matches!(self.menu, 2 | 5) {
                    return;
                }
            }
            Op::Reset => self.wm.reset(),
            Op::Reboot => {
                for i in 0..N {
                    self.stop(i);
                }
                self.kernel.journal = diagnostics::Journal::boot();
                self.diagnostics.reboot();
                self.monitor = Default::default();
                self.wm.switch(1);
                self.wm.reset();
                self.selected = 0;
                self.boot = true;
                self.scroll.fill(0.);
            }
        }
        if self.menu == 5 && matches!(b.op, Op::Space(_)) {
            return;
        }
        self.menu = 0;
    }
}

#[wasm_bindgen]
impl Desktop {
    pub fn description(&self) -> String {
        self.readable()
    }
}

#[cfg(test)]
mod display_tests {
    use super::display_size;

    #[test]
    fn native_pixel_size_survives_layout_scaling() {
        for (w, h, dpr) in [
            (2560., 1440., 2.),
            (5120., 2880., 1.),
            (390., 844., 3.),
            (1366., 768., 1.25),
            (844., 390., 3.),
            (240., 510., 2.),
        ] {
            let (lw, lh, z) = display_size(w, h, dpr).unwrap();
            assert_eq!((lw * z).round(), (w * dpr).round());
            assert_eq!((lh * z).round(), (h * dpr).round());
        }
        assert!(display_size(0., 900., 2.).is_none());
    }
}
