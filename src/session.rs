//! Recreate guest processes by replaying public navigation events. Never persist
//! process memory, terminal input, drafts, or transient rendering state.
use super::*;
use dashboard::Action::{Mix, Photo, Project};
use serde::{Deserialize, Serialize};

pub(super) const KEY: &str = "galpi:session:v1";

#[derive(Serialize, Deserialize)]
struct Session {
    #[serde(default)]
    finish: personal::Finish,
    wm: Manager,
    dashboard: bool,
    #[serde(default)]
    names: [String; 3],
    palette: usize,
    accent: usize,
    dark: bool,
    wallpaper: usize,
    #[serde(default)]
    brightness: Option<u8>,
    shortcuts: bool,
    icons: [Option<(f32, f32)>; 3],
    folder: Option<String>,
    list: bool,
    filter: bool,
    page: usize,
    cwd: String,
    article: Option<String>,
    reading: f32,
    #[serde(default)]
    bookmarks: Vec<String>,
    #[serde(default)]
    gallery_page: usize,
    #[serde(default)]
    project_page: usize,
    #[serde(default)]
    music_page: usize,
    album: Option<String>,
    photo: Option<String>,
    info: bool,
    music: Option<String>,
    project: Option<String>,
    tab: usize,
    offsets: [f32; 4],
}

impl Session {
    fn capture(os: &Desktop) -> Self {
        let path = |target: Op| {
            os.vfs
                .files
                .iter()
                .find(|f| f.target == target)
                .map(|f| f.path.clone())
        };
        let album = os.gallery.album;
        Self {
            finish: os.personal.finish.clone(),
            wm: os.wm.clone(),
            dashboard: os.menu == 5 || (os.menu == overview::MENU && os.overview.previous == 5),
            names: os.overview.names.clone(),
            palette: os.palette,
            accent: os.accent,
            dark: os.dark,
            wallpaper: os.wallpaper,
            brightness: Some(os.brightness),
            shortcuts: os.shortcuts,
            icons: os.icons,
            folder: os.folder.map(|i| os.vfs.folders[i].clone()),
            list: os.list_view,
            filter: os.filter,
            page: os.page,
            cwd: os.terminal.cwd.clone(),
            article: if os.notes.index {
                None
            } else {
                os.posts.get(os.selected).map(|p| p.path.clone())
            },
            bookmarks: os
                .posts
                .iter()
                .zip(&os.marks)
                .filter(|(_, marked)| **marked)
                .map(|(p, _)| p.path.clone())
                .collect(),
            gallery_page: os.gallery.page,
            project_page: os.projects.page,
            music_page: os.music.page,
            reading: os.scroll.get(os.selected).copied().unwrap_or_default(),
            album: album.and_then(|a| path(Op::Album(a))),
            photo: album
                .zip(os.gallery.photo)
                .and_then(|(a, i)| path(Op::Board(Photo(a, i)))),
            info: os.gallery.info,
            music: os.music.selected.and_then(|id| path(Op::Board(Mix(id)))),
            project: os
                .projects
                .selected
                .and_then(|id| path(Op::Board(Project(id)))),
            tab: os.profile.tab,
            offsets: [
                os.gallery.offset,
                os.music.scroll,
                os.projects.offset,
                os.profile.offset,
            ],
        }
    }
    fn valid(&self) -> bool {
        self.wm.valid_session()
            && self.palette < design::PALETTES.len()
            && self.accent < design::ACCENTS.len()
            && self.wallpaper < wallpaper::names().len()
            && self.tab < abi::PROFILE_TABS as usize
            && self
                .icons
                .iter()
                .flatten()
                .all(|(x, y)| x.is_finite() && y.is_finite())
            && self
                .offsets
                .iter()
                .chain([&self.reading])
                .all(|v| v.is_finite() && *v >= 0.)
    }
}

