use super::*;
use design::*;
use serde::Deserialize;
use tiny_skia::Pixmap;

#[derive(Default, Deserialize, serde::Serialize)]
#[serde(default)]
pub(super) struct Item {
    pub title: String,
    pub detail: String,
    pub date: String,
    pub url: String,
    pub status: String,
    pub body: String,
    pub stack: Vec<String>,
    pub repo: String,
    cover: String,
    color: String,
    #[serde(skip)]
    pub image: Option<Pixmap>,
}
#[derive(Default, Deserialize, serde::Serialize)]
#[serde(default)]
struct Data {
    name: String,
    tagline: String,
    avatar: String,
    bio: String,
    motto: String,
    skills: Vec<Item>,
    interests: Vec<Item>,
    motorsport: Vec<Item>,
    engineering: Vec<Item>,
    stack: Vec<String>,
    links: Vec<Item>,
    timeline: Vec<Item>,
    projects: Vec<Item>,
}
#[derive(Default)]
pub(super) struct Profile {
    data: Data,
    pub populated: bool,
    avatar: Option<Pixmap>,
    pub(super) tab: usize,
    pub(super) offset: f32,
    limit: f32,
    expanded: std::collections::BTreeSet<usize>,
    logos: Vec<Option<Pixmap>>,
    tools: Option<Pixmap>,
}
fn interest_app(url: &str) -> Option<usize> {
    match url {
        "/garage/" => Some(GARAGE),
        "/gallery/" => Some(GALLERY),
        "/music/" => Some(MUSIC),
        _ => None,
    }
}

// Simple Icons (CC0), https://github.com/simple-icons/simple-icons/tree/develop/icons
fn language_logo(name: &str) -> Option<Pixmap> {
    let bytes: &[u8] = match name {
        "Python" => include_bytes!("../assets/python.png"),
        "JavaScript" => include_bytes!("../assets/javascript.png"),
        "TypeScript" => include_bytes!("../assets/typescript.png"),
        _ => return None,
    };
    Pixmap::decode_png(bytes).ok()
}

