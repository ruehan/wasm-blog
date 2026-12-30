use super::*;
use crate::mix::{Entry, Mix, video};
use Action::*;
use design::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Open(usize),
    New,
    Back,
    Edit,
    Export,
    Save,
    Cancel,
    Title,
    Add(bool),
    Change(usize),
    Move(usize, i32),
    Remove(usize),
    Field(bool),
    Apply,
    Discard,
    Track(usize),
    Page(usize),
    Clear,
}
struct Form {
    // None edits the collection title. A block at len() is a new entry.
    index: Option<usize>,
    entry: Entry,
    url: bool,
    cursor: usize,
}
impl Form {
    fn field(&mut self) -> &mut String {
        if self.url {
            self.entry.youtube.as_mut().unwrap()
        } else {
            &mut self.entry.text
        }
    }
    fn focus(&mut self, url: bool) {
        self.url = url;
        self.cursor = self.field().len();
    }
}
#[derive(Default)]
pub(super) struct Music {
    mixes: Vec<Mix>,
    pub sources: Vec<notifications::Source>,
    published: usize,
    pub(super) selected: Option<usize>,
    draft: Option<Mix>,
    form: Option<Form>,
    error: &'static str,
    pub(super) page: usize,
    per: usize,
    pub(super) scroll: f32,
    limit: f32,
    export: String,
}
#[cfg(target_arch = "wasm32")]
const KEY: &str = "galpi:music:v1";
impl Music {
    pub(super) fn editing(&self) -> bool {
        self.draft.is_some()
    }
    pub(super) fn titles(&self) -> impl Iterator<Item = &str> {
        self.mixes.iter().map(|m| m.title.as_str())
    }
    pub(super) fn json(&self, i: usize) -> String {
        serde_json::to_string_pretty(&self.mixes[i]).unwrap()
    }
    pub(super) fn published_date(&self, i: usize) -> String {
        routes::date(&self.mixes[i].date)
    }
    pub(super) fn published_title(&self, i: usize) -> &str {
        &self.mixes[i].title
    }
    pub(super) fn searchable(&self, i: usize) -> String {
        self.mixes[i]
            .blocks
            .iter()
            .map(|e| e.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }
    pub(super) fn featured_link(&self) -> Option<String> {
        self.mixes
            .first()?
            .blocks
            .iter()
            .find_map(|b| b.youtube.as_deref().and_then(video))
    }
    pub(super) fn featured(&self) -> Option<(usize, &str, usize, &str)> {
        let (i, m) = self.mixes.iter().enumerate().next()?;
        Some((
            i,
            &m.title,
            m.songs(),
            m.blocks
                .iter()
                .find(|e| e.youtube.is_some())
                .map_or("", |e| e.text.as_str()),
        ))
    }
    pub fn mount(data: &[u8]) -> Self {
        let mut sources = Vec::new();
        let mut mixes: Vec<Mix> = routes::files(data)
            .filter(|(path, _)| path.starts_with("music/") && path.ends_with(".json"))
            .filter_map(|(path, bytes)| {
                let mix = serde_json::from_slice::<Mix>(bytes)
                    .ok()
                    .filter(Mix::valid)?;
                sources.push(notifications::Source::new(path, bytes));
                Some(mix)
            })
            .collect();
        let published = mixes.len();
        #[cfg(target_arch = "wasm32")]
        if let Ok(Some(json)) = storage::load(KEY)
            && let Ok(local) = serde_json::from_str::<Vec<Mix>>(&json)
        {
            mixes.extend(local.into_iter().filter(Mix::valid));
        }
        mixes.shrink_to_fit();
        Self {
            mixes,
            sources,
            published,
            ..Self::default()
        }
    }
    pub fn navigate(&mut self, idx: Option<usize>) {
        self.selected = idx.filter(|i| *i < self.mixes.len());
        self.scroll = 0.;
        self.page = 0;
        self.error = "";
        self.form = None;
        self.draft = None;
    }
    pub fn label(&self, a: Action, fallback: &str) -> String {
        match a {
            Open(i) => self.mixes[i].title.clone(),
            Track(i) => tr_fmt!(
                "YouTube에서 열기 {}",
                "Open on YouTube {}",
                self.mixes[self.selected.unwrap()].blocks[i].text
            ),
            Change(i) => tr_fmt!("항목 {} 편집", "Edit item {}", i + 1),
            Move(i, d) => tr_fmt!(
                "항목 {} {}",
                "Item {} {}",
                i + 1,
                if d < 0 {
                    tr!("위로", "Up")
                } else {
                    tr!("아래로", "Down")
                }
            ),
            Remove(i) => tr_fmt!("항목 {} 삭제", "Delete item {}", i + 1),
            _ => fallback.to_owned(),
        }
    }
    pub fn description(&self) -> String {
        if let Some(d) = &self.draft {
            return tr_fmt!("큐레이션 편집 · {}", "Edit mix · {}", d.title);
        }
        if let Some(i) = self.selected {
            let m = &self.mixes[i];
            return std::iter::once(m.title.as_str())
                .chain(m.blocks.iter().map(|b| b.text.as_str()))
                .collect::<Vec<_>>()
                .join("\n");
        }
        if self.mixes.is_empty() {
            return tr!("아직 큐레이션이 없습니다", "No mixes yet").into();
        }
        self.mixes
            .iter()
            .map(|m| m.title.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
    fn apply(&mut self) {
        let f = self.form.as_mut().unwrap();
        if f.entry.text.trim().is_empty() {
            self.error = tr!("내용을 입력하세요", "Enter some text");
            return;
        }
        if let Some(url) = &mut f.entry.youtube {
            let Some(link) = video(url) else {
                self.error = tr!("유튜브 영상 주소를 확인하세요", "Check the YouTube link");
                return;
            };
            *url = link;
        }
        let form = self.form.take().unwrap();
        let m = self.draft.as_mut().unwrap();
        if let Some(i) = form.index {
            if i == m.blocks.len() {
                m.blocks.push(form.entry)
            } else {
                m.blocks[i] = form.entry;
            }
            self.page = i / self.per.max(1);
        } else {
            m.title = form.entry.text;
        }
    }
    fn save(&mut self) {
        let draft = self.draft.as_ref().unwrap();
        if !draft.valid() {
            self.error = tr!(
                "제목과 곡을 하나 이상 추가하세요",
                "Add a title and at least one track"
            );
            return;
        }
        let id = self
            .selected
            .filter(|i| *i >= self.published)
            .unwrap_or(self.mixes.len());
        let mut local = self.mixes[self.published..].to_vec();
        if id == self.mixes.len() {
            local.push(draft.clone());
        } else {
            local[id - self.published] = draft.clone();
        }
        #[cfg(target_arch = "wasm32")]
        if storage::save(KEY, &serde_json::to_string(&local).unwrap()).is_err() {
            self.error = tr!("브라우저 저장소를 확인하세요", "Check browser storage");
            return;
        }
        self.mixes.truncate(self.published);
        self.mixes.extend(local);
        self.navigate(Some(id));
    }
}
#[wasm_bindgen]
impl Desktop {
    pub fn music_editing(&self) -> bool {
        self.music_input()
    }
    pub fn take_mix_export(&mut self) -> String {
        std::mem::take(&mut self.music.export)
    }
}
impl Desktop {
    pub(super) fn music_action(&mut self, a: Action) {
        let m = &mut self.music;
        m.error = "";
        match a {
            Open(i) => self.dispatch(MUSIC, abi::OPEN, i as i32),
            Back => self.dispatch(MUSIC, abi::BACK, 0),
            New => {
                m.page = 0;
                m.draft = Some(Mix::default());
                self.music_action(Title);
            }
            Edit => {
                m.page = 0;
                m.draft = Some(m.mixes[m.selected.unwrap()].clone());
            }
            Export => {
                m.export = serde_json::to_string_pretty(&m.mixes[m.selected.unwrap()]).unwrap()
            }
            Cancel => {
                m.draft = None;
                m.page = 0;
            }
            Save => {
                m.save();
                self.vfs.sync_music(m);
                self.kernel.set_volume_len(self.vfs.files.len());
            }
            Page(p) => m.page = p,
            Track(i) => {
                if let Some(link) = m.mixes[m.selected.unwrap()].blocks[i]
                    .youtube
                    .as_deref()
                    .and_then(video)
                {
                    self.link = link;
                }
            }
            Title | Add(_) | Change(_) => {
                let d = m.draft.as_ref().unwrap();
                let (index, entry) = match a {
                    Title => (
                        None,
                        Entry {
                            text: d.title.clone(),
                            youtube: None,
                        },
                    ),
                    Change(i) => (Some(i), d.blocks[i].clone()),
                    _ => (
                        Some(d.blocks.len()),
                        Entry {
                            text: String::new(),
                            youtube: (a == Add(true)).then(String::new),
                        },
                    ),
                };
                m.form = Some(Form {
                    index,
                    cursor: entry.text.len(),
                    entry,
                    url: false,
                });
            }
            Move(i, d) => {
                let j = (i as i32 + d) as usize;
                m.draft.as_mut().unwrap().blocks.swap(i, j);
                m.page = j / m.per.max(1);
            }
            Remove(i) => {
                m.draft.as_mut().unwrap().blocks.remove(i);
            }
            Apply => m.apply(),
            Discard => m.form = None,
            Field(url) => m.form.as_mut().unwrap().focus(url),
            Clear => {
                let f = m.form.as_mut().unwrap();
                f.field().clear();
                f.cursor = 0;
            }
        }
    }
    pub(super) fn music_input(&self) -> bool {
        self.music.form.is_some()
            && self.wm.front == MUSIC
            && self.wm.visible(MUSIC)
            && self.menu == 0
    }
    pub(super) fn music_cursor(&mut self, area: Rect, x: f32, y: f32) {
        let f = self.music.form.as_mut().unwrap();
        let body = area.inset(9.);
        let cursor = f.cursor;
        let text = f.field();
        let mut prefix = text[..cursor].to_string();
        prefix.push('|');
        let offset = (self.canvas.body(body, &prefix, 14., 0, false, f32::MAX) - body.h).max(0.);
        f.cursor = self.canvas.body_hit(body, text, 14., x, y + offset);
    }
    pub(super) fn music_scroll(&mut self, dy: f32) {
        if self.player.open {
            return;
        }
        let m = &mut self.music;
        if m.selected.is_some() && m.draft.is_none() && scroll_offset(&mut m.scroll, dy, m.limit) {
            self.invalidate();
        }
    }
    pub(super) fn music_key(&mut self, key: &str) -> bool {
        if self.player.open {
            use player::Action as Play;
            self.player_action(match key {
                "Escape" => Play::Back,
                " " => Play::Toggle,
                "ArrowLeft" => Play::Step(-1),
                "ArrowRight" => Play::Step(1),
                _ => return false,
            });
            self.invalidate();
            return true;
        }
        if let Some(f) = self.music.form.as_mut() {
            let at = f.cursor;
            let multi = f.index.is_some() && f.entry.youtube.is_none();
            let song = f.entry.youtube.is_some();
            let text = f.field();
            let prev = || text[..at].char_indices().next_back().map_or(0, |(i, _)| i);
            let next = || {
                text[at..]
                    .chars()
                    .next()
                    .map_or(at, |ch| at + ch.len_utf8())
            };
            self.music.error = "";
            match key {
                "Escape" => self.music_action(Discard),
                "Enter" if !multi => {
                    if f.entry.youtube.is_some() && !f.url {
                        f.focus(true)
                    } else {
                        self.music_action(Apply)
                    }
                }
                "Tab" if song => f.focus(!f.url),
                "Home" => f.cursor = 0,
                "End" => f.cursor = text.len(),
                "ArrowLeft" => f.cursor = prev(),
                "ArrowRight" => f.cursor = next(),
                "Backspace" => {
                    let p = prev();
                    text.replace_range(p..at, "");
                    f.cursor = p;
                }
                "Delete" => {
                    let p = next();
                    text.replace_range(at..p, "");
                }
                _ if key.chars().count() == 1 || key == "Enter" => {
                    let s = if key == "Enter" { "\n" } else { key };
                    if (multi || !s.contains(['\n', '\r']))
                        && text.len() < if multi { 65536 } else { 1024 }
                    {
                        text.insert_str(at, s);
                        f.cursor += s.len();
                    }
                }
                _ => return false,
            }
            self.invalidate();
            return true;
        }
        match key {
            "Escape" if self.music.draft.is_some() => self.music_action(Cancel),
            "Escape" if self.music.selected.is_some() => self.music_action(Back),
            "ArrowDown" | "ArrowUp" => {
                self.music_scroll(if key == "ArrowDown" { 48. } else { -48. });
                return true;
            }
            _ => return false,
        }
        self.invalidate();
        true
    }
}

pub(super) fn sleeve(c: &mut Canvas, b: Rect, id: usize) {
    let (top, bottom, ink) = [
        (0xffc67e, 0xd45b61, 0xffdeb0),
        (0x8b91fe, 0x322375, 0xff8db2),
        (0x5ecabb, 0x145361, 0xf5da8e),
    ][id % 3];
    c.enamel(b, 15., top, bottom);
    let x = b.x + b.w * 0.5;
    let y = b.y + b.h * 0.5;
    let r = b.h.min(b.w) * 0.415;
    for (z, color) in [
        (1., 0x131424),
        (0.95, 0x303042),
        (0.93, 0x181925),
        (0.8, 0x29293d),
        (0.79, 0x171723),
        (0.65, 0x303043),
        (0.63, 0x171723),
        (0.42, ink),
        (0.065, 0x151528),
    ] {
        c.circle(x, y, r * z, color);
    }
}
impl Desktop {
    fn mix_button(&mut self, b: Rect, action: Action, label: &'static str, t: Theme) {
        let op = Op::Mix(action);
        self.control_face(
            b,
            op,
            label,
            if matches!(action, New | Apply | Save | Add(true)) {
                Tone::Primary
            } else {
                Tone::Normal
            },
            t,
        );
        self.add(Some(MUSIC), b, op, label);
    }
    pub(super) fn music_window(&mut self, a: Rect, t: Theme) {
        let b = app_body(a);
        if self.player.open {
            self.player_window(b, t);
        } else if self.music.form.is_some() {
            self.music_form(b, t);
        } else if self.music.draft.is_some() {
            self.music_editor(b, t);
        } else if let Some(i) = self.music.selected {
            self.music_read(b, i, t);
        } else {
            self.music_list(b, t);
        }
    }
    fn mix_pages(&mut self, b: Rect, n: usize, per: usize, t: Theme) -> usize {
        self.music.per = per;
        let pages = n.div_ceil(per).max(1);
        let page = self.music.page.min(pages - 1);
        self.music.page = page;
        if pages > 1 {
            self.canvas
                .center(b, &format!("{} / {}", page + 1, pages), 13., t.muted, true);
            for (p, x, name) in [
                (page.wrapping_sub(1), b.x, tr!("이전", "Prev")),
                (page + 1, b.right() - 56., tr!("다음", "Next")),
            ] {
                if p < pages {
                    self.mix_button(r(x, b.y, 56., b.h), Page(p), name, t);
                }
            }
        }
        page * per
    }
    fn music_list(&mut self, b: Rect, t: Theme) {
        self.canvas.text(
            r(b.x, b.y, b.w - 185., 40.),
            if b.w < 360. {
                tr!("음악", "Music")
            } else {
                tr!("음악 큐레이션", "Music")
            },
            if b.w < 420. { 19. } else { 25. },
            t.ink,
            true,
        );
        self.player_button(
            Some(MUSIC),
            r(b.right() - 181., b.y, 77., 38.),
            player::Action::Queue,
            tr!("재생목록", "Playlist"),
            t,
        );
        self.mix_button(
            r(b.right() - 98., b.y, 98., 38.),
            New,
            tr!("+ 새로 쓰기", "+ New"),
            t,
        );
        let n = self.music.mixes.len();
        if n == 0 {
            return self.empty_view(
                r(b.x, b.y + 44., b.w, b.h - 44.),
                MUSIC,
                tr!("아직 큐레이션이 없습니다", "No mixes yet"),
                tr!(
                    "새로 쓰기로 음악과 이야기를 담아 보세요",
                    "Create a mix of music and stories."
                ),
                t,
            );
        }
        let compact = b.h < 340. || b.w < 490.;
        let cols = if compact { 1 } else { (b.w / 250.) as usize }
            .clamp(1, 3)
            .min(n.max(1));
        let gap = 18.;
        let w = (b.w + gap) / cols as f32 - gap;
        let h = if compact {
            104.
        } else {
            (w * 0.65 + 86.).min(b.h - 94.).min(320.)
        };
        let per = cols * (((b.h - 90.) / h) as usize).max(1);
        let start = self.mix_pages(r(b.x, b.bottom() - 35., b.w, 35.), n, per, t);
        for i in start..n.min(start + per) {
            let j = i - start;
            let a = r(
                b.x + (j % cols) as f32 * (w + gap),
                b.y + 54. + (j / cols) as f32 * h,
                w,
                h - 13.,
            );
            let op = Op::Mix(Open(i));
            if self.hot(op) {
                self.canvas.panel(a.inset(-5.), 15., t.hover);
            }
            let cover = if compact {
                r(a.x, a.y, 84., 84.)
            } else {
                r(a.x, a.y, a.w, a.h - 64.)
            };
            sleeve(&mut self.canvas, cover, i);
            let (x, y) = if compact {
                (a.x + 99., a.y + 10.)
            } else {
                (a.x + 2., cover.bottom() + 7.)
            };
            let m = &self.music.mixes[i];
            self.canvas.title_line(
                r(x, y, a.right() - x, 29.),
                &m.title,
                if compact { 16. } else { 19. },
                t.ink,
                true,
            );
            let sub = tr_fmt!(
                "{}곡    ·    {}",
                "{} tracks    ·    {}",
                m.songs(),
                if i < self.music.published {
                    tr!("공개", "Public")
                } else {
                    tr!("이 브라우저", "Local")
                }
            );
            self.canvas
                .text(r(x, y + 30., a.right() - x, 23.), &sub, 13., t.muted, false);
            self.add(Some(MUSIC), a, op, tr!("큐레이션 열기", "Open mix"));
        }
        if n == 0 {
            self.canvas.center(
                b,
                tr!("첫 큐레이션을 만들어보세요", "Create your first mix"),
                14.,
                t.muted,
                false,
            );
        }
    }
    fn music_read(&mut self, b: Rect, i: usize, t: Theme) {
        self.mix_button(r(b.x, b.y, 55., 36.), Back, tr!("목록", "List"), t);
        self.player_button(
            Some(MUSIC),
            r(b.x + 59., b.y, (b.w - 224.).min(76.), 36.),
            player::Action::Queue,
            if b.w < 300. {
                "♫"
            } else {
                tr!("재생목록", "Playlist")
            },
            t,
        );
        self.mix_button(
            r(b.right() - 161., b.y, 86., 36.),
            Export,
            tr!("내보내기", "Export"),
            t,
        );
        self.mix_button(
            r(b.right() - 69., b.y, 69., 36.),
            Edit,
            if i < self.music.published {
                tr!("복사 편집", "Edit a copy")
            } else {
                tr!("편집", "Edit")
            },
            t,
        );
        let m = &self.music.mixes[i];
        let wide = b.w >= 660. && b.h >= 390.;
        let side = (b.w * 0.29).min(242.);
        let cover = if wide {
            r(b.x, b.y + 69., side, side)
        } else {
            r(b.x, b.y + 47., 44., 44.)
        };
        let c = &mut self.canvas;
        sleeve(c, cover, i);
        let meta = tr_fmt!("YouTube   ·   {}곡", "YouTube   ·   {} tracks", m.songs());
        if wide {
            c.title_line(
                r(b.x, cover.bottom() + 13., side, 34.),
                &m.title,
                20.,
                t.ink,
                true,
            );
            c.text(
                r(b.x, cover.bottom() + 48., side, 24.),
                &meta,
                13.,
                t.muted,
                false,
            );
        } else {
            c.title_line(
                r(b.x + 55., cover.y, b.w - 55., 25.),
                &m.title,
                17.,
                t.ink,
                true,
            );
            c.text(
                r(b.x + 55., cover.y + 25., b.w - 55., 19.),
                &meta,
                12.,
                t.muted,
                false,
            );
        }
        let x = if wide { cover.right() + 34. } else { b.x };
        let top = b.y + if wide { 67. } else { 101. };
        let view = r(x, top, b.right() - x - 8., b.bottom() - top);
        let mut used = 0.;
        let mut number = 0;
        for (j, entry) in m.blocks.iter().enumerate() {
            let offset = self.music.scroll - used;
            if entry.youtube.is_some() {
                number += 1;
                let y = top - offset;
                let end = (y + 62.).min(view.bottom());
                let start = y.max(top);
                let op = Op::Mix(Track(j));
                if end > start + 2. {
                    let card = r(x, start, view.w, end - start);
                    c.panel(
                        card,
                        12.,
                        if self.hover == Some(op) || self.focus == Some(op) {
                            t.selected
                        } else {
                            t.head
                        },
                    );
                    if y >= top - 2. && end - y >= 52. {
                        let disk = r(x + 10., y + 10., 42., 42.);
                        sleeve(c, disk, i);
                        c.title_line(
                            r(x + 62., y + 7., view.w - 102., 26.),
                            &entry.text,
                            14.,
                            t.ink,
                            true,
                        );
                        c.text(
                            r(x + 62., y + 33., view.w - 102., 21.),
                            &format!("{number:02}   ·   YouTube"),
                            12.,
                            t.muted,
                            false,
                        );
                        let u = card.right() - 24.;
                        c.line(
                            &[(u - 5., y + 36.), (u + 5., y + 26.), (u - 4., y + 26.)],
                            1.7,
                            t.accent,
                        );
                        c.line(&[(u + 5., y + 26.), (u + 5., y + 35.)], 1.7, t.accent);
                    }
                    self.hits.push(Hit {
                        area: card,
                        op,
                        win: Some(MUSIC),
                        name: "YouTube",
                    });
                }
                used += 62.;
            } else {
                used += c.body(
                    view,
                    &entry.text,
                    if view.w < 400. { 15. } else { 16. },
                    t.ink,
                    false,
                    offset,
                );
            }
            used += 18.;
        }
        self.music.limit = (used - view.h).max(0.);
        if self.music.scroll > self.music.limit {
            self.music.scroll = self.music.limit;
            self.dirty = true;
        }
        c.scroll_rail(
            r(b.right() - 4., top, 4., view.h),
            self.music.scroll,
            self.music.limit,
            t,
        );
    }
    fn music_editor(&mut self, b: Rect, t: Theme) {
        let h = if b.h < 300. { 31. } else { 38. };
        self.mix_button(r(b.x, b.y, 48., h), Cancel, tr!("취소", "Cancel"), t);
        self.mix_button(
            r(b.right() - 51., b.y, 51., h),
            Save,
            tr!("저장", "Save"),
            t,
        );
        let title = r(b.x + 54., b.y, b.w - 111., h);
        let d = self.music.draft.as_ref().unwrap();
        let n = d.blocks.len();
        self.canvas.panel(title, 9., t.head);
        self.canvas.title_line(
            title.inset(5.),
            if d.title.is_empty() {
                tr!("제목 입력", "Enter title")
            } else {
                &d.title
            },
            15.,
            t.ink,
            true,
        );
        self.add(
            Some(MUSIC),
            title,
            Op::Mix(Title),
            tr!("제목 편집", "Edit title"),
        );
        let bar = b.bottom() - h;
        let mid = b.x + b.w * 0.5;
        self.mix_button(
            r(b.x, bar, b.w * 0.5 - 4., h),
            Add(false),
            tr!("+ 글 추가", "+ Add text"),
            t,
        );
        self.mix_button(
            r(mid + 4., bar, b.w * 0.5 - 4., h),
            Add(true),
            tr!("+ 곡 추가", "+ Add track"),
            t,
        );
        let top = b.y + h + 7.;
        let room = bar - top - 8.;
        let per = (((room - 36.) / 51.) as usize).max(1);
        let start = self.mix_pages(r(b.x, bar - 42., b.w, 34.), n, per, t);
        if n == 0 {
            self.canvas.center(
                r(b.x, top, b.w, room - 30.),
                tr!(
                    "글과 곡을 원하는 순서로 추가하세요",
                    "Add tracks and text in any order."
                ),
                13.,
                t.muted,
                false,
            );
        }
        let row = ((room - 36.) / per as f32).min(66.);
        for i in start..(start + per).min(n) {
            let y = top + (i - start) as f32 * row;
            let e = &self.music.draft.as_ref().unwrap().blocks[i];
            let cell = r(b.x, y, b.w - 119., row - 4.);
            let op = Op::Mix(Change(i));
            if self.hot(op) {
                self.canvas.panel(cell, 9., t.hover);
            }
            self.canvas.center(
                r(b.x, y, 30., cell.h),
                if e.youtube.is_some() {
                    tr!("곡", "Track")
                } else {
                    tr!("글", "Posts")
                },
                13.,
                t.accent,
                true,
            );
            self.canvas.title_line(
                r(b.x + 33., y, cell.w - 35., cell.h),
                e.text.lines().next().unwrap_or(""),
                14.,
                t.ink,
                false,
            );
            self.add(Some(MUSIC), cell, op, tr!("편집", "Edit"));
            let y = y + (cell.h - 34.) / 2.;
            if i > 0 {
                self.mix_button(
                    r(b.right() - 116., y, 36., 34.),
                    Move(i, -1),
                    tr!("위", "Up"),
                    t,
                );
            }
            if i + 1 < n {
                self.mix_button(
                    r(b.right() - 76., y, 36., 34.),
                    Move(i, 1),
                    tr!("아래", "Down"),
                    t,
                );
            }
            self.mix_button(
                r(b.right() - 36., y, 36., 34.),
                Remove(i),
                tr!("삭제", "Delete"),
                t,
            );
        }
        if !self.music.error.is_empty() {
            let msg = r(b.x, bar - 40., b.w, 32.);
            self.canvas.panel(msg, 9., t.bg);
            self.canvas.center(msg, self.music.error, 13., t.ink, true);
        }
    }
    fn music_form(&mut self, b: Rect, t: Theme) {
        let f = self.music.form.as_ref().unwrap();
        let song = f.entry.youtube.is_some();
        let heading = if f.index.is_none() {
            tr!("큐레이션 제목", "Mix title")
        } else if song {
            tr!("YouTube 곡", "YouTube track")
        } else {
            tr!("글 쓰기", "Write")
        };
        let w = b.w.min(580.);
        let h = b.h.min(if song {
            266.
        } else if f.index.is_none() {
            208.
        } else {
            460.
        });
        let x = b.x + (b.w - w) / 2.;
        let y = b.y + (b.h - h) / 2.;
        let bottom = y + h;
        self.canvas.text(r(x, y, w, 30.), heading, 18., t.ink, true);
        let ht = if song {
            ((h - 108.) / 2.).min(62.)
        } else {
            h - 99.
        };
        for url in [false, true] {
            if url && !song {
                break;
            }
            let f = self.music.form.as_ref().unwrap();
            let text = if url {
                f.entry.youtube.as_deref().unwrap()
            } else {
                &f.entry.text
            };
            let label = if url {
                tr!("유튜브 주소", "YouTube URL")
            } else if song {
                tr!("아티스트와 곡명", "Artist and track")
            } else {
                tr!("내용 입력", "Enter text")
            };
            let area = r(x, y + 36. + if url { ht + 8. } else { 0. }, w, ht);
            let active = f.url == url;
            let mut shown = if text.is_empty() {
                label.to_string()
            } else {
                text.to_owned()
            };
            if active {
                shown.insert(f.cursor, '|');
            }
            self.canvas.field_face(area, active, t);
            let body = area.inset(9.);
            let height = if active {
                self.canvas
                    .body(body, &shown[..f.cursor + 1], 14., t.ink, false, f32::MAX)
            } else {
                0.
            };
            self.canvas.body(
                body,
                &shown,
                14.,
                if text.is_empty() { t.muted } else { t.ink },
                false,
                (height - body.h).max(0.),
            );
            self.add(Some(MUSIC), area, Op::Mix(Field(url)), label);
        }
        self.canvas.text(
            r(x, bottom - 62., w, 22.),
            self.music.error,
            12.,
            t.ink,
            true,
        );
        self.mix_button(
            r(x, bottom - 38., 64., 38.),
            Clear,
            tr!("지우기", "Clear"),
            t,
        );
        self.mix_button(
            r(x + w - 140., bottom - 38., 64., 38.),
            Discard,
            tr!("취소", "Cancel"),
            t,
        );
        self.mix_button(
            r(x + w - 70., bottom - 38., 70., 38.),
            Apply,
            tr!("완료", "Done"),
            t,
        );
    }
}

#[cfg(test)]
pub(crate) const TEST_MIX: &str = r#"{"title":"Test","blocks":[
{"text":"A"},{"text":"B","youtube":"https://youtu.be/abcdefghijk"},
{"text":"C"},{"text":"D","youtube":"https://youtu.be/12345678901"},{"text":"E"}
]}"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn youtube_only() {
        for s in [
            "https://youtu.be/Ab_cd-01234?si=demo",
            "https://music.youtube.com/watch?list=demo&v=Ab_cd-01234",
            "https://www.youtube.com/shorts/Ab_cd-01234",
        ] {
            assert_eq!(
                video(s).as_deref(),
                Some("https://www.youtube.com/watch?v=Ab_cd-01234")
            );
        }
        for s in [
            "javascript:alert(1)",
            "https://youtube.com.evil/watch?v=Ab_cd-01234",
            "https://youtu.be/123",
            "https://youtu.be/Ab_cd-0123/",
        ] {
            assert!(video(s).is_none());
        }
    }
    #[test]
    fn local_copy_round_trip() {
        let mut data = vec![];
        for s in ["music/test.json", crate::music::TEST_MIX] {
            data.extend((s.len() as u32).to_le_bytes());
            data.extend(s.as_bytes());
        }
        let mut os = Desktop::new("/music/", &data, true);
        os.launch(FILES);
        os.music_action(Open(0));
        os.music_action(Edit);
        os.music_action(Add(false));
        for ch in ["가", "Enter", "다", "ArrowLeft", "나"] {
            os.music_key(ch);
        }
        os.music_action(Apply);
        os.music_action(Move(5, -1));
        os.music_action(Remove(5));
        os.music_action(Save);
        assert_eq!(os.music.selected, Some(1));
        let local = os.vfs.find("music/local-1.json").unwrap();
        os.music_action(Back);
        os.dispatch(FILES, abi::OPEN, local as i32);
        assert_eq!(os.music.selected, Some(1));
        assert_eq!(os.file_text(local), os.music.json(1));
        os.music_action(Export);
        let copy: Mix = serde_json::from_str(&os.take_mix_export()).unwrap();
        assert!(copy.valid());
        assert_eq!(copy.blocks[4].text, "가\n나다");
        assert_ne!(copy.blocks[4].text, os.music.mixes[0].blocks[4].text);
        os.music_action(Back);
        assert!(os.music.selected.is_none());
    }
}