impl Desktop {
    pub(super) fn store_session(&mut self) {
        if self.wm.dragging() || self.wm.w == 0. {
            return;
        }
        let Ok(raw) = serde_json::to_string(&Session::capture(self)) else {
            return;
        };
        if self.saved_session != raw && storage::write(KEY, &raw) {
            self.saved_session = raw;
        }
    }
    pub(super) fn restore_session(&mut self, raw: &str, reduced: bool) -> bool {
        let Ok(mut s) = serde_json::from_str::<Session>(raw).or_else(|err| {
            // Add missing apps to layouts saved before Timeline or Studio.
            let mut v: serde_json::Value = serde_json::from_str(raw)?;
            let Some(wm) = v.get_mut("wm") else {
                return Err(err);
            };
            let old = wm["windows"].as_array().map_or(0, Vec::len);
            if !(TIMELINE..N).contains(&old) {
                return Err(err);
            }
            let defaults = serde_json::to_value(Manager::new())?;
            for id in old..N {
                for key in ["windows", "order", "slots", "parked"] {
                    if let Some(a) = wm[key].as_array_mut() {
                        a.push(defaults[key][id].clone());
                    }
                }
                for i in 0..3 {
                    if let Some(a) = wm
                        .get_mut("places")
                        .and_then(|v| v.get_mut(i))
                        .and_then(serde_json::Value::as_array_mut)
                    {
                        a.push(id.into());
                    }
                    if let Some(rows) = wm
                        .get_mut("ratios")
                        .and_then(|v| v.get_mut(i))
                        .and_then(serde_json::Value::as_array_mut)
                    {
                        for row in rows.iter_mut() {
                            if let Some(a) = row.as_array_mut() {
                                a.push(0.into());
                            }
                        }
                        rows.push(serde_json::json!(vec![0; id]));
                    }
                }
            }
            serde_json::from_value(v)
        }) else {
            return false;
        };
        if !s.valid() || !s.finish.valid() {
            return false;
        }
        let target = |path: &Option<String>| {
            path.as_deref()
                .and_then(|p| self.vfs.find(p))
                .map(|i| self.vfs.files[i].target)
        };
        let (article, album, photo, music, project) = (
            target(&s.article),
            target(&s.album),
            target(&s.photo),
            target(&s.music),
            target(&s.project),
        );
        self.overview.names = s.names.map(|n| overview::clean(&n));
        self.palette = s.palette;
        self.accent = s.accent;
        self.dark = s.dark;
        self.wallpaper = s.wallpaper;
        self.brightness = s.brightness.unwrap_or(100).clamp(25, 100);
        self.shortcuts = s.shortcuts;
        self.icons = s.icons;
        self.list_view = s.list;
        for path in &s.bookmarks {
            if let Some(id) = self.vfs.find(path)
                && let Some(mark) = self.marks.get_mut(id)
            {
                *mark = true;
            }
        }
        if s.wm.windows[STUDIO].state != State::Closed {
            s.wm.hide(STUDIO, true);
        }
        s.wm.motion &= !reduced;
        s.wm.size(s.wm.w, s.wm.h);
        // Launching a guest normally changes focus and slot order. Apply the
        // saved manager only after each guest has recovered its internal state.
        for id in 0..N {
            if s.wm.windows[id].state == State::Closed {
                continue;
            }
            self.launch(id);
            match id {
                FILES => {
                    if let Some(path) = &s.folder {
                        let dir = self.vfs.folder(path.trim_end_matches('/')).unwrap_or(0);
                        self.dispatch(FILES, abi::FOLDER, dir as i32);
                    } else {
                        self.dispatch(FILES, abi::LIST, 0);
                    }
                    if s.filter {
                        self.dispatch(FILES, abi::FILTER, 0);
                    }
                    self.dispatch(
                        FILES,
                        abi::PAGE,
                        s.page.min(self.vfs.files.len() + self.vfs.folders.len()) as i32,
                    );
                }
                TERM => {
                    if self.vfs.folders.contains(&s.cwd) {
                        self.terminal.cwd = s.cwd.clone();
                    }
                }
                READER => {
                    if let Some(Op::Result(i)) = article {
                        self.pick(i);
                        self.scroll[i] = s.reading;
                    }
                }
                GALLERY => {
                    if let Some(Op::Album(a)) = album {
                        self.dispatch(GALLERY, abi::FOLDER, a as i32);
                        if let Some(Op::Board(Photo(parent, i))) = photo
                            && parent == a
                        {
                            self.dispatch(GALLERY, abi::OPEN, i as i32);
                            self.gallery.info = s.info;
                            self.gallery.offset = s.offsets[0];
                        }
                    }
                    self.gallery.page = s.gallery_page;
                }
                MUSIC => {
                    self.music.page = s.music_page;
                    if let Some(Op::Board(Mix(i))) = music {
                        self.dispatch(MUSIC, abi::OPEN, i as i32);
                        self.music.scroll = s.offsets[1];
                    }
                }
                PROJECTS => {
                    self.projects.page = s.project_page;
                    if let Some(Op::Board(Project(i))) = project {
                        self.dispatch(PROJECTS, abi::OPEN, i as i32);
                        self.projects.offset = s.offsets[2];
                    }
                }
                PROFILE => {
                    self.dispatch(PROFILE, abi::OPEN, s.tab as i32);
                    self.profile.offset = s.offsets[3];
                }
                _ => {}
            }
        }
        self.personal.finish = s.finish;
        self.apply_finish();
        self.wm = s.wm;
        self.menu = if s.dashboard { 5 } else { 0 };
        self.saved_session = raw.to_owned();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn volume(fields: &[&str]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for s in fields {
            bytes.extend((s.len() as u32).to_le_bytes());
            bytes.extend(s.as_bytes());
        }
        bytes
    }
    fn desktop(fields: &[&str]) -> Desktop {
        let mut os = Desktop::new("/", &volume(fields), false);
        os.wm.size(1440., 900.);
        os.menu = 0;
        os
    }

    #[test]
    fn expands_previous_desktop_without_losing_open_apps() {
        for count in [GARAGE, STUDIO, TIMELINE] {
            let mut old = desktop(&[]);
            old.launch(TERM);
            old.accent = 2;
            let mut v = serde_json::to_value(Session::capture(&old)).unwrap();
            v.as_object_mut().unwrap().remove("finish");
            let wm = v.get_mut("wm").unwrap();
            for removed in (count..N).rev() {
                for key in ["windows", "parked"] {
                    wm[key].as_array_mut().unwrap().pop();
                }
                for key in ["order", "slots"] {
                    wm[key].as_array_mut().unwrap().retain(|id| id != removed);
                }
                for i in 0..3 {
                    wm["places"][i]
                        .as_array_mut()
                        .unwrap()
                        .retain(|id| id != removed);
                    let rows = wm
                        .get_mut("ratios")
                        .and_then(|v| v.get_mut(i))
                        .and_then(serde_json::Value::as_array_mut)
                        .unwrap();
                    rows.pop();
                    for row in rows {
                        row.as_array_mut().unwrap().pop();
                    }
                }
            }
            let mut restored = desktop(&[]);
            assert!(restored.restore_session(&v.to_string(), false));
            assert!(restored.wm.visible(TERM));
            assert!(!restored.wm.open(TIMELINE));
            assert_eq!(restored.accent, 2);
            assert!(!restored.wm.open(STUDIO));
        }
    }

    #[test]
    fn restore_does_not_authorize_a_private_window() {
        let mut os = desktop(&[]);
        os.launch(FILES);
        os.studio_session(true);
        os.open_studio();
        let raw = serde_json::to_string(&Session::capture(&os)).unwrap();
        let mut guest = desktop(&[]);
        assert!(guest.restore_session(&raw, true));
        assert!(guest.wm.visible(FILES));
        assert!(!guest.wm.visible(STUDIO));
        assert!(guest.kernel.info(STUDIO).is_none());
    }
    #[test]
    fn restore_processes_tiles_and_appearance() {
        let data = [
            "posts/a.md",
            "# A",
            "gallery/a.txt",
            "여행\n설명\n@coast|해안|저녁\n@alpine|산|아침",
            "music/test.json",
            crate::music::TEST_MIX,
        ];
        let mut os = desktop(&data);
        os.launch(FILES);
        os.pick(0);
        os.scroll[0] = 145.;
        os.marks[0] = true;
        os.wm.tick(1.);
        let d = os.wm.dividers()[0].unwrap();
        os.wm.begin(FILES, Op::Split(0, d.vertical), 0., 0.);
        os.wm.update(56., 56.);
        os.wm.end(false);
        os.wm.tick(1.);
        let left = os.wm.windows[FILES].pos;
        let focused = os.wm.front;
        os.wm.switch(2);
        os.open_content(Op::Board(Photo(0, 1)));
        os.open_content(Op::Board(Mix(0)));
        os.launch(TERM);
        os.terminal.line = "not-saved".into();
        os.wm.hide(TERM, false);
        os.dark = true;
        os.wallpaper = 3;
        os.brightness = 65;
        os.accent = 4;
        os.palette = 1;
        os.store_session();
        assert!(!os.saved_session.contains("not-saved"));
        let mut restored = desktop(&data);
        assert!(restored.restore_session(&os.saved_session, false));
        assert_eq!(restored.wm.space, 2);
        assert_eq!(restored.wm.windows[TERM].state, State::Hidden);
        assert!(restored.kernel.info(TERM).is_some());
        assert!(restored.dark);
        assert_eq!(restored.brightness, 65);
        assert_eq!(
            (restored.palette, restored.accent, restored.wallpaper),
            (1, 4, 3)
        );
        assert_eq!(restored.music.selected, Some(0));
        assert_eq!(restored.gallery.photo, Some(1));
        restored.slide(1);
        assert_eq!(restored.gallery.photo, Some(0));
        restored.wm.switch(1);
        restored.wm.tick(1.);
        assert_eq!(restored.wm.windows[FILES].pos, left);
        assert_eq!(restored.scroll[0], 145.);
        assert!(restored.marks[0]);
        restored.wm.size(390., 700.);
        assert_eq!(restored.wm.front, focused);
        assert!(restored.wm.visible(focused));
    }

    #[test]
    fn paths_survive_reordering_and_missing_items_fall_back() {
        let mut os = desktop(&[
            "posts/z.md",
            "# Z",
            "gallery/a.txt",
            "여행\n설명\n@coast|해안|저녁",
        ]);
        os.pick(0);
        os.open_content(Op::Board(Photo(0, 0)));
        os.store_session();
        let mut next = desktop(&[
            "posts/a.md",
            "# A",
            "posts/z.md",
            "# Z",
            "gallery/a.txt",
            "여행\n설명\n@alpine|산|아침",
        ]);
        assert!(next.restore_session(&os.saved_session, true));
        assert!(!next.wm.motion);
        assert_eq!(next.posts[next.selected].title, "Z");
        assert_eq!(next.gallery.album, Some(0));
        assert_eq!(next.gallery.photo, None);
        let mut empty = desktop(&[]);
        assert!(empty.restore_session(&os.saved_session, false));
        assert!(empty.notes.index);
        assert_eq!(empty.gallery.album, None);
    }

    #[test]
    fn bad_state_is_ignored_before_launch() {
        let mut os = desktop(&[]);
        os.launch(FILES);
        os.store_session();
        let mut raw: serde_json::Value = serde_json::from_str(&os.saved_session).unwrap();
        raw["wm"]["places"][0][1] = 0.into();
        let mut next = desktop(&[]);
        assert!(!next.restore_session(&raw.to_string(), false));
        assert!(!next.restore_session("broken", false));
        assert!(next.kernel.info(FILES).is_none());
    }
}
