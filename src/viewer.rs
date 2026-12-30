use super::*;
use Action::*;
use design::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Photo,
    Full,
    Play,
    Zoom(i32),
}
pub(super) struct Viewer {
    pub full: bool,
    pub playing: bool,
    next: f64,
    zoom: f32,
    x: f32,
    y: f32,
    mat: Rect,
    fit: (f32, f32),
    drag: Option<(f32, f32, f32, f32)>,
    previous: Option<usize>,
    fade: f32,
}
impl Default for Viewer {
    fn default() -> Self {
        Self {
            full: false,
            playing: false,
            next: 0.,
            zoom: 1.,
            x: 0.,
            y: 0.,
            mat: Rect::default(),
            fit: (0., 0.),
            drag: None,
            previous: None,
            fade: 1.,
        }
    }
}
impl Viewer {
    pub fn change(&mut self, same: bool, old: Option<usize>) {
        *self = if same {
            Self {
                full: self.full,
                playing: self.playing,
                next: kernel::now_ms() + 5000.,
                previous: old,
                fade: 0.,
                ..Self::default()
            }
        } else {
            Self::default()
        };
    }
    fn clamp(&mut self) {
        let dx = ((self.fit.0 * self.zoom - self.mat.w) / 2.).max(0.);
        let dy = ((self.fit.1 * self.zoom - self.mat.h) / 2.).max(0.);
        self.x = self.x.clamp(-dx, dx);
        self.y = self.y.clamp(-dy, dy);
    }
    fn scale(&mut self, x: f32, y: f32, f: f32) {
        if !f.is_finite() {
            return;
        }
        let z = (self.zoom * f).clamp(1., 8.);
        let k = 1. - z / self.zoom;
        self.x += (x - self.mat.x - self.mat.w / 2. - self.x) * k;
        self.y += (y - self.mat.y - self.mat.h / 2. - self.y) * k;
        self.zoom = z;
        self.playing = false;
        self.clamp();
    }
}
fn picture(c: &mut Canvas, img: &tiny_skia::Pixmap, v: &mut Viewer, alpha: f32) {
    let mat = v.mat;
    let fit = (mat.w / img.width() as f32).min(mat.h / img.height() as f32);
    v.fit = (img.width() as f32 * fit, img.height() as f32 * fit);
    v.clamp();
    let (w, h) = (v.fit.0 * v.zoom, v.fit.1 * v.zoom);
    let target = r(
        mat.x + (mat.w - w) / 2. + v.x,
        mat.y + (mat.h - h) / 2. + v.y,
        w,
        h,
    );
    let clip = r(
        target.x.max(mat.x),
        target.y.max(mat.y),
        w.min(mat.w),
        h.min(mat.h),
    );
    c.blend_picture(img, target, clip, 9., alpha);
}
impl Desktop {
    pub(super) fn tick_viewer(&mut self, dt: f32) {
        let v = &mut self.gallery.view;
        if v.previous.is_some() {
            if self.wm.motion && transition(&mut v.fade, true, dt) {
                self.animating = true;
                self.dirty = true;
            } else {
                v.previous = None;
                v.fade = 1.;
            }
        }
    }
    pub(super) fn zoom_photo(&mut self, x: f32, y: f32, f: f32) {
        let v = &mut self.gallery.view;
        let before = (v.zoom, v.x, v.y, v.playing);
        v.scale(x, y, f);
        if before != (v.zoom, v.x, v.y, v.playing) {
            self.invalidate();
        }
    }
    pub(super) fn viewer_action(&mut self, a: Action) {
        let v = &mut self.gallery.view;
        match a {
            Photo => (),
            Full => v.full = !v.full,
            Play => {
                if self.gallery.albums[self.gallery.album.unwrap()]
                    .photos
                    .len()
                    > 1
                {
                    v.playing = !v.playing;
                    v.next = kernel::now_ms() + 5000.;
                    self.gallery.info = false;
                    v.zoom = 1.;
                    v.clamp();
                }
            }
            Zoom(d) => {
                let m = v.mat;
                v.scale(
                    m.x + m.w / 2.,
                    m.y + m.h / 2.,
                    if d == 0 {
                        0.
                    } else if d > 0 {
                        1.4
                    } else {
                        1. / 1.4
                    },
                );
            }
        }
        self.invalidate();
    }
    pub(super) fn photo_pointer(&mut self, phase: u8, op: Option<Op>, x: f32, y: f32) -> bool {
        let v = &mut self.gallery.view;
        let photo = op == Some(Op::Viewer(Photo));
        if phase == 0 && photo {
            self.wm.show(GALLERY);
            v.drag = Some((x, y, v.x, v.y));
            self.pressed = None;
            self.invalidate();
            return true;
        }
        if phase == 4 && photo {
            v.scale(x, y, if v.zoom > 1. { 0. } else { 2. });
            self.invalidate();
            return true;
        }
        let Some((sx, sy, ox, oy)) = v.drag else {
            return false;
        };
        match phase {
            1 if v.zoom > 1. => {
                v.x = ox + x - sx;
                v.y = oy + y - sy;
                v.clamp();
            }
            2 => {
                v.drag = None;
                if v.zoom == 1. && (x - sx).abs() > 48. && (x - sx).abs() > (y - sy).abs() * 1.4 {
                    self.slide(if x < sx { 1 } else { -1 });
                }
            }
            3 => {
                v.drag = None;
                return false;
            }
            _ => (),
        }
        self.invalidate();
        true
    }
    pub(super) fn photo_view(&mut self, b: Rect, i: usize, t: Theme) {
        let n = self.gallery.album().photos.len();
        let full = self.gallery.view.full;
        let play = self.gallery.view.playing;
        let compact = b.w < 570.;
        let high = b.h > 315.;
        let mut x = b.x;
        let mut button = |os: &mut Self, width, op, label| {
            os.gallery_button(r(x, b.y, width, 35.), op, label, t);
            x += width + 5.;
        };
        if !full {
            button(self, 63., Op::GalleryBack, tr!("사진 목록", "Photos"));
        }
        button(
            self,
            if full { 52. } else { 59. },
            Op::Viewer(Full),
            if full {
                tr!("나가기", "Exit")
            } else {
                tr!("전체 화면", "Full screen")
            },
        );
        button(self, 43., Op::Info, tr!("정보", "Info"));
        if !full {
            button(
                self,
                if compact { 43. } else { 74. },
                Op::Caption,
                if compact {
                    tr!("편집", "Edit")
                } else {
                    tr!("설명 편집", "Edit caption")
                },
            );
        }
        if n > 1 {
            button(
                self,
                if compact { 33. } else { 83. },
                Op::Viewer(Play),
                if play {
                    tr!("정지", "Paused")
                } else if compact {
                    "▶"
                } else {
                    tr!("슬라이드쇼", "Slideshow")
                },
            );
        }
        let footer = b.bottom() - 41.;
        let strip = if high && n > 1 { 53. } else { 0. };
        let view = r(b.x, b.y + 42., b.w, (footer - b.y - 49. - strip).max(24.));
        let info = self.gallery.info;
        let side = info && view.w >= 600.;
        let mat = r(
            view.x,
            view.y,
            view.w - if side { 260. } else { 0. },
            view.h,
        );
        let v = &mut self.gallery.view;
        v.mat = mat;
        let album = &self.gallery.albums[self.gallery.album.unwrap()];
        let p = &album.photos[i];
        let c = &mut self.canvas;
        if !info || side {
            c.panel(mat, 11., 0x10151d);
            if let Some(old) = v.previous.and_then(|j| album.photos[j].preview()) {
                picture(
                    c,
                    old,
                    &mut Viewer {
                        mat,
                        ..Default::default()
                    },
                    1. - v.fade,
                );
            }
            if let Some(img) = p.preview() {
                picture(c, img, v, v.fade);
            } else {
                c.center(
                    mat,
                    tr!("이미지를 읽을 수 없습니다", "Unable to load image"),
                    14.,
                    WHITE,
                    false,
                );
            }
            self.hits.push(Hit {
                win: Some(GALLERY),
                area: mat,
                op: Op::Viewer(Photo),
                name: "",
            });
            let overlay = compact;
            let left = if overlay {
                mat.right() - 130.
            } else {
                b.right() - 130.
            };
            let y = if overlay { mat.y + 6. } else { b.y };
            for (dx, w, d, label, name) in [
                (0., 32., -1, "−".into(), tr!("축소", "Zoom out")),
                (
                    34.,
                    56.,
                    0,
                    format!("{:.0}%", v.zoom * 100.),
                    tr!("화면에 맞춤", "Fit"),
                ),
                (92., 32., 1, "+".into(), tr!("확대", "Zoom in")),
            ] {
                let area = r(left + dx, y, w, 32.);
                c.alpha(area, 10., 0x172433, if overlay { 174 } else { 212 });
                c.center(area, &label, if d == 0 { 12. } else { 18. }, WHITE, true);
                self.hits.push(Hit {
                    win: Some(GALLERY),
                    area,
                    op: Op::Viewer(Zoom(d)),
                    name,
                });
            }
        }
        if info {
            let panel = if side {
                r(view.right() - 250., view.y, 250., view.h)
            } else {
                view
            };
            c.panel(panel, 13., t.bg);
            let body = panel.inset(12.);
            let text = format!(
                "{}\n{}\n\n{}",
                p.title,
                p.description(),
                p.metadata().1.join("\n")
            );
            let h = c.body(body, &text, 14., t.ink, false, f32::MAX);
            self.gallery.limit = (h - body.h).max(0.);
            self.gallery.offset = self.gallery.offset.min(self.gallery.limit);
            c.body(body, &text, 14., t.ink, false, self.gallery.offset);
            if h > body.h {
                let ratio = body.h / h;
                c.panel(
                    r(
                        panel.right() - 6.,
                        body.y + self.gallery.offset * ratio,
                        3.,
                        body.h * ratio,
                    ),
                    1.5,
                    t.muted,
                );
            }
        }
        if strip > 0. {
            let count = ((b.w / 64.) as usize).clamp(1, 11).min(n);
            let first = i.saturating_sub(count / 2).min(n - count);
            for (j, item) in album.photos.iter().enumerate().skip(first).take(count) {
                let slot = r(
                    b.x + (b.w - count as f32 * 64.) / 2. + (j - first) as f32 * 64. + 3.,
                    footer - 48.,
                    58.,
                    39.,
                );
                if j == i || self.hover == Some(Op::Photo(j)) {
                    c.panel(slot.inset(-2.), 9., t.accent);
                }
                if let Some(pic) = item.preview() {
                    widgets::cover(c, pic, slot, 8.);
                } else {
                    c.panel(slot, 8., t.line);
                }
                self.hits.push(Hit {
                    area: slot.inset(-2.),
                    win: Some(GALLERY),
                    op: Op::Photo(j),
                    name: tr!("사진", "Photos"),
                });
            }
        }
        let x = b.x + 60.;
        let w = b.w - 120.;
        c.title_line(
            r(x, footer, w, 21.),
            &format!("{} / {}   {}", i + 1, n, p.title),
            14.,
            t.ink,
            true,
        );
        c.title_line(
            r(x, footer + 21., w, 19.),
            p.description(),
            12.,
            t.muted,
            false,
        );
        if n > 1 {
            self.gallery_button(
                r(b.x, footer, 51., 40.),
                Op::Slide(-1),
                tr!("이전", "Prev"),
                t,
            );
            self.gallery_button(
                r(b.right() - 51., footer, 51., 40.),
                Op::Slide(1),
                tr!("다음", "Next"),
                t,
            );
        }
    }
}
#[wasm_bindgen]
impl Desktop {
    pub fn slideshow_tick(&mut self, now: f64) -> bool {
        if self.gallery.view.playing
            && self.wm.visible(GALLERY)
            && self.menu == 0
            && !self.lock.active
            && now >= self.gallery.view.next
        {
            self.slide(1);
            self.invalidate();
            return true;
        }
        false
    }
    pub fn pinch(&mut self, x: f32, y: f32, f: f32) -> bool {
        if self.lock.active
            || self.menu != 0
            || !self.at(x, y).is_some_and(|h| h.op == Op::Viewer(Photo))
        {
            return false;
        }
        self.gallery.view.drag = None;
        self.zoom_photo(x, y, f);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_limit_still_allows_playback_to_stop() {
        let mut os = Desktop::new("/", &[], true);
        os.dirty = false;
        os.zoom_photo(5., 5., 0.5);
        assert!(!os.dirty);
        os.gallery.view.playing = true;
        os.zoom_photo(5., 5., 0.5);
        assert!(os.dirty && !os.gallery.view.playing);
    }

    #[test]
    fn zoom_tracks_anchor_and_resets_on_photo_change() {
        let mut v = Viewer {
            mat: r(0., 0., 600., 400.),
            fit: (600., 400.),
            full: true,
            playing: true,
            ..Default::default()
        };
        v.scale(450., 200., 2.);
        assert_eq!((v.zoom, v.x, v.y), (2., -150., 0.));
        assert!(!v.playing);
        v.scale(900., 900., 10.);
        assert_eq!((v.zoom, v.x, v.y), (8., -2100., -1400.));
        v.change(true, Some(1));
        assert_eq!((v.zoom, v.x, v.previous), (1., 0., Some(1)));
        assert!(v.full);
        v.change(false, None);
        assert!(!v.full);
    }
}
