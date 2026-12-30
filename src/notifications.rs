//! Compare published content across visits. Local drafts never enter this feed.
use super::*;
use Action::*;
use design::*;
use serde::{Deserialize, Serialize};

pub(super) const MENU: u8 = 7;
const PANEL_CHROME: f32 = 162.;
const KEY: &str = "galpi:inbox:v1";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Open(usize),
    Filter,
    ReadAll,
    Quiet,
    Page(i32),
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Source {
    pub key: String,
    version: u64,
}
impl Source {
    pub fn new(key: &str, bytes: &[u8]) -> Self {
        // Stable across browser sessions and compiler versions.
        let version = bytes.iter().fold(0xcbf29ce484222325u64, |v, b| {
            (v ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        });
        Self {
            key: key.into(),
            version,
        }
    }
}
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
enum Change {
    Existing,
    New,
    Updated,
}
#[derive(Serialize, Deserialize)]
struct State {
    source: Source,
    change: Change,
    generation: u64,
    unread: bool,
}
struct Entry {
    state: State,
    title: String,
    kind: &'static str,
    detail: String,
    icon: usize,
    op: Op,
}
#[derive(Default)]
pub(super) struct Inbox {
    entries: Vec<Entry>,
    only_unread: bool,
    pub(super) quiet: bool,
    selected: usize,
    previous: u8,
    failed: bool,
    wheel: f32,
}
impl Inbox {
    pub(super) fn preview(&self, i: usize) -> Option<(usize, &str, &str, bool)> {
        if self.quiet {
            return None;
        }
        self.entries
            .get(i)
            .map(|e| (e.icon, e.kind, e.title.as_str(), e.state.unread))
    }
    fn push(
        &mut self,
        source: Source,
        title: &str,
        kind: &'static str,
        detail: &str,
        icon: usize,
        op: Op,
    ) {
        self.entries.push(Entry {
            state: State {
                source,
                change: Change::Existing,
                generation: 0,
                unread: false,
            },
            title: title.into(),
            kind,
            detail: detail.into(),
            icon,
            op,
        });
    }
    fn reconcile(&mut self, raw: &str) {
        let Ok(prior) = serde_json::from_str::<Vec<State>>(raw) else {
            return;
        };
        let generation = prior
            .iter()
            .map(|p| p.generation)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let mut previous = prior
            .into_iter()
            .map(|p| (p.source.key.clone(), p))
            .collect::<std::collections::BTreeMap<_, _>>();
        for e in &mut self.entries {
            let state = &mut e.state;
            state.change = match previous.remove(&state.source.key) {
                Some(old) if old.source.version == state.source.version => {
                    *state = old;
                    continue;
                }
                Some(_) => Change::Updated,
                None => Change::New,
            };
            state.generation = generation;
            state.unread = true;
        }
        self.entries
            .sort_by_key(|e| std::cmp::Reverse(e.state.generation));
    }
    fn snapshot(&self) -> String {
        serde_json::to_string(
            &self
                .entries
                .iter()
                .filter(|e| !e.state.source.key.starts_with("session:"))
                .map(|e| &e.state)
                .collect::<Vec<_>>(),
        )
        .unwrap()
    }
    fn save(&mut self) {
        self.failed = !storage::write(KEY, &self.snapshot());
    }
    pub fn unread(&self) -> usize {
        self.entries.iter().filter(|e| e.state.unread).count()
    }
    pub fn label(&self, i: usize) -> String {
        self.entries.get(i).map_or_else(String::new, |e| {
            format!(
                "{} · {}{}",
                e.kind,
                e.title,
                if e.state.unread {
                    tr!(" · 읽지 않음", " · Unread")
                } else {
                    ""
                }
            )
        })
    }
    fn visible(&self) -> impl Iterator<Item = usize> + '_ {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| !self.only_unread || e.state.unread)
            .map(|(i, _)| i)
    }
    fn step(&mut self, delta: isize) {
        self.selected = self
            .selected
            .saturating_add_signed(delta)
            .min(self.visible().count().saturating_sub(1));
    }
}

