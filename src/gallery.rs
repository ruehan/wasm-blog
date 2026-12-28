use super::*;
use design::*;
use exif::{In, Tag};
use std::{borrow::Cow, cell::OnceCell, collections::BTreeMap, io::Cursor};
use tiny_skia::{IntSize, Pixmap};

struct Caption {
    #[cfg(target_arch = "wasm32")]
    key: String,
    text: String,
}
impl Caption {
    fn new(_key: String, text: &str) -> Self {
        #[cfg(target_arch = "wasm32")]
        let key = format!("galpi:caption:{}", _key);
        #[cfg(target_arch = "wasm32")]
        let local = storage::load(&key).ok().flatten();
        #[cfg(target_arch = "wasm32")]
        let text = local.as_deref().unwrap_or(text);
        Self {
            #[cfg(target_arch = "wasm32")]
            key,
            text: text.chars().take(120).collect(),
        }
    }
}
pub(super) struct Album {
    pub date: String,
    pub source: notifications::Source,
    pub title: String,
    caption: Caption,
    pub photos: Vec<Photo>,
}
pub(super) struct Photo {
    pub file: String,
    pub title: String,
    caption: Caption,
    bytes: Cow<'static, [u8]>,
    decoded: OnceCell<Option<Picture>>,
}
struct Picture {
    image: Pixmap,
    details: Vec<String>,
}
impl Album {
    pub(super) fn description(&self) -> &str {
        &self.caption.text
    }
}
impl Photo {
    pub(super) fn description(&self) -> &str {
        &self.caption.text
    }
    pub(super) fn preview(&self) -> Option<&Pixmap> {
        self.get().map(|p| &p.image)
    }
    pub(super) fn metadata(&self) -> (usize, &[String]) {
        (
            self.bytes.len(),
            self.get().map_or(&[], |p| p.details.as_slice()),
        )
    }
    fn get(&self) -> Option<&Picture> {
        self.decoded.get_or_init(|| decode(&self.bytes)).as_ref()
    }
}
fn decode(bytes: &[u8]) -> Option<Picture> {
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let (w, h) = reader.into_dimensions().ok()?;
    if w as u64 * h as u64 > 48_000_000 || w.max(h) > 16384 {
        return None;
    }
    let mut img = image::load_from_memory(bytes).ok()?;
    let mut details = Vec::new();
    if let Ok(exif) = exif::Reader::new().read_from_container(&mut Cursor::new(bytes)) {
        let field = |tag| exif.get_field(tag, In::PRIMARY);
        if let Some(o) = field(Tag::Orientation)
            .and_then(|f| f.value.get_uint(0))
            .and_then(|n| image::metadata::Orientation::from_exif(n as u8))
        {
            img.apply_orientation(o);
        }
        for (label, tag) in [
            ("촬영일", Tag::DateTimeOriginal),
            ("카메라", Tag::Model),
            ("렌즈", Tag::LensModel),
            ("초점 거리", Tag::FocalLength),
            ("조리개", Tag::FNumber),
            ("셔터 속도", Tag::ExposureTime),
            ("ISO", Tag::PhotographicSensitivity),
        ] {
            if let Some(f) = field(tag) {
                let value = f.display_value().with_unit(&exif).to_string();
                details.push(format!("{}    {}", label, value.trim_matches('"')));
            }
        }
    }
    if details.is_empty() {
        details.push("EXIF 촬영 정보 없음".into());
    }
    details.insert(0, format!("{} × {} px", img.width(), img.height()));
    if w.max(h) > 1920 {
        img = img.thumbnail(1920, 1920);
    }
    let size = IntSize::from_wh(img.width(), img.height())?;
    let mut rgba = img.into_rgba8().into_raw();
    for px in rgba.as_chunks_mut::<4>().0 {
        let alpha = u16::from(px[3]);
        if alpha != 255 {
            for c in &mut px[..3] {
                *c = ((u16::from(*c) * alpha + 127) / 255) as u8;
            }
        }
    }
    Some(Picture {
        image: Pixmap::from_vec(rgba, size)?,
        details,
    })
}

