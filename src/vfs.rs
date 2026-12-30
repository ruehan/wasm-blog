//! Virtual paths point at mounted app content. File IDs never index the host filesystem.
use super::*;
use dashboard::Action::{Bio, Mix, Photo, Project};

pub(super) struct File {
    pub path: String,
    pub title: String,
    pub icon: usize,
    pub target: Op,
}
#[derive(Default)]
pub(super) struct Volume {
    pub folders: Vec<String>,
    pub files: Vec<File>,
    paths: std::collections::BTreeMap<String, usize>,
}

fn slug(title: &str) -> String {
    let name = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase();
    if name.is_empty() { "item".into() } else { name }
}

pub(super) const HOME: &str = "home/galpi";
const MOUNTS: [(&str, &str); 4] = [
    ("home/galpi/Documents/개발 노트/", "posts/"),
    ("home/galpi/Documents/프로젝트/", "projects/"),
    ("home/galpi/Pictures/", "gallery/"),
    ("home/galpi/Music/", "music/"),
];
fn canonical(path: &str) -> String {
    if path == "home/galpi/profile.json" {
        return "profile.json".into();
    }
    for (alias, base) in MOUNTS {
        if let Some(rest) = path.strip_prefix(alias) {
            return format!("{base}{rest}");
        }
    }
    path.into()
}
impl Volume {
    pub fn home(&self) -> usize {
        self.folder(HOME).unwrap()
    }
    pub fn display_path(&self, i: usize) -> String {
        let path = &self.files[i].path;
        if path == "profile.json" {
            return format!("/{HOME}/{path}");
        }
        for (alias, base) in MOUNTS {
            if let Some(rest) = path.strip_prefix(base) {
                return format!("/{alias}{rest}");
            }
        }
        format!("/{path}")
    }
    fn push(&mut self, path: String, title: &str, icon: usize, target: Op) {
        let mut name = path.clone();
        let mut n = 1;
        while self.paths.contains_key(&name) {
            n += 1;
            name = match path.rsplit_once('.') {
                Some((base, ext)) => format!("{base}-{n}.{ext}"),
                None => format!("{path}-{n}"),
            };
        }
        self.paths.insert(name.clone(), self.files.len());
        self.files.push(File {
            path: name,
            title: title.into(),
            icon,
            target,
        });
    }

    pub fn mount(
        posts: &[Post],
        gallery: &gallery::Gallery,
        music: &music::Music,
        profile: &profile::Profile,
    ) -> Self {
        let mut v = Self::default();
        // The reader's document IDs are the first contiguous range of the volume.
        for (i, p) in posts.iter().enumerate() {
            v.push(p.path.clone(), &p.title, READER, Op::Result(i));
        }
        for (a, album) in gallery.albums.iter().enumerate() {
            let dir = album.source.key.strip_suffix(".txt").unwrap();
            v.push(
                format!("{dir}/album.txt"),
                &album.title,
                GALLERY,
                Op::Album(a),
            );
            for (i, p) in album.photos.iter().enumerate() {
                v.push(
                    format!("{dir}/{}.photo", slug(&p.title)),
                    &p.title,
                    GALLERY,
                    Op::Board(Photo(a, i)),
                );
            }
        }
        for (i, p) in profile.projects().iter().enumerate() {
            v.push(
                format!("projects/{}.json", slug(&p.title)),
                &p.title,
                PROJECTS,
                Op::Board(Project(i)),
            );
        }
        if profile.populated {
            v.push(
                "profile.json".into(),
                profile.summary().0,
                PROFILE,
                Op::Board(Bio),
            );
        }
        for (id, name) in [
            (PREFS, "Settings"),
            (MONITOR, "Monitor"),
            (TERM, "Terminal"),
        ] {
            v.push(
                format!("{HOME}/System/{name}.app"),
                app_names()[id],
                id,
                Op::Launch(id),
            );
        }
        v.sync_music(music);
        v.folders = vec![String::new(), "music/".into()];
        for file in &v.files {
            for (i, _) in file.path.match_indices('/') {
                v.folders.push(file.path[..=i].to_string());
            }
        }
        // Mount aliases without creating a second file ID or reader handle.
        let originals = v.folders.clone();
        v.folders.push(format!("{HOME}/Documents/"));
        for (alias, base) in MOUNTS {
            v.folders.push(alias.into());
            for path in &originals {
                if let Some(rest) = path.strip_prefix(base) {
                    v.folders.push(format!("{alias}{rest}"));
                }
            }
        }
        v.folders.sort();
        v.folders.dedup();
        v
    }
    // Saved mixes can be appended or renamed during a session. Other IDs stay stable.
    pub fn sync_music(&mut self, music: &music::Music) {
        while self.files.last().is_some_and(|f| f.icon == MUSIC) {
            let file = self.files.pop().unwrap();
            self.paths.remove(&file.path);
        }
        for (i, title) in music.titles().enumerate() {
            let path = music
                .sources
                .get(i)
                .map(|s| s.key.clone())
                .unwrap_or_else(|| format!("music/local-{}.json", i + 1 - music.sources.len()));
            self.push(path, title, MUSIC, Op::Board(Mix(i)));
        }
    }
    pub fn folder(&self, path: &str) -> Option<usize> {
        self.folders
            .iter()
            .position(|f| f.trim_end_matches('/') == path)
    }
    pub fn find(&self, path: &str) -> Option<usize> {
        self.paths
            .get(&canonical(path.trim_start_matches('/')))
            .copied()
    }
    pub fn children(&self, id: usize) -> impl Iterator<Item = Op> + '_ {
        let prefix = &self.folders[id];
        let source = canonical(prefix);
        let child = move |path: &str| {
            path.strip_prefix(prefix)
                .is_some_and(|s| !s.is_empty() && !s.trim_end_matches('/').contains('/'))
        };
        self.folders
            .iter()
            .enumerate()
            .filter_map(move |(i, f)| child(f).then_some(Op::Folder(i)))
            .chain(self.files.iter().enumerate().filter_map(move |(i, f)| {
                (if prefix == "home/galpi/" {
                    f.path == "profile.json"
                } else {
                    f.path
                        .strip_prefix(&source)
                        .is_some_and(|s| !s.contains('/'))
                })
                .then_some(Op::Pick(i))
            }))
    }
    pub fn name(&self, op: Op) -> &str {
        match op {
            Op::Folder(i) => {
                let path = &self.folders[i];
                let last = path
                    .trim_end_matches('/')
                    .rsplit_once('/')
                    .map_or(0, |(dir, _)| dir.len() + 1);
                &path[last..]
            }
            Op::Pick(i) => self.files[i].path.rsplit('/').next().unwrap(),
            _ => unreachable!(),
        }
    }
}

