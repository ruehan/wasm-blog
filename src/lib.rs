mod content;
mod design;
mod routes;
use content::{Post, Style};
mod graphics;
mod ui;
mod wm;
use graphics::Canvas;
use wasm_bindgen::prelude::*;
use wm::*;

#[wasm_bindgen]
pub struct Desktop {
    wm: Manager,
    canvas: Canvas,
    hits: Vec<Hit>,
    controls: Vec<Hit>,
    hover: Option<Op>,
    focus: Option<Op>,
    posts: Vec<Post>,
    folders: Vec<String>,
    folder: Option<usize>,
    page: usize,
    link: String,
    scroll: Vec<f32>,
    limit: f32,
    swipe: Option<f32>,
    selected: usize,
    marks: Vec<bool>,
    filter: bool,
    menu: u8,
    dark: bool,
    time: String,
    boot: bool,
    dirty: bool,
    animating: bool,
    pressed: Option<Op>,
    last: f64,
}
#[wasm_bindgen]
impl Desktop {
    #[wasm_bindgen(constructor)]
    pub fn new(path: &str, data: &[u8], dark: bool, reduced: bool) -> Self {
        let posts = content::mount(data);
        let n = posts.len();
        let mut folders = vec![String::new()];
        for post in &posts {
            let mut path = post.path.as_str();
            while let Some((parent, _)) = path.rsplit_once('/') {
                folders.push(format!("{parent}/"));
                path = parent;
            }
        }
        folders.sort();
        folders.dedup();
        let selected = posts.iter().position(|p| p.url == path).unwrap_or_default();
        let mut wm = Manager::new();
        wm.motion = !reduced;
        Self {
            wm,
            canvas: Canvas::new(),
            hits: vec![],
            controls: vec![],
            hover: None,
            focus: None,
            selected,
            posts,
            folders,
            folder: None,
            page: 0,
            link: String::new(),
            scroll: vec![0.; n],
            limit: 0.,
            swipe: None,
            marks: vec![false; n],
            filter: false,
            menu: 0,
            dark,
            time: String::new(),
            boot: true,
            dirty: true,
            animating: false,
            pressed: None,
            last: 0.,
        }
    }
    pub fn resize(&mut self, w: f32, h: f32, dpr: f32) {
        let w = w.clamp(300., 3840.);
        let h = h.clamp(440., 2160.);
        let scale = dpr.clamp(1., 2.).min((3_000_000. / (w * h)).sqrt());
        self.wm.size(w, h);
        self.canvas.resize(w, h, scale);
        self.dirty = true;
    }
    pub fn clock(&mut self, month: u8, day: u8, hour: u8, minute: u8) {
        self.time = format!("{month}월 {day}일   {hour:02}:{minute:02}");
        self.dirty = true;
    }
    pub fn frame(&mut self, ms: f64) -> bool {
        if !self.dirty && !self.animating {
            return false;
        }
        let dt = (ms - self.last).clamp(1., 40.) as f32;
        self.last = ms;
        let step = 1. - (-dt / 44.).exp();
        self.animating = self.wm.tick(step);
        self.dirty = false;
        self.draw();
        if self.boot {
            self.boot = false;
            self.dirty = true;
        }
        true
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
        self.canvas.buf.width()
    }
    pub fn height(&self) -> u32 {
        self.canvas.buf.height()
    }
    pub fn active(&self) -> usize {
        self.selected
    }
    pub fn count(&self) -> usize {
        self.controls.len()
    }
    pub fn label(&self, index: usize) -> String {
        let hit = self.controls[index];
        match hit.op {
            Op::Pick(i) => self.posts[i].title.clone(),
            Op::Link(i) => self.posts[self.selected]
                .blocks
                .get(i)
                .map(|b| b.text.clone())
                .unwrap_or_default(),
            Op::Folder(i) => self.folders[i].clone(),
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
        if let Some(b) = self.controls.get(index).copied() {
            self.run(b);
        }
    }
    pub fn highlight(&mut self, index: i32) {
        self.focus = self.controls.get(index as usize).map(|a| a.op);
        self.dirty = true;
    }
    pub fn cursor(&self, x: f32, y: f32) -> String {
        let s = match self.at(x, y).map(|b| b.op) {
            Some(Op::Split | Op::Size(1 | 2)) => "ew-resize",
            Some(Op::Size(4 | 8)) => "ns-resize",
            Some(Op::Size(5 | 10)) => "nwse-resize",
            Some(Op::Size(_)) => "nesw-resize",
            Some(Op::Move) if !self.wm.mobile => "grab",
            Some(Op::None | Op::Body | Op::Move) | None => "default",
            _ => "pointer",
        };
        s.into()
    }
    pub fn pointer(&mut self, phase: u8, x: f32, y: f32) {
        let hit = self.at(x, y);
        let op = hit.map(|b| b.op);
        match phase {
            0 => {
                self.pressed = op;
                self.swipe = hit
                    .filter(|b| b.win == Some(READER) && b.op == Op::Body)
                    .map(|_| y);
                self.focus = None;
                if let Some(b) = hit
                    && let Some(i) = b.win
                {
                    self.wm.begin(i, b.op, x, y);
                }
                self.dirty = true;
            }
            1 => {
                if let Some(previous) = self.swipe {
                    self.scroll_by(previous - y);
                    self.swipe = Some(y);
                } else if self.wm.dragging() {
                    self.wm.update(x, y);
                    self.dirty = true;
                } else if self.hover != op {
                    self.hover = op;
                    self.dirty = true;
                }
            }
            2 => {
                if self.wm.dragging() {
                    self.wm.update(x, y);
                    self.wm.end(false);
                } else if self.pressed == op {
                    if let Some(b) = hit {
                        self.run(b);
                    } else {
                        self.menu = 0;
                    }
                }
                self.pressed = None;
                self.swipe = None;
                self.dirty = true;
            }
            3 => {
                self.wm.end(true);
                self.pressed = None;
                self.swipe = None;
                self.dirty = true;
            }
            4 if !self.wm.mobile && op == Some(Op::Move) => {
                self.wm.maximize(self.wm.front);
                self.dirty = true;
            }
            _ => {}
        }
    }
    pub fn key(&mut self, key: &str, alt: bool) -> bool {
        let f = self.wm.front;
        match (key, alt) {
            ("Escape", _) => {
                self.menu = 0;
                self.pressed = None;
                self.swipe = None;
                self.wm.end(true);
            }
            ("1", true) => self.wm.show(FILES),
            ("2", true) => self.wm.show(READER),
            ("t" | "T", true) => self.wm.tile(),
            ("d" | "D", true) => self.wm.desktop(),
            ("m" | "M", true) if self.wm.open(f) => self.wm.hide(f, false),
            ("Enter", true) if self.wm.open(f) && !self.wm.mobile => self.wm.maximize(f),
            ("ArrowDown", false) => self.scroll_by(48.),
            ("ArrowUp", false) => self.scroll_by(-48.),
            ("ArrowRight", false) => self.cycle(1),
            ("ArrowLeft", false) => self.cycle(-1),
            _ => return false,
        }
        self.dirty = true;
        true
    }
    pub fn wheel(&mut self, x: f32, y: f32, dy: f32) {
        if self.at(x, y).and_then(|b| b.win) == Some(READER) {
            self.scroll_by(dy);
        }
    }
    pub fn address(&self) -> String {
        self.posts
            .get(self.selected)
            .map(|p| p.url.clone())
            .unwrap_or_else(|| "/".into())
    }
    pub fn take_link(&mut self) -> String {
        std::mem::take(&mut self.link)
    }
    pub fn navigate(&mut self, path: &str) {
        let i = self
            .posts
            .iter()
            .position(|p| p.url == path)
            .unwrap_or_default();
        self.pick(i);
        self.dirty = true;
    }
}
impl Desktop {
    fn scroll_by(&mut self, dy: f32) {
        if !self.posts.is_empty() && self.wm.visible(READER) {
            self.scroll[self.selected] = (self.scroll[self.selected] + dy).clamp(0., self.limit);
            self.dirty = true;
        }
    }
    fn at(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits.iter().rev().find(|b| b.area.has(x, y)).copied()
    }
    fn cycle(&mut self, d: i32) {
        if !self.posts.is_empty() {
            self.pick((self.selected as i32 + d).rem_euclid(self.posts.len() as i32) as usize)
        }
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
    fn pick(&mut self, i: usize) {
        self.selected = i;
        self.wm.show(READER);
        self.menu = 0;
    }
    fn run(&mut self, b: Hit) {
        let f = b.win.unwrap_or(self.wm.front);
        if let Some(i) = b.win {
            self.wm.show(i);
        }
        self.dirty = true;
        match b.op {
            Op::Menu(i) => {
                self.menu = if self.menu == i { 0 } else { i };
                return;
            }
            Op::None | Op::Move | Op::Body | Op::Size(_) | Op::Split => {}
            Op::Min => self.wm.hide(f, false),
            Op::Max => self.wm.maximize(f),
            Op::Close => self.wm.hide(f, true),
            Op::Pick(i) => self.pick(i),
            Op::Cycle(d) => self.cycle(d),
            Op::Pin(i) => self.marks[i] = !self.marks[i],
            Op::Filter => {
                self.filter = !self.filter;
                self.page = 0;
            }
            Op::Browse => {
                self.folder = if self.folder.is_some() { None } else { Some(0) };
                self.filter = false;
                self.page = 0;
            }
            Op::Folder(i) => {
                self.folder = Some(i);
                self.page = 0;
            }
            Op::Up => {
                let name = self.folders[self.folder.unwrap_or_default()].trim_end_matches('/');
                let parent = name.rfind('/').map(|idx| &name[..=idx]).unwrap_or("");
                self.folder = self.folders.iter().position(|s| s == parent);
                self.page = 0;
            }
            Op::Page(d) => self.page = self.page.saturating_add_signed(d as isize),
            Op::Link(i) => self.follow(i),
            Op::Launch(i) => self.wm.show(i),
            Op::Tile => self.wm.tile(),
            Op::Desktop => self.wm.desktop(),
            Op::Dark => {
                self.dark = !self.dark;
                return;
            }
            Op::Motion => {
                self.wm.motion = !self.wm.motion;
                return;
            }
            Op::Reset => self.wm.reset(),
            Op::Reboot => {
                self.wm.reset();
                self.boot = true;
                self.filter = false;
                self.selected = 0;
                self.scroll.fill(0.);
                self.folder = None;
                self.page = 0;
            }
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