#[derive(Default)]
pub(super) struct Gallery {
    pub albums: Vec<Album>,
    pub(super) album: Option<usize>,
    pub(super) photo: Option<usize>,
    pub page: usize,
    album_page: usize,
    pub info: bool,
    pub(super) offset: f32,
    limit: f32,
    pub draft: Option<String>,
    failed: bool,
}
impl Gallery {
    pub fn mount(data: &[u8]) -> Self {
        let files: BTreeMap<_, _> = routes::files(data).collect();
        let mut g = Self::default();
        for (&path, &raw) in &files {
            if !path.starts_with("gallery/") || !path.ends_with(".txt") {
                continue;
            }
            let Ok(text) = std::str::from_utf8(raw) else {
                continue;
            };
            let mut lines = text.lines().map(str::trim);
            let Some(title) = lines.next() else { continue };
            let caption = Caption::new(path.into(), lines.next().unwrap_or_default());
            let date = lines
                .clone()
                .next()
                .and_then(|s| s.strip_prefix("date:"))
                .map(routes::date)
                .unwrap_or_default();
            let mut photos = vec![];
            for line in lines.filter(|s| !s.is_empty()) {
                let mut parts = line.splitn(3, '|').map(str::trim);
                let file = parts.next().unwrap();
                let bytes: Cow<'static, [u8]> = match file {
                    "@alpine" => Cow::Borrowed(include_bytes!("../assets/alpine.png")),
                    "@coast" => Cow::Borrowed(include_bytes!("../assets/coast.png")),
                    "@opal" => Cow::Borrowed(include_bytes!("../assets/opal.png")),
                    _ => match files.get(file) {
                        Some(data) => Cow::Owned(data.to_vec()),
                        None => continue,
                    },
                };
                let title = parts
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| file.rsplit('/').next().unwrap());
                photos.push(Photo {
                    file: file.into(),
                    title: title.into(),
                    caption: Caption::new(
                        format!("{path}|{file}"),
                        parts.next().unwrap_or_default(),
                    ),
                    bytes,
                    decoded: OnceCell::new(),
                });
            }
            g.albums.push(Album {
                date,
                source: notifications::Source::new(path, raw),
                title: title.into(),
                caption,
                photos,
            });
        }
        g
    }
    pub fn album(&self) -> &Album {
        &self.albums[self.album.unwrap()]
    }
    pub fn navigate(&mut self, a: Option<usize>, p: Option<usize>) {
        if a.is_some_and(|i| i >= self.albums.len())
            || p.is_some_and(|j| a.is_none_or(|i| j >= self.albums[i].photos.len()))
        {
            return;
        }
        if self.album != a {
            if a.is_some() {
                self.album_page = self.page;
                self.page = 0;
            } else {
                self.page = self.album_page;
            }
        }
        self.album = a;
        self.photo = p;
        self.draft = None;
        self.info = false;
        self.offset = 0.;
        self.limit = 0.;
    }
    fn caption(&mut self) -> &mut Caption {
        let album = &mut self.albums[self.album.unwrap()];
        match self.photo {
            Some(i) => &mut album.photos[i].caption,
            None => &mut album.caption,
        }
    }
    pub fn edit(&mut self) {
        self.failed = false;
        self.draft = Some(self.caption().text.clone());
    }
    pub fn save(&mut self) {
        if let Some(text) = self.draft.take() {
            #[cfg(target_arch = "wasm32")]
            if storage::save(&self.caption().key, &text).is_err() {
                self.failed = true;
                self.draft = Some(text);
                return;
            }
            self.caption().text = text;
        }
    }
}
impl Desktop {
    pub(super) fn gallery_scroll(&mut self, dy: f32) {
        if self.gallery.info && self.gallery.draft.is_none() {
            self.gallery.offset = (self.gallery.offset + dy).clamp(0., self.gallery.limit);
            self.invalidate();
        }
    }
    pub(super) fn gallery_input(&self) -> bool {
        self.menu == 0
            && self.wm.front == GALLERY
            && self.wm.visible(GALLERY)
            && self.gallery.draft.is_some()
    }
    pub(super) fn slide(&mut self, d: i32) {
        if self.gallery.photo.is_some() {
            self.dispatch(
                GALLERY,
                abi::CYCLE,
                d * self.gallery.album().photos.len() as i32,
            );
        }
    }
    pub(super) fn gallery_key(&mut self, key: &str) -> bool {
        if let Some(text) = &mut self.gallery.draft {
            match key {
                "Escape" => self.gallery.draft = None,
                "Enter" => self.gallery.save(),
                "Backspace" => {
                    text.pop();
                }
                _ if key.chars().count() == 1 => {
                    if text.chars().count() < 120 {
                        text.push_str(key);
                    }
                }
                _ => return false,
            }
        } else {
            match key {
                "Escape" if self.gallery.info => self.gallery.info = false,
                "Escape" | "Backspace" if self.gallery.album.is_some() => {
                    self.dispatch(GALLERY, abi::BACK, 0)
                }
                "ArrowDown" if self.gallery.info => self.gallery_scroll(42.),
                "ArrowUp" if self.gallery.info => self.gallery_scroll(-42.),
                "ArrowLeft" => self.slide(-1),
                "ArrowRight" => self.slide(1),
                _ => return false,
            }
        }
        true
    }
}