pub(super) fn destination(url: &str) -> bool {
    matches!(url, "/dev/" | "/music/" | "/gallery/")
        || url.strip_prefix("https://").is_some_and(|rest| {
            !rest.starts_with('/')
                && !rest.is_empty()
                && !rest.contains(['\\', '@'])
                && !rest.contains(char::is_whitespace)
        })
}
impl Profile {
    pub(super) fn social(&self) -> Option<(usize, &str)> {
        self.data
            .links
            .iter()
            .enumerate()
            .find(|(_, i)| i.url.starts_with("https://"))
            .map(|(i, item)| (i, item.title.as_str()))
    }
    pub(super) fn json(&self) -> String {
        serde_json::to_string_pretty(&self.data).unwrap()
    }
    pub(super) fn summary(&self) -> (&str, &str, Option<&Pixmap>) {
        (&self.data.name, &self.data.tagline, self.avatar.as_ref())
    }
    pub fn mount(bytes: &[u8]) -> Self {
        let load = |file: &str| {
            routes::files(bytes)
                .find(|(name, _)| *name == file)
                .and_then(|(_, s)| serde_json::from_slice(s).ok())
        };
        let mut data: Data = if lang::english() {
            load("profile.en.json")
        } else {
            None
        }
        .or_else(|| load("profile.json"))
        .unwrap_or_default();
        let named = !data.name.trim().is_empty();
        if !named {
            data.name = tr!("갈피", "Galpi").into();
        }
        data.links
            .retain(|item| !item.title.is_empty() && destination(&item.url));
        for item in data
            .projects
            .iter_mut()
            .chain(&mut data.motorsport)
            .chain(&mut data.interests)
        {
            if !item.repo.starts_with("https://") || !destination(&item.repo) {
                item.repo.clear();
            }
            if item.cover.ends_with(".png") {
                item.image = routes::files(bytes)
                    .find(|(name, _)| *name == item.cover)
                    .and_then(|(_, s)| Pixmap::decode_png(s).ok());
            }
        }
        let avatar = routes::files(bytes)
            .find(|(name, _)| *name == data.avatar && name.ends_with(".png"))
            .and_then(|(_, s)| Pixmap::decode_png(s).ok());
        Self {
            tools: Pixmap::decode_png(include_bytes!("../assets/profile-tools.png")).ok(),
            logos: data.stack.iter().map(|s| language_logo(s)).collect(),
            populated: named
                || !data.engineering.is_empty()
                || !data.motorsport.is_empty()
                || !data.skills.is_empty()
                || !data.interests.is_empty()
                || avatar.is_some()
                || !data.bio.trim().is_empty()
                || !data.tagline.trim().is_empty()
                || !data.links.is_empty()
                || !data.stack.is_empty()
                || !data.timeline.is_empty()
                || !data.projects.is_empty(),
            data,
            avatar,
            ..Self::default()
        }
    }
    fn tabs(&self) -> impl Iterator<Item = (usize, &'static str)> {
        [
            (0, tr!("소개", "About")),
            (1, tr!("경력", "Career")),
            (3, tr!("기술", "Skills")),
            (5, tr!("개발 철학", "Engineering")),
            (6, tr!("모터스포츠", "Motorsport")),
            (4, tr!("창작과 일상", "Life & art")),
            (2, tr!("프로젝트", "Projects")),
        ]
        .into_iter()
        .filter(|(i, _)| match i {
            1 => !self.data.timeline.is_empty(),
            2 => !self.data.projects.is_empty(),
            3 => !self.data.skills.is_empty() || !self.data.stack.is_empty(),
            4 => !self.data.interests.is_empty(),
            5 => !self.data.engineering.is_empty(),
            6 => !self.data.motorsport.is_empty(),
            _ => true,
        })
    }
    pub fn toggle(&mut self, i: usize) {
        if !self.expanded.insert(i) {
            self.expanded.remove(&i);
        }
    }
    pub fn select(&mut self, tab: usize) {
        if !self.tabs().any(|(i, _)| i == tab) {
            return;
        }
        self.tab = tab;
        self.offset = 0.;
        self.limit = 0.;
    }
    pub fn projects(&self) -> &[Item] {
        &self.data.projects
    }
    fn items(&self) -> &[Item] {
        match self.tab {
            1 => &self.data.timeline,
            2 => &self.data.projects,
            3 => &self.data.skills,
            4 => &self.data.interests,
            5 => &self.data.engineering,
            6 => &self.data.motorsport,
            _ => &self.data.links,
        }
    }
    fn link(&self, project: bool, i: usize) -> &Item {
        if project {
            &self.data.projects[i]
        } else {
            &self.data.links[i]
        }
    }
    pub fn label(&self, project: bool, i: usize) -> String {
        self.link(project, i).title.clone()
    }
    pub fn description(&self) -> String {
        let d = &self.data;
        if !self.populated {
            return tr!("아직 소개가 없습니다", "No profile yet").into();
        }
        let mut text = format!("{}\n{}", d.name, d.tagline);
        if self.tab == 0 {
            text.push_str(&format!("\n{}\n{}", d.motto, d.bio))
        } else if self.tab == 3 {
            text.push_str(&format!("\n{}", d.stack.join(", ")))
        }
        for (i, item) in self.items().iter().enumerate() {
            text.push_str(&format!("\n{} {} {}", item.date, item.title, item.detail));
            if matches!(self.tab, 3..=6) {
                text.push_str(&format!(" {} {}", item.status, item.stack.join(", ")));
            }
            if self.tab == 1 && self.expanded.contains(&i) {
                text.push_str(&format!("\n{}", item.body));
            }
        }
        text
    }
}
// One row of 48px Simple Icons (CC0), in this order in profile-tools.png.
const TOOLS: &[&str] = &[
    "React",
    "Next.js",
    "Vue.js",
    "Tailwind CSS",
    "Flutter",
    "Electron",
    "Three.js",
    "WebGL",
    "FastAPI",
    "Flask",
    "Express",
    "Rust",
    "PostgreSQL",
    "MySQL / MariaDB",
    "SQLite",
    "Redis",
    "Firebase",
    "Supabase",
    "Elasticsearch",
    "macOS",
    "Linux",
    "Docker",
    "Nginx",
    "Arduino",
    "ESP32 / MCU",
    "BLE",
    "Figma",
    "Blender",
];