impl Desktop {
    pub(super) fn init_inbox(&mut self) {
        let inbox = &mut self.inbox;
        for (i, p) in self.posts.iter().enumerate() {
            inbox.push(
                Source::new(&p.path, p.source.as_bytes()),
                &p.title,
                if p.dev {
                    tr!("개발 노트", "Dev Notes")
                } else {
                    tr!("글", "Posts")
                },
                &p.meta,
                READER,
                Op::Result(i),
            );
        }
        for (i, a) in self.gallery.albums.iter().enumerate() {
            inbox.push(
                a.source.clone(),
                &a.title,
                tr!("앨범", "Album"),
                &tr_fmt!("사진 {}장", "{} photos", a.photos.len()),
                GALLERY,
                Op::Album(i),
            );
        }
        for (i, source) in self.music.sources.iter().enumerate() {
            inbox.push(
                source.clone(),
                self.music.published_title(i),
                tr!("음악", "Music"),
                tr!("큐레이션", "Mixes"),
                MUSIC,
                Op::Board(dashboard::Action::Mix(i)),
            );
        }
        for (i, p) in self.profile.projects().iter().enumerate() {
            let source = Source::new(
                &format!("project/{}", p.title),
                &serde_json::to_vec(p).unwrap(),
            );
            inbox.push(
                source,
                &p.title,
                tr!("프로젝트", "Projects"),
                &p.status,
                PROJECTS,
                Op::Board(dashboard::Action::Project(i)),
            );
        }
        inbox.quiet = storage::read("galpi:quiet") == "1";
        let raw = storage::read(KEY);
        inbox.reconcile(&raw);
        let snapshot = inbox.snapshot();
        if snapshot != raw {
            inbox.failed = !storage::write(KEY, &snapshot);
        }
    }
    pub(super) fn session_notice(&mut self, kind: toast::Kind, icon: usize, title: &str, op: Op) {
        let inbox = &mut self.inbox;
        let key = format!("session:{icon}");
        inbox.entries.retain(|e| e.state.source.key != key);
        inbox.push(
            Source::new(&key, &[]),
            title,
            if icon == MUSIC {
                tr!("음악", "Music")
            } else {
                tr!("시스템", "System")
            },
            &self.time,
            icon,
            op,
        );
        let mut entry = inbox.entries.pop().unwrap();
        entry.state.unread = true;
        inbox.entries.insert(0, entry);
        inbox.selected = 0;
        self.notify(kind, title);
        self.invalidate();
    }
    pub(super) fn notice_badge(&mut self, b: Rect) {
        if self.inbox.quiet {
            return;
        }
        let n = self.inbox.unread();
        if n == 0 {
            return;
        }
        let x = b.right() - 1.;
        let y = b.y + 2.;
        let rad = (b.w * 0.24).clamp(5., 10.);
        self.canvas.circle(x, y, rad + 1., WHITE);
        self.canvas.circle(x, y, rad, 0xd82f56);
        if rad >= 8. {
            self.canvas.center(
                r(x - rad, y - rad, rad * 2., rad * 2.),
                &if n > 9 { "9+".into() } else { n.to_string() },
                10.,
                WHITE,
                true,
            );
        }
    }
    pub(super) fn toggle_inbox(&mut self) {
        if self.menu == MENU {
            self.menu = self.inbox.previous;
        } else {
            self.inbox.previous = if self.menu == 5 { self.menu } else { 0 };
            self.inbox.selected = 0;
            self.inbox.only_unread = false;
            self.inbox.wheel = 0.;
            self.menu = MENU;
        }
        self.invalidate();
    }
    fn capacity(&self) -> usize {
        (((self.wm.h - 100.).min(530.) - PANEL_CHROME) / 60.)
            .floor()
            .max(1.) as usize
    }
    pub(super) fn notice_action(&mut self, action: Action) {
        if self.menu != MENU {
            return;
        }
        let per = self.capacity();
        let inbox = &mut self.inbox;
        match action {
            Open(i) => {
                let Some(entry) = inbox.entries.get_mut(i) else {
                    return;
                };
                let op = entry.op;
                let editing = match op {
                    Op::Album(_) => self.gallery.draft.is_some(),
                    Op::Board(dashboard::Action::Mix(_)) => self.music.editing(),
                    _ => false,
                };
                if entry.state.unread && !editing {
                    entry.state.unread = false;
                    inbox.save();
                }
                self.menu = 0;
                self.hover = None;
                self.open_content(op);
            }
            Filter => {
                inbox.only_unread = !inbox.only_unread;
                inbox.selected = 0;
            }
            Quiet => {
                inbox.quiet = !inbox.quiet;
                inbox.failed = !storage::write("galpi:quiet", if inbox.quiet { "1" } else { "0" });
            }
            ReadAll => {
                for e in &mut inbox.entries {
                    e.state.unread = false;
                }
                inbox.selected = 0;
                inbox.save();
            }
            Page(d) => {
                self.step_notice(d as isize * per as isize);
                return;
            }
        }
        self.invalidate();
    }
    fn step_notice(&mut self, delta: isize) {
        if delta == 0 {
            return;
        }
        let previous = self.inbox.selected;
        self.inbox.step(delta);
        if previous != self.inbox.selected {
            self.invalidate();
        }
    }
    pub(super) fn notice_wheel(&mut self, dy: f32) {
        self.inbox.wheel += dy;
        let n = (self.inbox.wheel / 52.) as isize;
        self.inbox.wheel %= 52.;
        self.step_notice(n);
    }
    pub(super) fn notice_key(&mut self, key: &str) -> bool {
        match key {
            "Escape" => self.toggle_inbox(),
            "ArrowDown" => self.step_notice(1),
            "ArrowUp" => self.step_notice(-1),
            "PageDown" => self.notice_action(Page(1)),
            "PageUp" => self.notice_action(Page(-1)),
            "Enter" => {
                let index = self.inbox.visible().nth(self.inbox.selected);
                if let Some(i) = index {
                    self.notice_action(Open(i));
                }
            }
            "/" => self.open_search(),
            _ => return false,
        }
        true
    }
}

