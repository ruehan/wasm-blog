use super::*;
use dashboard::Action::{Mix, Photo, Project};

#[derive(Default)]
pub(super) struct Share {
    links: Vec<(Op, String)>,
    pending: String,
    feedback: Option<(usize, bool)>,
}
impl Share {
    pub fn find(&self, path: &str) -> Option<Op> {
        self.links
            .iter()
            .find(|(_, url)| url == path)
            .map(|(op, _)| *op)
    }
    pub fn status(&self, id: usize) -> Option<bool> {
        self.feedback.filter(|(i, _)| *i == id).map(|(_, ok)| ok)
    }
}
impl Desktop {
    pub(super) fn init_links(&mut self) {
        let links = &mut self.share.links;
        for (a, album) in self.gallery.albums.iter().enumerate() {
            let path = &album.source.key;
            links.push((Op::Album(a), routes::collection(path)));
            for (i, p) in album.photos.iter().enumerate() {
                links.push((Op::Board(Photo(a, i)), routes::photo(path, &p.file)));
            }
        }
        for (i, m) in self.music.sources.iter().enumerate() {
            links.push((Op::Board(Mix(i)), routes::collection(&m.key)));
        }
        for (i, p) in self.profile.projects().iter().enumerate() {
            let url = (0..)
                .map(|n| routes::project(&p.title, n))
                .find(|url| !links.iter().any(|(_, u)| u == url))
                .unwrap();
            links.push((Op::Board(Project(i)), url));
        }
    }
    pub(super) fn album_root(&mut self) {
        if self.gallery.draft.is_none() {
            if self.gallery.photo.is_some() {
                self.dispatch(GALLERY, abi::BACK, 0);
            }
            self.dispatch(GALLERY, abi::BACK, 0);
            self.gallery.map = true;
        }
    }
    pub(super) fn share_url(&self, id: usize) -> Option<&str> {
        let op = match id {
            READER if !self.notes.index => {
                return self.posts.get(self.selected).map(|p| p.url.as_str());
            }
            TIMELINE => return Some("/timeline/"),
            GALLERY if self.gallery.draft.is_none() => {
                let a = self.gallery.album?;
                self.gallery
                    .photo
                    .map_or(Op::Album(a), |i| Op::Board(Photo(a, i)))
            }
            MUSIC if !self.music.editing() => Op::Board(Mix(self.music.selected?)),
            PROJECTS => Op::Board(Project(self.projects.selected?)),
            _ => return None,
        };
        self.share
            .links
            .iter()
            .find(|(o, _)| *o == op)
            .map(|(_, url)| url.as_str())
    }
    pub(super) fn copy_section(&mut self, idx: usize) {
        if let Some(n) = self.notes.headings.iter().position(|(k, _)| *k == idx) {
            self.share.pending = format!("{}#section-{}", self.posts[self.selected].url, n + 1);
        }
    }
    pub(super) fn copy_address(&mut self, id: usize) {
        self.share.pending = self.share_url(id).unwrap_or_default().into();
    }
}
#[wasm_bindgen]
impl Desktop {
    pub fn visit_section(&mut self, hash: &str) {
        if self.notes.index || self.wm.front != READER {
            return;
        }
        let Some(n) = hash
            .strip_prefix("#section-")
            .and_then(|s| s.parse::<usize>().ok())
            .and_then(|n| n.checked_sub(1))
        else {
            return;
        };
        if let Some(post) = self.posts.get(self.selected) {
            self.notes.highlight = post
                .blocks
                .iter()
                .enumerate()
                .filter(|(_, b)| matches!(b.style, Style::Heading))
                .nth(n)
                .map(|(idx, _)| idx);
            self.invalidate();
        }
    }
    pub fn take_share(&mut self) -> String {
        std::mem::take(&mut self.share.pending)
    }
    pub fn copy_result(&mut self, path: &str, ok: bool) {
        if !path.is_empty() {
            if ok {
                self.notify(
                    toast::Kind::Success,
                    tr!("링크를 복사했습니다", "Link copied"),
                );
            } else {
                self.notify(
                    toast::Kind::Error,
                    tr!(
                        "링크를 자동으로 복사할 수 없습니다",
                        "Could not copy link automatically"
                    ),
                );
            }
        }
        self.share.feedback = (0..N)
            .find(|&i| self.share_url(i) == Some(path.split('#').next().unwrap_or_default()))
            .map(|i| (i, ok));
        self.invalidate();
    }
}