fn tool_rows(
    c: &mut Canvas,
    sheet: Option<&Pixmap>,
    labels: &[String],
    view: Rect,
    offset: f32,
    t: Theme,
) -> f32 {
    let mut x = view.x;
    let mut height = 0.;
    for label in labels {
        let key = if label == "React Native" {
            "React"
        } else {
            label
        };
        let logo = sheet.zip(TOOLS.iter().position(|&s| s == key));
        let text_width = label
            .chars()
            .map(|ch| match ch {
                'i' | 'l' | 't' | 'r' | ' ' | '/' | '.' => 4.5,
                'M' | 'W' | 'm' | 'w' => 12.,
                _ if ch.is_ascii_uppercase() => 9.8,
                _ if ch.is_ascii() => 7.7,
                _ => 13.,
            })
            .sum::<f32>();
        let width = (text_width + if logo.is_some() { 42. } else { 20. })
            .ceil()
            .min(view.w);
        if x + width > view.right() + 0.1 {
            x = view.x;
            height += 37.;
        }
        let b = r(x, view.y - offset + height, width, 31.);
        if b.y >= view.y && b.bottom() <= view.bottom() {
            c.alpha(b, 9., t.head, 212);
            if let Some((image, i)) = logo {
                let icon = r(x + 6., b.y + 5., 21., 21.);
                c.picture(
                    image,
                    r(
                        icon.x - 21. * i as f32,
                        icon.y,
                        21. * TOOLS.len() as f32,
                        21.,
                    ),
                    icon,
                    5.,
                );
                c.title_line(r(x + 32., b.y, width - 35., 31.), label, 13., t.ink, false);
            } else {
                c.center(b, label, 13., t.ink, false);
            }
        }
        x += width + 6.;
    }
    height + 34.
}

// Crop to the scroll viewport as well as the artwork frame.
fn artwork(c: &mut Canvas, img: &Pixmap, frame: Rect, view: Rect) -> Option<Rect> {
    let y = frame.y.max(view.y);
    let bottom = frame.bottom().min(view.bottom());
    if bottom <= y {
        return None;
    }
    let clip = r(frame.x, y, frame.w, bottom - y);
    let scale = (frame.w / img.width() as f32).max(frame.h / img.height() as f32);
    let w = img.width() as f32 * scale;
    let h = img.height() as f32 * scale;
    c.picture(
        img,
        r(
            frame.x + (frame.w - w) / 2.,
            frame.y + (frame.h - h) / 2.,
            w,
            h,
        ),
        clip,
        12.,
    );
    Some(clip)
}

