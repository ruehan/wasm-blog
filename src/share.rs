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
    pub(super) fn copy_address(&mut self, id: usize) {
        self.share.pending = self.share_url(id).unwrap_or_default().into();
    }
}
#[wasm_bindgen]
impl Desktop {
    pub fn take_share(&mut self) -> String {
        std::mem::take(&mut self.share.pending)
    }
    pub fn copy_result(&mut self, path: &str, ok: bool) {
        self.share.feedback = (0..N)
            .find(|&i| self.share_url(i) == Some(path))
            .map(|i| (i, ok));
        self.invalidate();
    }
}