impl Desktop {
    pub(super) fn file_text(&self, id: usize) -> String {
        match self.vfs.files[id].target {
            Op::Result(i) => self.posts[i].source.clone(),
            Op::Album(a) => {
                let album = &self.gallery.albums[a];
                format!(
                    "{}\n{}\n{}",
                    album.title,
                    album.description(),
                    album
                        .photos
                        .iter()
                        .map(|p| p.title.as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                )
            }
            Op::Board(Photo(a, i)) => {
                let photo = &self.gallery.albums[a].photos[i];
                format!("{}\n{}", photo.title, photo.description())
            }
            Op::Board(Mix(i)) => self.music.json(i),
            Op::Board(Project(i)) => {
                serde_json::to_string_pretty(&self.profile.projects()[i]).unwrap()
            }
            Op::Board(Bio) => self.profile.json(),
            Op::Launch(id) => format!("Galpi OS · {}", app_names()[id]),
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Desktop {
        let mut volume = vec![];
        for s in [
            "posts/dev/entry.md",
            "# 글",
            "gallery/trips.txt",
            "여행\n설명\n@coast|여름|바다\n@opal|여름|하늘",
            "profile.json",
            r#"{"name":"Jane","projects":[{"title":"Demo App"}]}"#,
        ] {
            volume.extend((s.len() as u32).to_le_bytes());
            volume.extend(s.as_bytes());
        }
        Desktop::new("/", &volume, true)
    }
    #[test]
    fn terminal_completes_and_matches_lines() {
        let mut os = fixture();
        os.launch(TERM);
        os.terminal.line = "gre".into();
        os.type_key("Tab");
        assert_eq!(os.terminal.line, "grep ");
        os.terminal.line.push_str("글 posts/dev/entry.md");
        os.type_key("Enter");
        assert_eq!(os.terminal.lines.last().unwrap(), "1: # 글");
        os.terminal.line = "cat posts/dev/en".into();
        os.type_key("Tab");
        assert_eq!(os.terminal.line, "cat posts/dev/entry.md");
    }
    #[test]
    fn nested_paths_and_duplicate_titles() {
        let os = fixture();
        let v = &os.vfs;
        let names = |path: &str| {
            v.children(v.folder(path).unwrap())
                .map(|op| v.name(op))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(""),
            [
                "gallery/",
                "home/",
                "music/",
                "posts/",
                "projects/",
                "profile.json"
            ]
        );
        assert_eq!(names("posts/dev"), ["entry.md"]);
        assert_eq!(
            names("gallery/trips"),
            ["album.txt", "여름.photo", "여름-2.photo"]
        );
        assert_eq!(
            os.file_text(v.find("gallery/trips/여름-2.photo").unwrap()),
            "여름\n하늘"
        );
        assert!(v.find("../profile.json").is_none());
    }
    #[test]
    fn terminal_and_files_route_without_expanding_reader_handles() {
        let mut os = fixture();
        os.menu = 0;
        os.launch(TERM);
        for line in [
            "cd gallery/trips",
            "cat 여름.photo",
            "open ../../projects/demo-app.json",
        ] {
            os.terminal.line = line.into();
            os.type_key("Enter");
        }
        assert!(os.terminal.lines.iter().any(|s| s == "바다"));
        assert_eq!(os.wm.front, PROJECTS);
        let id = os.vfs.find("gallery/trips/album.txt").unwrap() as i32;
        assert!(os.kernel.send(READER, abi::OPEN, id).is_empty());
        os.dispatch(FILES, abi::OPEN, id);
        assert_eq!(os.wm.front, GALLERY);
        assert_eq!(os.gallery.album().title, "여행");
        os.dispatch(FILES, abi::OPEN, 0);
        assert_eq!(os.wm.front, READER);
        os.dispatch(READER, abi::CYCLE, 1);
        assert_eq!(os.selected, 0);
    }
}