impl Desktop {
    fn profile_navigation(&mut self, area: Rect, t: Theme) -> Rect {
        let sections: Vec<_> = self.profile.tabs().collect();
        let count = sections.len() as f32;
        let wide = area.w >= 640. && area.h >= 110. + count * 38.;
        let side = (area.w * 0.245).clamp(182., 218.);
        let tall = wide && area.h >= 195. + count * 43.;
        let compact = area.h < 325.;
        let height = if tall {
            177.
        } else if wide || compact {
            60.
        } else {
            77.
        };
        let header = r(area.x, area.y, if wide { side } else { area.w }, height);
        let p = &self.profile;
        let c = &mut self.canvas;
        widgets::cover(c, &self.photos[1], header, 15.);
        c.alpha(header, 15., 0x061631, 141);
        let size = if tall { 62. } else { height - 24. };
        let avatar = r(
            header.x + 15.,
            header.y + if tall { 17. } else { 12. },
            size,
            size,
        );
        c.alpha(avatar.inset(-2.), size * 0.3, WHITE, 215);
        if let Some(photo) = &p.avatar {
            widgets::cover(c, photo, avatar, size * 0.27);
        } else {
            c.enamel(avatar, size * 0.27, 0x68e6e1, 0x2454b6);
            icons::ribbon(
                c,
                avatar.x + size / 2.,
                avatar.y + size / 2.,
                size * 0.56,
                WHITE,
            );
        }
        let tx = if tall { avatar.x } else { avatar.right() + 13. };
        let width = header.right() - tx - 9.;
        let by = if tall {
            avatar.bottom() + 9.
        } else if wide || compact {
            header.y + 15.
        } else {
            header.y + 12.
        };
        c.title_line(
            r(tx, by, width, 30.),
            &p.data.name,
            if tall { 23. } else { 19. },
            WHITE,
            true,
        );
        if tall {
            for (i, line) in p.data.tagline.split(" · ").take(2).enumerate() {
                c.title_line(
                    r(tx, by + 33. + i as f32 * 19., width, 19.),
                    line,
                    13.,
                    WHITE,
                    false,
                );
            }
        } else if !wide && !compact {
            c.title_line(
                r(tx, by + 30., width, 22.),
                &p.data.tagline,
                13.,
                WHITE,
                false,
            );
        }
        let columns = if wide {
            1
        } else if area.w < count * 85. {
            sections.len().div_ceil(2)
        } else {
            sections.len()
        };
        let rows = sections.len().div_ceil(columns);
        let top = header.bottom() + if wide { 14. } else { 8. };
        let row = if wide {
            ((area.bottom() - top) / count).min(49.)
        } else if compact {
            30.
        } else {
            39.
        };
        let col = header.w / columns as f32;
        if !wide {
            c.alpha(r(area.x, top, area.w, rows as f32 * row), 12., t.line, 105);
        }
        for (k, (i, label)) in sections.into_iter().enumerate() {
            let b = r(
                area.x + (k % columns) as f32 * col,
                top + (k / columns) as f32 * row,
                col,
                row,
            );
            let op = Op::ProfileTab(i);
            let active = self.profile.tab == i;
            if active || self.hot(op) {
                self.canvas
                    .panel(b.inset(2.), 10., if active { t.bg } else { t.hover });
            }
            let ink = if active { t.accent } else { t.ink };
            if wide {
                let app = match i {
                    0 => PROFILE,
                    1 => TIMELINE,
                    3 => TERM,
                    4 => GALLERY,
                    5 => PREFS,
                    6 => GARAGE,
                    _ => PROJECTS,
                };
                self.canvas.icon(app, b.x + 25., b.y + row / 2., 23.);
                self.canvas
                    .title_line(r(b.x + 48., b.y, b.w - 53., row), label, 15., ink, active);
            } else {
                self.canvas
                    .center(b, label, if col < 90. { 12. } else { 14. }, ink, active);
            }
            self.add(Some(PROFILE), b, op, label);
        }
        if wide {
            let gap = if area.w >= 750. { 24. } else { 15. };
            let left = header.right() + gap * 2.;
            self.canvas.panel(
                r(header.right() + gap, area.y + 2., 1., area.h - 4.),
                0.,
                t.line,
            );
            r(left, area.y + 2., area.right() - left - 6., area.h - 4.)
        } else {
            let y = top + row * rows as f32 + if compact { 6. } else { 15. };
            r(area.x + 4., y, area.w - 8., (area.bottom() - y).max(1.))
        }
    }

