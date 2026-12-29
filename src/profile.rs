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
        let mut data: Data = routes::files(bytes)
            .find(|(name, _)| *name == "profile.json")
            .and_then(|(_, s)| serde_json::from_slice(s).ok())
            .unwrap_or_default();
        let named = !data.name.trim().is_empty();
        if !named {
            data.name = "갈피".into();
        }
        data.links
            .retain(|item| !item.title.is_empty() && destination(&item.url));
        for item in &mut data.projects {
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
            populated: named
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
    pub fn select(&mut self, tab: usize) {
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
            return "아직 소개가 없습니다".into();
        }
        let mut text = format!("{}\n{}", d.name, d.tagline);
        if self.tab == 0 {
            text.push_str(&format!("\n{}\n{}", d.bio, d.stack.join(", ")))
        }
        for item in self.items() {
            text.push_str(&format!("\n{} {} {}", item.date, item.title, item.detail));
        }
        text
    }
}
impl Desktop {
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
        self.profile.offset = (self.profile.offset + dy).clamp(0., self.profile.limit);
        self.invalidate();
    }
    pub(super) fn profile_window(&mut self, a: Rect, t: Theme) {
        let small = a.h < 420.;
        let pad = app_padding(a);
        let w = (a.w - 2. * pad).min(840.);
        let x = a.x + (a.w - w) * 0.5;
        let y = a.y + 46. + pad;
        if !self.profile.populated {
            self.empty_view(
                r(x, y, w, a.bottom() - y - pad),
                PROFILE,
                "아직 소개가 없습니다",
                "소개와 연락처가 이곳에 표시됩니다",
                t,
            );
            return;
        }
        let h = if small {
            54.
        } else if w < 420. {
            105.
        } else {
            154.
        };
        let banner = r(x, y, w, h);
        let p = &self.profile;
        let d = &p.data;
        let c = &mut self.canvas;
        widgets::cover(c, &self.photos[1], banner, 16.);
        c.alpha(banner, 16., 0x071c39, 112);
        let s = if small {
            36.
        } else if w < 420. {
            62.
        } else {
            92.
        };
        let icon = r(
            x + if small { 10. } else { s * 0.34 },
            y + (h - s) / 2.,
            s,
            s,
        );
        c.alpha(icon.inset(-3.), s * 0.29, WHITE, 200);
        if let Some(photo) = &p.avatar {
            widgets::cover(c, photo, icon, s * 0.26);
        } else {
            c.enamel(icon, s * 0.26, 0x68e6e1, 0x2454b6);
            icons::ribbon(c, icon.x + s / 2., icon.y + s / 2., s * 0.56, WHITE);
        }
        let tx = icon.right() + s * 0.27;
        let tw = banner.right() - tx - 12.;
        let cy = y + h / 2.;
        c.title_line(
            r(tx, cy - if small { 20. } else { 35. }, tw, 40.),
            &d.name,
            if small { 19. } else { 28. },
            WHITE,
            true,
        );
        if !small {
            c.title_line(
                r(tx, cy + 8., tw, 26.),
                &d.tagline,
                if w < 420. { 13. } else { 15. },
                WHITE,
                false,
            );
        }
        let tabs = r(
            x,
            banner.bottom() + if small { 6. } else { 16. },
            w,
            if small { 34. } else { 43. },
        );
        self.canvas.alpha(tabs, 12., t.line, 105);
        for (i, name) in ["소개", "활동 기록", "프로젝트"].into_iter().enumerate() {
            let cell = r(x + i as f32 * w / 3., tabs.y, w / 3., tabs.h);
            let op = Op::ProfileTab(i);
            let active = self.profile.tab == i;
            if active || self.hot(op) {
                self.canvas
                    .panel(cell.inset(3.), 10., if active { t.bg } else { t.hover });
            }
            self.canvas.center(
                cell,
                name,
                14.,
                if active { t.accent } else { t.ink },
                active,
            );
            self.add(Some(PROFILE), cell, op, name);
        }
        let top = tabs.bottom() + if small { 8. } else { 22. };
        let view = r(x + 5., top, w - 10., a.bottom() - top - pad);
        let p = &self.profile;
        let d = &p.data;
        let c = &mut self.canvas;
        let mut used = 0.;
        if p.tab == 0 {
            used += c.body(view, &d.bio, 16., t.ink, false, p.offset) + 22.;
            used += c.body(view, "기술 스택", 16., t.ink, true, p.offset - used) + 9.;
            let mut left = view.x;
            for skill in &d.stack {
                let width = (skill
                    .chars()
                    .map(|ch| if ch.is_ascii() { 8.5 } else { 14. })
                    .sum::<f32>()
                    + 26.)
                    .min(view.w);
                if left + width > view.right() + 0.1 {
                    left = view.x;
                    used += 41.;
                }
                let b = r(left, top + used - p.offset, width, 33.);
                if b.y >= top && b.bottom() <= view.bottom() {
                    c.panel(b, 11., t.head);
                    c.center(b, skill, 13., t.accent, true);
                }
                left += width + 8.;
            }
            used += 55.;
            if !d.links.is_empty() {
                used += c.body(view, "링크", 16., t.ink, true, p.offset - used) + 6.;
            }
        }
        if p.tab != 0 && p.items().is_empty() {
            c.center(view, "아직 등록된 내용이 없습니다", 14., t.muted, false);
        }
        for (i, item) in p.items().iter().enumerate() {
            let timeline = p.tab == 1;
            let linked = !timeline && (p.tab == 2 || destination(&item.url));
            let op = Op::ProfileLink(p.tab == 2, i);
            let start = top + used - p.offset;
            let body = r(
                view.x + if timeline { 25. } else { 2. },
                top,
                view.w - 38.,
                view.h,
            );
            if timeline {
                if start + 11. >= top + 5. && start + 16. <= view.bottom() {
                    c.circle(view.x + 7., start + 11., 5., t.accent);
                }
                used += c.body(body, &item.date, 13., t.accent, true, p.offset - used);
            }
            let hot = self.hover == Some(op) || self.focus == Some(op);
            used += c.body(
                body,
                &item.title,
                16.,
                if linked && (hot || p.tab == 0) {
                    t.accent
                } else {
                    t.ink
                },
                true,
                p.offset - used,
            );
            if !item.detail.is_empty() {
                used += 4.;
                used += c.body(body, &item.detail, 14., t.muted, false, p.offset - used);
            }
            used += 12.;
            let bottom = top + used - p.offset;
            if linked && bottom > top && start < view.bottom() {
                let y = start.max(top);
                let b = r(view.x, y, view.w, bottom.min(view.bottom()) - y);
                self.hits.push(Hit {
                    area: b,
                    op,
                    win: Some(PROFILE),
                    name: "열기",
                });
                if b.h > 20. {
                    let u = b.right() - 14.;
                    let v = y + b.h / 2.;
                    c.line(
                        &[(u - 4., v - 5.), (u + 1., v), (u - 4., v + 5.)],
                        1.8,
                        t.accent,
                    );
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