impl Desktop {
    fn gallery_button(&mut self, b: Rect, op: Op, label: &'static str, t: Theme) {
        let active = self.hot(op) || op == Op::CaptionSave || op == Op::Info && self.gallery.info;
        self.canvas
            .panel(b, 11., if active { t.selected } else { t.head });
        self.canvas
            .center(b, label, 13., if active { t.accent } else { t.ink }, true);
        self.add(Some(GALLERY), b, op, label);
    }
    pub(super) fn gallery_window(&mut self, a: Rect, t: Theme) {
        let pad = if a.w < 560. { 14. } else { 30. };
        let b = r(
            a.x + pad,
            a.y + if a.h < 410. { 57. } else { 71. },
            a.w - pad * 2.,
            a.h - if a.h < 410. { 68. } else { 93. },
        );
        self.canvas
            .alpha(r(a.x, a.y + 46., a.w, a.h - 46.), WINDOW_RADIUS, t.bg, 196);
        if self.gallery.draft.is_some() {
            let w = b.w.min(510.);
            let x = b.x + (b.w - w) / 2.;
            let y = b.y + (b.h - 178.) / 2.;
            let draft = self.gallery.draft.as_ref().unwrap();
            self.canvas.text(
                r(x, y, w, 30.),
                if self.gallery.photo.is_some() {
                    "사진 설명"
                } else {
                    "앨범 설명"
                },
                19.,
                t.ink,
                true,
            );
            let field = r(x, y + 36., w, 70.);
            self.canvas.panel(field, 12., t.bg);
            let text = format!("{draft}|");
            let view = field.inset(9.);
            let h = self.canvas.body(view, &text, 14., t.ink, false, f32::MAX);
            self.canvas
                .body(view, &text, 14., t.ink, false, (h - view.h).max(0.));
            self.canvas.text(
                r(x, y + 106., w, 26.),
                if self.gallery.failed {
                    "저장 실패 · 브라우저 저장소를 확인하세요"
                } else {
                    "이 브라우저에만 저장됩니다"
                },
                12.,
                t.muted,
                false,
            );
            self.gallery_button(
                r(x + w - 158., y + 136., 74., 38.),
                Op::CaptionCancel,
                "취소",
                t,
            );
            self.gallery_button(
                r(x + w - 74., y + 136., 74., 38.),
                Op::CaptionSave,
                "저장",
                t,
            );
            return;
        }
        let photo = self.gallery.photo;
        let root = self.gallery.album.is_none();
        if !root {
            self.gallery_button(
                r(b.x, b.y, 66., 38.),
                Op::GalleryBack,
                if photo.is_some() {
                    "사진 목록"
                } else {
                    "앨범 목록"
                },
                t,
            );
            self.gallery_button(
                r(b.right() - 78., b.y, 78., 38.),
                Op::Caption,
                "설명 편집",
                t,
            );
            if photo.is_some() {
                self.gallery_button(r(b.right() - 142., b.y, 58., 38.), Op::Info, "정보", t);
            }
        }
        if let Some(i) = photo {
            let album = &self.gallery.albums[self.gallery.album.unwrap()];
            let p = &album.photos[i];
            let compact = b.w < 500.;
            if !compact {
                self.canvas.title_line(
                    r(b.x + 83., b.y, b.w - 238., 38.),
                    &album.title,
                    16.,
                    t.ink,
                    true,
                );
            }
            let footer = b.bottom() - 42.;
            let view = r(b.x, b.y + 48., b.w, footer - b.y - 56.);
            let c = &mut self.canvas;
            let pic = p.get();
            let info = self.gallery.info;
            let side = info && view.w >= 620. && view.h >= 260.;
            if !info || side {
                let mat = r(
                    view.x,
                    view.y,
                    view.w - if side { 280. } else { 0. },
                    view.h,
                );
                c.panel(mat, 12., 0x111a25);
                if let Some(pic) = pic {
                    let img = &pic.image;
                    let z = (mat.w / img.width() as f32).min(mat.h / img.height() as f32);
                    let (w, h) = (img.width() as f32 * z, img.height() as f32 * z);
                    let target = r(mat.x + (mat.w - w) / 2., mat.y + (mat.h - h) / 2., w, h);
                    c.picture(img, target, target, 9.);
                } else {
                    c.center(mat, "이미지를 읽을 수 없습니다", 14., WHITE, false);
                }
            }
            if info {
                let panel = if side {
                    r(view.right() - 268., view.y, 268., view.h)
                } else {
                    view
                };
                c.panel(panel, 14., t.bg);
                let body = panel.inset(12.);
                let details = pic.map(|v| v.details.join("\n")).unwrap_or_default();
                let text = format!("{}\n{}\n\n{}", p.title, p.caption.text, details);
                let h = c.body(body, &text, 14., t.ink, false, f32::MAX);
                self.gallery.limit = (h - body.h).max(0.);
                self.gallery.offset = self.gallery.offset.min(self.gallery.limit);
                c.body(body, &text, 14., t.ink, false, self.gallery.offset);
                if self.gallery.limit > 0. {
                    let z = body.h / h;
                    c.panel(
                        r(
                            panel.right() - 7.,
                            body.y + self.gallery.offset * z,
                            3.,
                            body.h * z,
                        ),
                        1.5,
                        t.muted,
                    );
                }
            }
            let n = album.photos.len();
            let left = b.x + 66.;
            let w = b.w - 132.;
            let title = if compact {
                format!("{} / {}   {}", i + 1, n, p.title)
            } else {
                format!("{}   ·   {} / {}", p.title, i + 1, n)
            };
            c.title_line(r(left, footer, w, 21.), &title, 14., t.ink, true);
            c.title_line(
                r(left, footer + 21., w, 20.),
                &p.caption.text,
                13.,
                t.muted,
                false,
            );
            if n > 1 {
                self.gallery_button(r(b.x, footer, 54., 40.), Op::Slide(-1), "이전", t);
                self.gallery_button(
                    r(b.right() - 54., footer, 54., 40.),
                    Op::Slide(1),
                    "다음",
                    t,
                );
            }
            return;
        }
        let n = if root {
            self.gallery.albums.len()
        } else {
            self.gallery.album().photos.len()
        };
        if root {
            self.canvas
                .text(r(b.x, b.y, b.w - 70., 38.), "앨범", 25., t.ink, true);
            self.canvas.center(
                r(b.right() - 65., b.y, 65., 38.),
                &format!("{n}개"),
                14.,
                t.muted,
                false,
            );
        } else {
            let album = self.gallery.album();
            self.canvas.title_line(
                r(b.x + 78., b.y, b.w - 162., 38.),
                &album.title,
                if b.w < 440. { 15. } else { 21. },
                t.ink,
                true,
            );
            self.canvas.title_line(
                r(b.x, b.y + 42., b.w, 23.),
                &album.caption.text,
                14.,
                t.muted,
                false,
            );
        }
        let y = b.y + if root { 54. } else { 74. };
        let height = b.bottom() - y;
        if n == 0 {
            self.canvas.center(
                r(b.x, y, b.w, height),
                if root {
                    "아직 앨범이 없습니다"
                } else {
                    "아직 사진이 없습니다"
                },
                15.,
                t.muted,
                false,
            );
            return;
        }
        let cols = if root {
            (b.w / 310.) as usize
        } else {
            (b.w / 205.) as usize
        }
        .clamp(1, 4)
        .min(n);
        let gap = if b.w < 500. { 12. } else { 20. };
        let w = (b.w + gap) / cols as f32 - gap;
        let min = if root { 205. } else { 155. };
        let paging = n > cols * ((height / min) as usize).max(1);
        let space = height - if paging { 42. } else { 0. };
        let rows = ((space / min) as usize).max(1).min(n.div_ceil(cols));
        let count = rows * cols;
        let pages = n.div_ceil(count);
        self.gallery.page = self.gallery.page.min(pages - 1);
        let page = self.gallery.page;
        let h = ((space + gap) / rows as f32 - gap).min(w * 0.84 + 66.);
        for idx in page * count..n.min((page + 1) * count) {
            let x = b.x + (idx % cols) as f32 * (w + gap);
            let y = y + ((idx % count) / cols) as f32 * (h + gap);
            let cell = r(x, y, w, h);
            let op = if root { Op::Album(idx) } else { Op::Photo(idx) };
            if self.hot(op) {
                self.canvas.panel(cell.inset(-5.), 17., t.selected);
            }
            let (photo, title, caption) = if root {
                let album = &self.gallery.albums[idx];
                (album.photos.first(), &album.title, &album.caption.text)
            } else {
                let p = &self.gallery.album().photos[idx];
                (Some(p), &p.title, &p.caption.text)
            };
            let detail = h >= 140.;
            let cover = r(x, y, w, h - if detail { 64. } else { 28. });
            let c = &mut self.canvas;
            if let Some(pic) = photo.and_then(Photo::get) {
                widgets::cover(c, &pic.image, cover, 13.);
            } else {
                c.panel(cover, 13., t.head);
                c.center(
                    cover,
                    if photo.is_none() {
                        "빈 앨범"
                    } else {
                        "미리보기 없음"
                    },
                    13.,
                    t.muted,
                    false,
                );
            }
            if root {
                let amount = self.gallery.albums[idx].photos.len();
                let badge = r(cover.right() - 64., y + 10., 54., 27.);
                c.alpha(badge, 12., 0x101925, 164);
                c.center(badge, &format!("{amount}장"), 12., WHITE, true);
            }
            c.title_line(
                r(
                    x + 2.,
                    cover.bottom() + 3.,
                    w - 4.,
                    if detail { 32. } else { 24. },
                ),
                title,
                if root && detail { 19. } else { 15. },
                t.ink,
                true,
            );
            if detail {
                c.title_line(
                    r(x + 2., cover.bottom() + 35., w - 4., 23.),
                    caption,
                    13.,
                    t.muted,
                    false,
                );
            }
            self.add(Some(GALLERY), cell, op, "열기");
        }
        if pages > 1 {
            let y = b.bottom() - 37.;
            self.canvas.center(
                r(b.x, y, b.w, 36.),
                &format!("{} / {pages}", page + 1),
                13.,
                t.muted,
                false,
            );
            if page > 0 {
                self.gallery_button(
                    r(b.x, y, 72., 36.),
                    Op::GalleryPage(page - 1),
                    "이전 목록",
                    t,
                );
            }
            if page + 1 < pages {
                self.gallery_button(
                    r(b.right() - 72., y, 72., 36.),
                    Op::GalleryPage(page + 1),
                    "다음 목록",
                    t,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jpeg_orientation_and_camera() {
        let mut jpeg = vec![];
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
            .encode(&[94; 18], 3, 2, image::ExtendedColorType::Rgb8)
            .unwrap();
        let mut exif = exif::experimental::Writer::new();
        let model = exif::Field {
            tag: Tag::Model,
            ifd_num: In::PRIMARY,
            value: exif::Value::Ascii(vec![b"Demo Camera".to_vec()]),
        };
        let rotation = exif::Field {
            tag: Tag::Orientation,
            ifd_num: In::PRIMARY,
            value: exif::Value::Short(vec![6]),
        };
        exif.push_field(&model);
        exif.push_field(&rotation);
        let mut tiff = Cursor::new(Vec::new());
        exif.write(&mut tiff, true).unwrap();
        let mut app1 = vec![0xff, 0xe1];
        app1.extend(((tiff.get_ref().len() + 8) as u16).to_be_bytes());
        app1.extend(b"Exif\0\0");
        app1.extend(tiff.into_inner());
        jpeg.splice(2..2, app1);
        let pic = decode(&jpeg).unwrap();
        assert_eq!((pic.image.width(), pic.image.height()), (2, 3));
        assert!(pic.details.iter().any(|s| s.contains("Demo Camera")));
        assert!(decode(b"broken").is_none());
    }

    #[test]
    fn guest_album_navigation_and_separate_captions() {
        let mut data = vec![];
        for s in [
            "gallery/a.txt",
            "여행\n설명\n@coast|해안|저녁\n@alpine|산|아침",
        ] {
            data.extend((s.len() as u32).to_le_bytes());
            data.extend(s.as_bytes());
        }
        let mut os = Desktop::new("/gallery/", &data, true);
        os.dispatch(GALLERY, abi::FOLDER, 0);
        assert_eq!(os.gallery.album().photos.len(), 2);
        os.dispatch(GALLERY, abi::OPEN, 0);
        os.slide(-1);
        assert_eq!(os.gallery.photo, Some(1));
        os.gallery.edit();
        os.gallery_key("빛");
        os.gallery_key("Enter");
        assert_eq!(os.gallery.caption().text, "아침빛");
        os.gallery_key("Escape");
        assert_eq!(os.gallery.caption().text, "설명");
        os.gallery_key("Escape");
        assert!(os.gallery.album.is_none());
    }
}