    pub(super) fn profile_link(&mut self, project: bool, i: usize) {
        let url = &self.profile.link(project, i).url;
        match url.as_str() {
            "/dev/" => self.show_notes(),
            "/gallery/" => self.launch(GALLERY),
            "/music/" => self.launch(MUSIC),
            _ if destination(url) => self.link = url.clone(),
            _ => {}
        }
    }
    pub(super) fn profile_scroll(&mut self, dy: f32) {
        let p = &mut self.profile;
        if scroll_offset(&mut p.offset, dy, p.limit) {
            self.invalidate();
        }
    }
    pub(super) fn profile_window(&mut self, a: Rect, t: Theme) {
        let pad = app_padding(a);
        let w = (a.w - 2. * pad).min(990.);
        let x = a.x + (a.w - w) * 0.5;
        let y = a.y + 46. + pad;
        if !self.profile.populated {
            self.empty_view(
                r(x, y, w, a.bottom() - y - pad),
                PROFILE,
                tr!("아직 소개가 없습니다", "No profile yet"),
                tr!(
                    "소개와 연락처가 이곳에 표시됩니다",
                    "Bio and contact information will appear here."
                ),
                t,
            );
            return;
        }
        let view = self.profile_navigation(r(x, y, w, a.bottom() - y - pad), t);
        let top = view.y;
        let p = &self.profile;
        let d = &p.data;
        let c = &mut self.canvas;
        let mut used = 0.;
        let heading = match p.tab {
            1 => tr!("경력과 학력", "Career & education"),
            2 => tr!("프로젝트", "Projects"),
            3 => tr!("기술과 작업 환경", "Skills & tools"),
            4 => tr!("창작과 일상", "Life & art"),
            5 => tr!("제가 개발하는 방식", "How I build software"),
            6 => tr!("모터스포츠", "Motorsport"),
            _ => "",
        };
        if !heading.is_empty() {
            used += c.body(view, heading, 22., t.ink, true, p.offset) + 14.;
        }
        if p.tab == 0 {
            if !d.motto.is_empty() {
                used += c.body(
                    view,
                    &d.motto,
                    if view.w < 420. { 17. } else { 22. },
                    t.accent,
                    true,
                    p.offset,
                ) + 10.;
            }
            used += c.body(view, &d.bio, 15., t.ink, false, p.offset - used) + 18.;
            if let (Some(rally), Some(gmr)) = (
                d.motorsport.first().and_then(|x| x.image.as_ref()),
                d.interests.first().and_then(|x| x.image.as_ref()),
            ) {
                let cw = (view.w - 12.) / 2.;
                let h = (cw * 0.55).min(187.);
                for (col, (id, label, img)) in [
                    (6, tr!("모터스포츠", "Motorsport"), rally),
                    (4, tr!("창작과 일상", "Life & art"), gmr),
                ]
                .into_iter()
                .enumerate()
                {
                    let frame = r(
                        view.x + col as f32 * (cw + 12.),
                        top + used - p.offset,
                        cw,
                        h,
                    );
                    let op = Op::ProfileTab(id);
                    if let Some(clip) = artwork(c, img, frame, view) {
                        if self.hover == Some(op) || self.focus == Some(op) {
                            c.alpha(clip, 12., WHITE, 28);
                        }
                        let tag = r(
                            frame.x + 8.,
                            frame.bottom() - 34.,
                            if id == 6 { 98. } else { 101. },
                            27.,
                        );
                        if tag.y >= view.y && tag.bottom() <= view.bottom() {
                            c.alpha(tag, 9., 0x07162e, 210);
                            c.center(tag, &format!("{label}  →"), 13., WHITE, true);
                        }
                        self.hits.push(Hit {
                            win: Some(PROFILE),
                            op,
                            area: clip,
                            name: label,
                        });
                    }
                }
                used += h + 19.;
            }
        }
        if p.tab == 3 && !d.stack.is_empty() {
            used += c.body(
                view,
                tr!("주력 언어", "Main languages"),
                16.,
                t.ink,
                true,
                p.offset - used,
            ) + 10.;
            let mut left = view.x;
            for (skill, logo) in d.stack.iter().zip(&p.logos) {
                let width = (skill
                    .chars()
                    .map(|ch| if ch.is_ascii() { 8.5 } else { 14. })
                    .sum::<f32>()
                    + if logo.is_some() { 53. } else { 26. })
                .min(view.w);
                if left + width > view.right() + 0.1 {
                    left = view.x;
                    used += 48.;
                }
                let b = r(left, top + used - p.offset, width, 40.);
                if b.y >= top && b.bottom() <= view.bottom() {
                    c.panel(b, 11., t.head);
                    if let Some(logo) = logo {
                        widgets::cover(c, logo, r(b.x + 10., b.y + 9., 22., 22.), 4.);
                        c.title_line(r(b.x + 40., b.y, b.w - 45., b.h), skill, 14., t.ink, true);
                    } else {
                        c.center(b, skill, 13., t.accent, true);
                    }
                }
                left += width + 8.;
            }
            used += 55.;
            if !d.skills.is_empty() {
                used += c.body(
                    view,
                    tr!("사용해 본 기술", "Technologies I've used"),
                    16.,
                    t.ink,
                    true,
                    p.offset - used,
                ) + 10.;
            }
        }

        for (i, item) in p.items().iter().enumerate() {
            let timeline = p.tab == 1;
            let app = if matches!(p.tab, 4 | 6) {
                interest_app(&item.url)
            } else {
                None
            };
            let expanded = timeline && p.expanded.contains(&i);
            let action = match p.tab {
                0 | 2 => Some(Op::ProfileLink(p.tab == 2, i)),
                1 if !item.body.is_empty() => Some(Op::Career(i)),
                4 | 6 => app.map(Op::Launch),
                _ => None,
            };
            if matches!(p.tab, 4 | 6)
                && let Some(img) = &item.image
            {
                let frame = r(
                    view.x,
                    top + used - p.offset,
                    view.w,
                    (view.w * 0.43).min(275.),
                );
                artwork(c, img, frame, view);
                used += frame.h + 7.;
                if !item.status.is_empty() {
                    used += c.body(view, &item.status, 13., t.muted, false, p.offset - used) + 10.;
                }
            }
            let start = top + used - p.offset;
            let stripe = item
                .color
                .strip_prefix('#')
                .filter(|x| x.len() == 6)
                .and_then(|s| u32::from_str_radix(s, 16).ok());
            if let Some(color) = stripe
                && start >= top
                && start + 23. <= view.bottom()
            {
                c.panel(r(view.x + 1., start + 3., 5., 20.), 2., color);
            }
            if p.tab == 5 && start >= top && start + 28. <= view.bottom() {
                let badge = r(view.x, start, 33., 28.);
                c.panel(badge, 9., t.selected);
                c.center(badge, &format!("{:02}", i + 1), 13., t.accent, true);
            }
            let inset = if timeline {
                25.
            } else if stripe.is_some() {
                16.
            } else if app.is_some() || p.tab == 5 {
                46.
            } else {
                2.
            };
            let body = r(
                view.x + inset,
                top,
                view.w - inset - if action.is_some() { 29. } else { 1. },
                view.h,
            );
            if let Some(id) = app
                && stripe.is_none()
                && start >= top
                && start + 34. <= view.bottom()
            {
                c.icon(id, view.x + 18., start + 17., 34.);
            }
            if timeline {
                if start + 11. >= top + 5. && start + 16. <= view.bottom() {
                    c.circle(view.x + 7., start + 11., 5., t.accent);
                }
                used += c.body(body, &item.date, 13., t.accent, true, p.offset - used);
            }
            let hot = action.is_some() && (self.hover == action || self.focus == action);
            used += c.body(
                body,
                &item.title,
                16.,
                if expanded || hot || p.tab == 0 {
                    t.accent
                } else {
                    t.ink
                },
                true,
                p.offset - used,
            );
            if !item.detail.is_empty() {
                used += 4.;
                used += c.body(
                    body,
                    &item.detail,
                    if p.tab >= 3 { 15. } else { 14. },
                    if p.tab >= 3 {
                        graphics::mix(t.ink, t.muted, 0.45)
                    } else {
                        t.muted
                    },
                    false,
                    p.offset - used,
                );
            }
            if !item.stack.is_empty() && p.tab == 3 {
                used += 10.;
                used += tool_rows(c, p.tools.as_ref(), &item.stack, body, p.offset - used, t);
            } else if !item.stack.is_empty() && matches!(p.tab, 4 | 6) {
                used += 6.;
                used += c.body(
                    body,
                    &item.stack.join("   ·   "),
                    13.,
                    t.accent,
                    true,
                    p.offset - used,
                );
            }
            if expanded {
                used += 9.;
                used += c.body(body, &item.body, 15., t.ink, false, p.offset - used);
            }
            used += 12.;
            let bottom = top + used - p.offset;
            if let Some(op) = action
                && bottom > top
                && start < view.bottom()
            {
                let y = start.max(top);
                let b = r(view.x, y, view.w, bottom.min(view.bottom()) - y);
                self.hits.push(Hit {
                    area: b,
                    op,
                    win: Some(PROFILE),
                    name: if timeline {
                        if expanded {
                            tr!("경력 접기", "Collapse role")
                        } else {
                            tr!("경력 펼치기", "Expand role")
                        }
                    } else if let Some(id) = app {
                        match id {
                            GARAGE => tr!("개러지", "Garage"),
                            MUSIC => tr!("음악", "Music"),
                            _ => tr!("갤러리", "Gallery"),
                        }
                    } else {
                        tr!("열기", "Open")
                    },
                });
                if b.h > 20. {
                    let u = b.right() - 14.;
                    let v = y + b.h / 2.;
                    if timeline {
                        let dy = if expanded { -2.5 } else { 2.5 };
                        c.line(
                            &[(u - 5., v - dy), (u, v + dy), (u + 5., v - dy)],
                            1.8,
                            t.accent,
                        );
                    } else {
                        c.line(
                            &[(u - 4., v - 5.), (u + 1., v), (u - 4., v + 5.)],
                            1.8,
                            t.accent,
                        );
                    }
                }
            }
            if i + 1 < p.items().len() && bottom > top && bottom < view.bottom() {
                c.panel(r(body.x, bottom, body.w, 1.), 0., t.line);
            }
            used += 12.;
        }
        self.profile.limit = (used - view.h).max(0.);
        if self.profile.offset > self.profile.limit {
            self.profile.offset = self.profile.limit;
            self.dirty = true;
        }
        c.scroll_rail(
            r(view.right() + 7., top, 4., view.h),
            self.profile.offset,
            self.profile.limit,
            t,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn volume(json: &str) -> Vec<u8> {
        let mut data = vec![];
        for entry in ["profile.json", json] {
            data.extend((entry.len() as u32).to_le_bytes());
            data.extend(entry.as_bytes());
        }
        data
    }
    #[test]
    fn scroll_only_redraws_when_position_changes() {
        let mut os = Desktop::new("/profile/", &[], true);
        os.profile.limit = 100.;
        os.dirty = false;
        for _ in 0..60 {
            os.profile_scroll(-40.);
            assert!(os.key("ArrowUp", false));
        }
        assert!(!os.dirty);
        os.profile_scroll(150.);
        assert!(os.dirty);
        assert_eq!(os.profile.offset, 100.);
        os.dirty = false;
        assert!(os.key("ArrowDown", false));
        assert!(!os.dirty);
        os.profile_scroll(-0.25);
        assert!(os.dirty);
        assert_eq!(os.profile.offset, 99.75);
        os.profile_scroll(0.);
        assert!(os.dirty);
    }
    #[test]
    fn profile_archive_navigation() {
        let mut os = Desktop::new(
            "/profile/",
            &volume(
                r#"{"engineering":[{"title":"개발 철학","detail":"검증"}],"motorsport":[{"title":"레이스","stack":["WRC"],"cover":"missing.png"}],"interests":[{"title":"사진"}]}"#,
            ),
            true,
        );
        os.resize(1440., 900., 1.);
        assert_eq!(
            os.profile.tabs().map(|(i, _)| i).collect::<Vec<_>>(),
            [0, 5, 6, 4]
        );
        assert_eq!(
            os.profile.tools.as_ref().unwrap().width(),
            TOOLS.len() as u32 * 48
        );
        os.dispatch(PROFILE, abi::OPEN, 5);
        assert!(os.profile.description().contains("검증"));
        os.profile.offset = 120.;
        os.dispatch(PROFILE, abi::OPEN, 6);
        assert!(os.profile.description().contains("WRC"));
        assert!(os.profile.items()[0].image.is_none());
        assert_eq!(os.profile.offset, 0.);
        os.dispatch(PROFILE, abi::OPEN, 2);
        assert_eq!(os.profile.tab, 6);
    }
    #[test]
    fn optional_sections_and_career_details() {
        let mut os = Desktop::new(
            "/profile/",
            &volume(
                r#"{"timeline":[{"title":"개발","body":"상세 업무"}],"stack":["Python"],"interests":[{"title":"여행","url":"/gallery/"}]}"#,
            ),
            true,
        );
        os.resize(1024., 768., 1.);
        assert_eq!(
            os.profile.tabs().map(|(i, _)| i).collect::<Vec<_>>(),
            [0, 1, 3, 4]
        );
        os.dispatch(PROFILE, abi::OPEN, 1);
        assert!(!os.profile.description().contains("상세 업무"));
        os.profile.toggle(0);
        assert!(os.profile.description().contains("상세 업무"));
        os.profile.toggle(0);
        assert!(!os.profile.description().contains("상세 업무"));
        os.dispatch(PROFILE, abi::OPEN, 3);
        assert!(os.profile.description().contains("Python"));
        os.dispatch(PROFILE, abi::OPEN, 4);
        assert!(os.profile.description().contains("여행"));
        os.dispatch(PROFILE, abi::OPEN, abi::PROFILE_TABS);
        assert_eq!(os.profile.tab, 4);
        assert_eq!(interest_app("/gallery/"), Some(GALLERY));
        assert_eq!(interest_app("/studio/"), None);
    }
    #[test]
    fn profile_content_and_destinations() {
        let p = Profile::mount(&volume(
            r#"{"name":"테스트","avatar":"missing.png","links":[{"title":"GitHub","url":"https://github.com/example"},{"title":"bad","url":"javascript:void(0)"}]}"#,
        ));
        assert_eq!(p.data.links.len(), 1);
        assert!(p.avatar.is_none());
        assert!(p.description().contains("GitHub"));
        assert_eq!(Profile::mount(&volume("{")).data.name, "갈피");
    }
    #[test]
    fn profile_tabs_open_project_in_another_window() {
        let mut os = Desktop::new(
            "/profile/",
            &volume(
                r#"{"timeline":[{"title":"첫 부팅"}],"projects":[{"title":"사진","url":"/gallery/"}]}"#,
            ),
            true,
        );
        os.resize(1440., 900., 1.);
        assert_eq!(os.address(), "/profile/");
        os.dispatch(PROFILE, abi::OPEN, 1);
        assert!(os.profile.description().contains("첫 부팅"));
        os.dispatch(PROFILE, abi::OPEN, 2);
        os.dispatch(PROFILE, abi::OPEN, 3);
        assert_eq!(os.profile.tab, 2);
        os.run(Hit {
            win: Some(PROFILE),
            op: Op::ProfileLink(true, 0),
            area: Rect::default(),
            name: "사진",
        });
        assert_eq!(os.address(), routes::project("사진", 0));
        assert!(os.projects_description().contains("사진"));
        os.run(Hit {
            win: Some(PROJECTS),
            op: Op::ProjectLaunch(0),
            area: Rect::default(),
            name: "앱 열기",
        });
        assert!(os.wm.visible(PROFILE) && os.wm.visible(GALLERY));
    }
}