impl Desktop {
    pub(super) fn notification_panel(&mut self, t: Theme) {
        let (w, h) = (self.wm.w, self.wm.h);
        let width = (w - 24.).min(400.);
        let height = (h - 100.).min(530.);
        let anchor = w * 0.5;
        let panel = r(anchor - width * 0.5, h - height - 78., width, height);
        self.popup_surface(panel, t, Self::paint_notification_panel);
    }
    fn paint_notification_panel(&mut self, panel: Rect, t: Theme) {
        let height = panel.h;
        self.frosted(panel, WINDOW_RADIUS, t);
        self.add(None, panel, Op::Body, "");
        let a = panel.inset(14.);
        let y = a.y;
        let n = self.inbox.unread();
        self.canvas.text(
            r(a.x + 6., y, 99., 34.),
            tr!("알림 센터", "Notifications"),
            19.,
            t.ink,
            true,
        );
        if n > 0 {
            let badge = r(a.x + 96., y + 5., 35., 24.);
            self.canvas.alpha(badge, 12., t.accent, 45);
            self.canvas
                .center(badge, &n.min(999).to_string(), 12., t.accent, true);
        }
        let quiet = r(a.right() - 116., y, 76., 34.);
        let muted = self.inbox.quiet;
        self.control_face(
            quiet,
            Op::Notice(Quiet),
            tr!("방해 금지", "Do not disturb"),
            Tone::toggle(muted),
            t,
        );
        self.add(
            None,
            quiet,
            Op::Notice(Quiet),
            if muted {
                tr!("방해 금지 해제", "Disable Do not disturb")
            } else {
                tr!("방해 금지 켜기", "Enable Do not disturb")
            },
        );
        let close = r(a.right() - 34., y, 34., 34.);
        self.close_button(close, Op::Inbox, tr!("알림 닫기", "Dismiss"), t);
        let tabs = r(a.x, y + 43., 151., 36.);
        self.canvas.alpha(tabs, 12., t.bg, 150);
        for (unread, label, x, width) in [
            (false, tr!("전체", "All"), tabs.x + 3., 55.),
            (true, tr!("읽지 않음", "Unread"), tabs.x + 59., 89.),
        ] {
            let b = r(x, tabs.y + 3., width, 30.);
            let selected = unread == self.inbox.only_unread;
            if selected {
                self.canvas.panel(b, 10., t.bg);
            } else {
                self.add(None, b, Op::Notice(Filter), label);
            }
            self.canvas.center(
                b,
                label,
                13.,
                if selected { t.accent } else { t.muted },
                selected,
            );
        }
        let read = r(a.right() - 92., tabs.y, 92., 36.);
        self.canvas.center(
            read,
            tr!("모두 읽음", "Mark all read"),
            13.,
            if n > 0 { t.accent } else { t.muted },
            true,
        );
        if n > 0 {
            self.add(
                None,
                read,
                Op::Notice(ReadAll),
                tr!("모두 읽음", "Mark all read"),
            );
        }
        let per = self.capacity();
        let selected = self.inbox.selected;
        let page = selected / per;
        let ids = self.inbox.visible().collect::<Vec<_>>();
        let pages = ids.len().div_ceil(per);
        let area = r(a.x, y + 90., a.w, height - PANEL_CHROME);
        widgets::card(&mut self.canvas, area, t);
        if ids.is_empty() {
            self.canvas.center(
                area,
                if self.inbox.only_unread {
                    tr!("모든 알림을 읽었습니다", "You're all caught up")
                } else {
                    tr!("등록된 소식이 없습니다", "No updates yet")
                },
                14.,
                t.muted,
                false,
            );
        }
        let step = area.h / per as f32;
        for (k, &i) in ids.iter().enumerate().skip(page * per).take(per) {
            let b = r(area.x, area.y + (k % per) as f32 * step, area.w, step);
            let op = Op::Notice(Open(i));
            let entry = &self.inbox.entries[i];
            if k == selected || self.hot(op) {
                self.canvas.alpha(
                    b.inset(3.),
                    13.,
                    t.selected,
                    if k == selected { 182 } else { 99 },
                );
            } else if !k.is_multiple_of(per) {
                self.canvas
                    .alpha(r(b.x + 54., b.y, b.w - 66., 1.), 0., t.ink, 24);
            }
            let mid = b.y + b.h / 2.;
            self.canvas.icon(entry.icon, b.x + 28., mid, 35.);
            let x = b.x + 55.;
            let unread = entry.state.unread;
            self.canvas.title_line(
                r(x, mid - 23., b.w - 83., 23.),
                &entry.title,
                14.,
                t.ink,
                true,
            );
            let status = match entry.state.change {
                Change::Existing => "",
                Change::Updated => tr!("수정  ·  ", "Updated  ·  "),
                Change::New => tr!("신규  ·  ", "New  ·  "),
            };
            let detail = if entry.detail.is_empty() {
                String::new()
            } else {
                format!("  ·  {}", entry.detail)
            };
            self.canvas.title_line(
                r(x, mid + 1., b.w - 66., 22.),
                &format!("{status}{}{detail}", entry.kind),
                12.,
                if unread { t.accent } else { t.muted },
                false,
            );
            if unread {
                self.canvas.circle(b.right() - 16., mid, 4., t.accent);
            }
            self.add(None, b, op, tr!("알림 열기", "Open notification"));
        }
        let foot = a.bottom() - 35.;
        let caption = if self.inbox.failed {
            tr!("읽음 상태 저장 실패", "Could not save read status").into()
        } else if pages > 0 {
            tr_fmt!(
                "{} / {}    ·    {}개",
                "{} / {}    ·    {} items",
                page + 1,
                pages,
                ids.len()
            )
        } else {
            String::new()
        };
        self.canvas.text(
            r(a.x + 6., foot, a.w - 100., 35.),
            &caption,
            12.,
            t.muted,
            false,
        );
        if pages > 1 {
            for (d, label) in [
                (-1, tr!("이전 알림 페이지", "Previous notifications")),
                (1, tr!("다음 알림 페이지", "Next notifications")),
            ] {
                let b = r(a.right() - if d < 0 { 83. } else { 39. }, foot, 39., 35.);
                let enabled = if d < 0 { page > 0 } else { page + 1 < pages };
                self.canvas
                    .alpha(b, 11., t.bg, if enabled { 190 } else { 80 });
                let x = b.x + 19.5;
                let y = b.y + 17.5;
                let dx = d as f32 * 2.5;
                self.canvas.line(
                    &[(x - dx, y - 5.), (x + dx, y), (x - dx, y + 5.)],
                    1.7,
                    if enabled { t.ink } else { t.muted },
                );
                if enabled {
                    self.add(None, b, Op::Notice(Page(d)), label);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(items: &[(&str, &str)], raw: &str) -> Inbox {
        let mut inbox = Inbox::default();
        for (i, (name, text)) in items.iter().enumerate() {
            inbox.push(
                Source::new(name, text.as_bytes()),
                name,
                "글",
                "",
                READER,
                Op::Result(i),
            );
        }
        inbox.reconcile(raw);
        inbox
    }
    #[test]
    fn wheel_accumulates_without_redrawing_until_selection_moves() {
        let mut os = Desktop::new("/", &[], true);
        os.inbox = visit(&[("one", "a"), ("two", "b")], "");
        os.toggle_inbox();
        os.dirty = false;
        os.notice_wheel(-52.);
        os.notice_wheel(51.);
        assert!(!os.dirty);
        os.notice_wheel(1.);
        assert_eq!(os.inbox.selected, 1);
        assert!(os.dirty);
        os.dirty = false;
        os.notice_key("ArrowDown");
        assert!(!os.dirty);
    }
    #[test]
    fn session_events_are_private_and_not_persisted() {
        let mut os = Desktop::new("/", &[], true);
        let before = os.inbox.snapshot();
        os.session_notice(toast::Kind::Info, MUSIC, "재생 종료", Op::Launch(MUSIC));
        os.session_notice(toast::Kind::Info, MUSIC, "재생 오류", Op::Launch(MUSIC));
        assert_eq!(os.inbox.unread(), 1);
        assert_eq!(before, os.inbox.snapshot());
        os.inbox.quiet = true;
        assert!(os.inbox.preview(0).is_none());
        assert_eq!(os.inbox.unread(), 1);
    }
    #[test]
    fn changes_survive_reorder_and_read_state_is_per_revision() {
        let initial = visit(&[("a", "1"), ("b", "1"), ("c", "1")], "");
        assert_eq!(initial.unread(), 0);
        let mut next = visit(&[("b", "1"), ("a", "2"), ("d", "1")], &initial.snapshot());
        assert_eq!(next.unread(), 2);
        assert_eq!(next.entries[0].op, Op::Result(1));
        assert_eq!(next.entries[0].state.change, Change::Updated);
        assert_eq!(next.entries[1].state.change, Change::New);
        next.entries[0].state.unread = false;
        let reloaded = visit(&[("d", "1"), ("a", "2")], &next.snapshot());
        assert_eq!(reloaded.unread(), 1);
        let changed = visit(&[("d", "1"), ("a", "3")], &reloaded.snapshot());
        assert_eq!(changed.unread(), 2);
        assert_eq!(changed.entries[0].title, "a");
    }

    #[test]
    fn empty_first_visit_and_damaged_storage() {
        let empty = visit(&[], "").snapshot();
        assert_eq!(visit(&[("a", "1")], &empty).unread(), 1);
        assert_eq!(visit(&[("a", "1")], "invalid").unread(), 0);
    }
    #[test]
    fn unread_filter_and_clear_work_without_opening_content() {
        let mut os = Desktop::new("/", &[], true);
        os.inbox = visit(&[("a", "1"), ("b", "1")], "[]");
        os.toggle_inbox();
        os.notice_action(Filter);
        os.notice_key("ArrowDown");
        assert_eq!(os.inbox.selected, 1);
        os.notice_action(ReadAll);
        assert_eq!(os.inbox.visible().count(), 0);
        os.notice_key("Enter");
        assert_eq!(os.menu, MENU);
        os.notice_key("Escape");
        assert_eq!(os.menu, 5);
    }
}
