use super::*;
use design::*;

#[derive(Default)]
pub(super) struct Portfolio {
    pub(super) selected: Option<usize>,
    pub page: usize,
    pub(super) offset: f32,
    limit: f32,
}
impl Portfolio {
    pub fn select(&mut self, id: Option<usize>) {
        self.selected = id;
        self.offset = 0.;
        self.limit = 0.;
    }
}
impl Desktop {
    pub(super) fn projects_description(&self) -> String {
        let items = self.profile.projects();
        if let Some(i) = self.projects.selected {
            let p = &items[i];
            return format!(
                "{}\n{} {}\n{}\n{}\n{}",
                p.title,
                p.date,
                p.status,
                p.detail,
                p.stack.join(", "),
                p.body
            );
        }
        items
            .iter()
            .map(|p| p.title.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub(super) fn projects_scroll(&mut self, dy: f32) {
        let p = &mut self.projects;
        p.offset = (p.offset + dy).clamp(0., p.limit);
        self.invalidate();
    }
    fn project_button(&mut self, b: Rect, op: Op, label: &'static str, t: Theme) {
        let active = self.hot(op) || matches!(op, Op::ProjectLaunch(_));
        self.canvas
            .panel(b, 11., if active { t.selected } else { t.head });
        self.canvas
            .center(b, label, 13., if active { t.accent } else { t.ink }, true);
        self.add(Some(PROJECTS), b, op, label);
    }
    pub(super) fn projects_window(&mut self, a: Rect, t: Theme) {
        let small = a.h < 390. || a.w < 600.;
        let pad = if small { 14. } else { 28. };
        let b = r(
            a.x + pad,
            a.y + 46. + pad,
            a.w - 2. * pad,
            a.h - 46. - 2. * pad,
        );
        self.canvas
            .alpha(r(a.x, a.y + 46., a.w, a.h - 46.), WINDOW_RADIUS, t.bg, 210);
        if let Some(i) = self.projects.selected {
            return self.project_detail(b, i, t);
        }
        let n = self.profile.projects().len();
        self.canvas.text(
            r(b.x, b.y, b.w - 60., 39.),
            "포트폴리오",
            if small { 21. } else { 26. },
            t.ink,
            true,
        );
        self.canvas.center(
            r(b.right() - 56., b.y, 56., 39.),
            &format!("{n}개"),
            14.,
            t.muted,
            true,
        );
        if n == 0 {
            self.canvas
                .center(b, "등록된 프로젝트가 없습니다", 15., t.muted, false);
            return;
        }
        let gap = if small { 10. } else { 20. };
        let cols = if small { 1 } else { 2 };
        let top = b.y + if small { 47. } else { 56. };
        let room = b.bottom() - top;
        let min = if small { 97. } else { 208. };
        let needs_pages = n > cols * ((room / min) as usize).max(1);
        let available = room - if needs_pages { 42. } else { 0. };
        let rows = ((available / min) as usize).max(1).min(n.div_ceil(cols));
        let per = rows * cols;
        let pages = n.div_ceil(per);
        self.projects.page = self.projects.page.min(pages - 1);
        let page = self.projects.page;
        let w = (b.w + gap) / cols as f32 - gap;
        let h = ((available + gap) / rows as f32 - gap).min(if small { 125. } else { 360. });
        for i in page * per..n.min((page + 1) * per) {
            let j = i % per;
            let cell = r(
                b.x + (j % cols) as f32 * (w + gap),
                top + (j / cols) as f32 * (h + gap),
                w,
                h,
            );
            let op = Op::Project(i);
            let hot = self.hot(op);
            let item = &self.profile.projects()[i];
            let c = &mut self.canvas;
            c.alpha(
                cell,
                16.,
                if hot { t.selected } else { t.bg },
                if hot { 225 } else { 165 },
            );
            let cover = if small {
                r(cell.x + 7., cell.y + 7., (cell.w * 0.31).min(150.), h - 14.)
            } else {
                r(cell.x + 7., cell.y + 7., w - 14., h - 79.)
            };
            if let Some(img) = &item.image {
                widgets::cover(c, img, cover, 11.);
            } else {
                c.enamel(cover, 11., 0x477ba8, 0x343358);
                c.icon(
                    PROJECTS,
                    cover.x + cover.w / 2.,
                    cover.y + cover.h / 2.,
                    cover.h.min(54.) * 0.78,
                );
            }
            let x = if small {
                cover.right() + 12.
            } else {
                cell.x + 16.
            };
            let y = if small {
                cell.y + h / 2. - 26.
            } else {
                cover.bottom() + 8.
            };
            let width = cell.right() - x - 10.;
            c.title_line(
                r(x, y, width, 26.),
                &item.title,
                if small { 16. } else { 19. },
                t.ink,
                true,
            );
            c.title_line(
                r(x, y + 29., width, 21.),
                &item.stack.join("  ·  "),
                13.,
                t.muted,
                false,
            );
            if !small && !item.status.is_empty() {
                let badge = r(cover.x + 10., cover.y + 10., 76., 28.);
                c.alpha(badge, 10., 0x0c223b, 205);
                c.center(badge, &item.status, 12., WHITE, true);
            }
            self.add(Some(PROJECTS), cell, op, "프로젝트 보기");
        }
        if pages > 1 {
            let y = b.bottom() - 36.;
            self.canvas.center(
                r(b.x, y, b.w, 36.),
                &format!("{} / {pages}", page + 1),
                13.,
                t.muted,
                false,
            );
            if page > 0 {
                self.project_button(r(b.x, y, 66., 36.), Op::ProjectPage(page - 1), "이전", t);
            }
            if page + 1 < pages {
                self.project_button(
                    r(b.right() - 66., y, 66., 36.),
                    Op::ProjectPage(page + 1),
                    "다음",
                    t,
                );
            }
        }
    }
    fn project_detail(&mut self, b: Rect, i: usize, t: Theme) {
        self.project_button(r(b.x, b.y, 58., 38.), Op::ProjectBack, "목록", t);
        let mut end = b.right();
        let item = &self.profile.projects()[i];
        let repo = !item.repo.is_empty();
        if profile::destination(&item.url) {
            let label = match item.url.as_str() {
                "/dev/" => "개발 노트",
                "/music/" | "/gallery/" => "앱 열기",
                _ => "사이트 열기",
            };
            self.project_button(r(end - 90., b.y, 90., 38.), Op::ProjectLaunch(i), label, t);
            end -= 98.;
        }
        if repo {
            self.project_button(r(end - 74., b.y, 74., 38.), Op::ProjectRepo(i), "저장소", t);
        }
        let item = &self.profile.projects()[i];
        let view = r(b.x, b.y + 54., b.w - 8., b.h - 54.);
        let c = &mut self.canvas;
        let offset = self.projects.offset;
        let mut used = 0.;
        if let Some(img) = &item.image {
            let z = (view.w / img.width() as f32).min(310. / img.height() as f32);
            let w = z * img.width() as f32;
            let h = z * img.height() as f32;
            let area = r(view.x + (view.w - w) / 2., view.y - offset, w, h);
            let bottom = area.bottom().min(view.bottom());
            if bottom > view.y {
                c.picture(img, area, r(area.x, view.y, w, bottom - view.y), 12.);
            }
            used = h + 18.;
        }
        let meta = [item.date.as_str(), item.status.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("    ·    ");
        let stack = item.stack.join("    ·    ");
        for (text, size, ink, bold, gap) in [
            (meta.as_str(), 13., t.accent, true, 4.),
            (item.title.as_str(), 22., t.ink, true, 5.),
            (item.detail.as_str(), 15., t.ink, false, 12.),
            (stack.as_str(), 14., t.accent, true, 16.),
            (item.body.as_str(), 15., t.ink, false, 6.),
        ] {
            if !text.is_empty() {
                used += c.body(view, text, size, ink, bold, offset - used) + gap;
            }
        }
        self.projects.limit = (used - view.h).max(0.);
        if offset > self.projects.limit {
            self.projects.offset = self.projects.limit;
            self.dirty = true;
        }
        if self.projects.limit > 0. {
            let z = view.h / used;
            c.panel(
                r(b.right() - 2., view.y + offset * z, 3., view.h * z),
                1.5,
                t.muted,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portfolio_navigation_and_optional_metadata() {
        let mut volume = vec![];
        for field in [
            "profile.json",
            r#"{"projects":[{"title":"앱","body":"만든 과정","repo":"javascript:bad","cover":"missing.png"}]}"#,
        ] {
            volume.extend((field.len() as u32).to_le_bytes());
            volume.extend(field.as_bytes());
        }
        let mut os = Desktop::new("/projects/", &volume, true);
        os.resize(390., 844., 1.);
        assert_eq!(os.address(), "/projects/");
        assert!(os.profile.projects()[0].image.is_none());
        assert!(os.profile.projects()[0].repo.is_empty());
        os.dispatch(PROJECTS, abi::OPEN, 0);
        assert!(os.projects_description().contains("만든 과정"));
        os.dispatch(PROJECTS, abi::BACK, 0);
        assert_eq!(os.projects_description(), "앱");
        os.dispatch(PROJECTS, abi::OPEN, 10);
        assert!(os.projects.selected.is_none());
    }
}
