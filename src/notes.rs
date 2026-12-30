use super::*;
use design::*;

impl Desktop {
    pub(super) fn note_index(&mut self, a: Rect, t: Theme) {
        let series = self.notes.series != series::View::Off;
        let width = (a.w - (a.w * 0.1).clamp(30., 84.)).min(740.);
        let x = a.x + (a.w - width) * 0.5;
        let y = a.y + if a.h < 400. { 58. } else { 76. };
        let narrow = width < 440.;
        let stack = width < 301.;
        if !stack {
            self.canvas.text(
                r(x, y, width - 195., 40.),
                tr!("개발 노트", "Dev Notes"),
                if narrow { 21. } else { 27. },
                t.ink,
                true,
            );
        }
        let tw = if stack { width } else { 192. };
        let tabs = r(x + width - tw, y, tw, 40.);
        self.canvas.alpha(tabs, 14., t.line, 112);
        for (k, label) in [
            tr!("전체", "All"),
            tr!("시리즈", "Series"),
            tr!("책갈피", "Bookmarks"),
        ]
        .into_iter()
        .enumerate()
        {
            let op = if k == 1 {
                Op::Series(None)
            } else {
                Op::NoteSaved(k == 2)
            };
            let step = (tw - 6.) / 3.;
            let tab = r(tabs.x + 3. + k as f32 * step, y + 3., step, 34.);
            let active = if series {
                k == 1
            } else {
                k != 1 && self.notes.saved == (k == 2)
            };
            if active || self.hot(op) {
                self.canvas
                    .panel(tab, 11., if active { t.bg } else { t.hover });
            }
            self.canvas.center(
                tab,
                label,
                13.,
                if active { t.accent } else { t.muted },
                active,
            );
            self.add(Some(READER), tab, op, label);
        }
        let tools = y + if a.h < 400. { 44. } else { 54. };
        if series {
            return self.series_page(r(x, tools, width, a.bottom() - tools - 12.), t);
        }
        if !self.posts.iter().any(|post| post.dev) {
            let (title, hint) = if self.notes.saved {
                (
                    tr!("아직 책갈피가 없습니다", "No bookmarks yet"),
                    tr!(
                        "글에서 책갈피를 누르면 여기에 모입니다",
                        "Bookmark a post to find it here."
                    ),
                )
            } else {
                (
                    tr!("아직 개발 글이 없습니다", "No posts yet"),
                    tr!(
                        "새 글이 올라오면 여기에 표시됩니다",
                        "New posts will appear here."
                    ),
                )
            };
            return self.empty_view(
                r(x, tools, width, a.bottom() - tools - 12.),
                READER,
                title,
                hint,
                t,
            );
        }
        let ids = self.dev_posts();
        self.note_tools(r(x, tools, width, 38.), t);
        let top = tools + 46.;
        if self.notes.choosing {
            return self.note_choices(r(x, top, width, a.bottom() - top - 12.), t);
        }
        let available = a.bottom() - top - 12.;
        let min_h = if narrow { 83. } else { 98. };
        let paging = available < ids.len() as f32 * min_h;
        let height = available - if paging { 44. } else { 0. };
        let count = ((height / min_h) as usize).max(1);
        let pages = ids.len().div_ceil(count).max(1);
        self.notes.page = self.notes.page.min(pages - 1);
        let page = self.notes.page;
        let row = (height / (ids.len().min(count).max(1) as f32)).min(128.);
        if ids.is_empty() {
            self.canvas.center(
                r(x, top, width, height),
                if !self.notes.query.is_empty() || self.notes.topic.is_some() {
                    tr!("조건에 맞는 글이 없습니다", "No matching posts")
                } else if self.notes.saved {
                    tr!("책갈피에 추가한 개발 글이 없습니다", "No bookmarked posts")
                } else {
                    tr!("아직 개발 글이 없습니다", "No posts yet")
                },
                14.,
                t.muted,
                false,
            );
        }
        for (j, &i) in ids.iter().skip(page * count).take(count).enumerate() {
            let area = r(x - 8., top + j as f32 * row, width + 16., row);
            let op = Op::Note(i);
            if self.hot(op) {
                self.canvas.panel(area, 14., t.hover);
            } else if j > 0 {
                self.canvas.panel(r(x, area.y, width, 1.), 0., t.line);
            }
            let mid = area.y + row * 0.5;
            let post = &self.posts[i];
            let side = if narrow || row < 72. { 48. } else { 68. };
            let c = &mut self.canvas;
            let cover = r(x, mid - side / 2., side, side);
            if let Some(image) = post.thumbnail() {
                widgets::cover(c, image, cover, side * 0.16);
            } else {
                let (symbol, light, deep) = match post.tag.as_str() {
                    "GPU" => ("GPU", 0x558ef9, 0x2647aa),
                    "Wasm" => ("W", 0x9c85fa, 0x5835b0),
                    "제작기" => ("UI", 0x39bdb6, 0x126679),
                    _ => ("</>", 0x425777, 0x14243b),
                };
                c.enamel(cover, side * ICON_CURVE, light, deep);
                c.center(
                    cover,
                    post.part_label().as_deref().unwrap_or(symbol),
                    side * 0.31,
                    WHITE,
                    true,
                );
            }
            let left = x + side + if narrow { 13. } else { 21. };
            let w = x + width - left - 22.;
            let detail = !narrow && row >= 96.;
            let ty = mid - if detail { 38. } else { 26. };
            c.title_line(r(left, ty, w, 21.), &post.meta, 12., t.accent, true);
            c.title_line(
                r(left, ty + 21., w, 30.),
                &post.title,
                if narrow { 16. } else { 20. },
                t.ink,
                true,
            );
            if detail
                && let Some(p) = post
                    .blocks
                    .iter()
                    .find(|b| matches!(b.style, Style::Paragraph))
            {
                c.title_line(r(left, ty + 54., w, 24.), &p.text, 14., t.muted, false);
            }
            if self.marks[i] {
                icons::ribbon(c, x + width - 7., mid, 18., t.accent);
            } else {
                c.line(
                    &[
                        (x + width - 10., mid - 5.),
                        (x + width - 5., mid),
                        (x + width - 10., mid + 5.),
                    ],
                    1.6,
                    t.muted,
                );
            }
            self.add(Some(READER), area, op, tr!("개발 글", "Post"));
        }
        self.note_pager(r(x, a.bottom() - 53., width, 40.), page, pages, t);
    }
    pub(super) fn note_pager(&mut self, a: Rect, page: usize, pages: usize, t: Theme) {
        if pages > 1 {
            let (x, y, width) = (a.x, a.y, a.w);
            self.canvas.center(
                r(x, y, width, 40.),
                &format!("{}  /  {pages}", page + 1),
                13.,
                t.muted,
                true,
            );
            for (next, left, label) in [
                (page.wrapping_sub(1), x, tr!("이전 목록", "Previous page")),
                (page + 1, x + width - 84., tr!("다음 목록", "Next page")),
            ] {
                if next >= pages {
                    continue;
                }
                let b = r(left, y, 84., 40.);
                let op = Op::NotePage(next);
                if self.hot(op) {
                    self.canvas.panel(b, 12., t.hover);
                }
                self.canvas.center(b, label, 13., t.accent, true);
                self.add(Some(READER), b, op, label);
            }
        }
    }
}

impl Desktop {
    fn note_tools(&mut self, a: Rect, t: Theme) {
        let w = (a.w * 0.4).min(164.);
        let topic = r(a.x, a.y, w, a.h);
        self.control_surface(topic, Op::Topics, Tone::toggle(self.notes.choosing), t);
        let name = self
            .notes
            .topic
            .map_or(tr!("모든 주제", "All topics"), |i| {
                self.posts[i].tag.as_str()
            });
        self.canvas
            .title_line(r(a.x + 11., a.y, w - 34., a.h), name, 13., t.ink, true);
        let x = topic.right() - 16.;
        let y = a.y + a.h / 2.;
        self.canvas.line(
            &[(x - 4., y - 2.), (x, y + 2.), (x + 4., y - 2.)],
            1.5,
            t.muted,
        );
        self.add(
            Some(READER),
            topic,
            Op::Topics,
            tr!("주제 선택", "Choose topic"),
        );
        let field = r(topic.right() + 9., a.y, a.w - w - 9., a.h);
        let editing = self.note_input();
        self.canvas.field_face(field, editing, t);
        let x = field.x + 17.;
        self.magnifier(x, y, t.muted);
        let empty = self.notes.query.is_empty();
        let label = if editing {
            format!("{}▏", self.notes.query)
        } else if empty {
            tr!("글 검색", "Search").into()
        } else {
            self.notes.query.clone()
        };
        self.canvas.title_line(
            r(x + 15., a.y, field.w - 66., a.h),
            &label,
            14.,
            if empty && !editing { t.muted } else { t.ink },
            false,
        );
        self.add(
            Some(READER),
            field,
            Op::NoteSearch,
            tr!("개발 글 검색", "Search posts"),
        );
        if !empty {
            let x = field.right() - 18.;
            self.canvas.circle(x, y, 9., t.muted);
            for d in [-3., 3.] {
                self.canvas
                    .line(&[(x - 3., y - d), (x + 3., y + d)], 1.5, t.bg);
            }
            self.add(
                Some(READER),
                r(x - 17., a.y, 34., a.h),
                Op::ClearSearch,
                tr!("검색어 지우기", "Clear search"),
            );
        }
    }
    pub(super) fn note_choices(&mut self, a: Rect, t: Theme) {
        let mut items = Vec::new();
        if self.notes.index {
            let mut tags = std::collections::BTreeMap::new();
            let mut total = 0;
            for (i, p) in self.posts.iter().enumerate().filter(|(_, p)| p.dev) {
                total += 1;
                if !p.tag.is_empty() {
                    tags.entry(p.tag.clone()).or_insert((i, 0)).1 += 1;
                }
            }
            items.push((
                Op::Topic(None),
                tr!("모든 주제", "All topics").to_string(),
                total.to_string(),
                self.notes.topic.is_none(),
            ));
            for (name, (id, n)) in tags {
                items.push((
                    Op::Topic(Some(id)),
                    name,
                    n.to_string(),
                    self.notes.topic == Some(id),
                ));
            }
        } else {
            let active = self.notes.highlight.or_else(|| {
                if self.limit > 0. && self.scroll[self.selected] >= self.limit {
                    return self.notes.headings.last().map(|(idx, _)| *idx);
                }
                self.notes
                    .headings
                    .iter()
                    .rev()
                    .find(|(_, y)| *y <= self.scroll[self.selected] + 1.)
                    .map(|(i, _)| *i)
            });
            items.push((
                Op::Jump(None),
                tr!("처음부터 읽기", "Read from start").to_string(),
                String::new(),
                active.is_none(),
            ));
            for &(idx, _) in &self.notes.headings {
                items.push((
                    Op::Jump(Some(idx)),
                    self.posts[self.selected].blocks[idx].text.clone(),
                    String::new(),
                    active == Some(idx),
                ));
            }
        }
        if !self.notes.index
            && let Some(k) = self.series.find(self.selected)
        {
            let book = &self.series.books[k];
            items.push((
                Op::Series(Some(k)),
                format!("{}  ›", book.name),
                String::new(),
                false,
            ));
            for (n, &i) in book.ids.iter().enumerate() {
                items.push((
                    Op::Chapter(i),
                    format!("{:02}   {}", n + 1, self.posts[i].title),
                    String::new(),
                    i == self.selected,
                ));
            }
        }
        let per = if items.len() as f32 * 42. <= a.h {
            items.len()
        } else {
            (((a.h - 40.) / 42.) as usize).max(1)
        };
        let pages = items.len().div_ceil(per);
        if !self.notes.index {
            let section = items.iter().position(|item| item.3);
            if section != self.notes.current_section {
                self.notes.current_section = section;
                self.notes.choice_page = section.unwrap_or(0) / per;
            }
        }
        self.notes.choice_page = self.notes.choice_page.min(pages - 1);
        let page = self.notes.choice_page;
        let h = ((a.h - if pages > 1 { 40. } else { 0. }) / per as f32).clamp(24., 54.);
        for (j, (op, name, count, active)) in
            items.into_iter().skip(page * per).take(per).enumerate()
        {
            let b = r(a.x, a.y + j as f32 * h, a.w, h - 2.);
            if active || self.hot(op) {
                self.canvas
                    .panel(b, 10., if active { t.selected } else { t.hover });
            }
            if matches!(op, Op::Series(_) | Op::Chapter(_)) {
                let heading = matches!(op, Op::Series(_));
                self.canvas.title_line(
                    b.inset(10.),
                    &name,
                    13.,
                    if heading || active { t.accent } else { t.ink },
                    heading || active,
                );
                self.add(Some(READER), b, op, tr!("시리즈", "Series"));
                continue;
            }
            if self.notes.index {
                self.canvas.title_line(
                    r(b.x + 14., b.y, b.w - 66., b.h),
                    &name,
                    15.,
                    t.ink,
                    active,
                );
                self.canvas.center(
                    r(b.right() - 49., b.y, 46., b.h),
                    &count,
                    13.,
                    t.muted,
                    false,
                );
            } else {
                self.canvas.title_line(
                    r(b.x + 11., b.y, b.w - 54., b.h),
                    &name,
                    13.,
                    if active { t.accent } else { t.ink },
                    active,
                );
            }
            self.add(
                Some(READER),
                if self.notes.index {
                    b
                } else {
                    r(b.x, b.y, b.w - 38., b.h)
                },
                op,
                if self.notes.index {
                    tr!("모든 주제", "All topics")
                } else {
                    tr!("처음부터 읽기", "Read from start")
                },
            );
            if !self.notes.index {
                let area = r(b.right() - 38., b.y, 38., b.h);
                let (action, title, symbol) = if let Op::Jump(Some(i)) = op {
                    (
                        Op::Section(i),
                        tr!("절 링크 복사", "Copy section link"),
                        "#",
                    )
                } else {
                    (
                        Op::PlainArticle,
                        tr!("일반 읽기 페이지", "Reader page"),
                        "↗",
                    )
                };
                if self.hot(action) {
                    self.canvas.panel(area.inset(2.), 9., t.hover);
                }
                self.canvas.center(area, symbol, 15., t.accent, true);
                self.add(Some(READER), area, action, title);
            }
        }
        if pages > 1 {
            for (p, x, name) in [
                (page.wrapping_sub(1), a.x, tr!("이전 항목", "Previous item")),
                (page + 1, a.right() - 84., tr!("다음 항목", "Next item")),
            ] {
                if p >= pages {
                    continue;
                }
                let b = r(x, a.bottom() - 40., 84., 40.);
                self.canvas.center(b, name, 13., t.accent, true);
                self.add(Some(READER), b, Op::Choices(p), name);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dev_index_and_file_reader_share_documents() {
        let mut data = Vec::new();
        for entry in [
            "posts/a.md",
            "---\nsection: dev\n---\n# A",
            "posts/b.md",
            "# B",
            "posts/c.md",
            "---\nsection: dev\n---\n# C",
        ] {
            data.extend((entry.len() as u32).to_le_bytes());
            data.extend(entry.as_bytes());
        }
        let mut app = Desktop::new("/dev/", &data, true);
        app.resize(1280., 800., 1.);
        assert_eq!(app.address(), "/dev/");
        assert_eq!(app.dev_posts(), [0, 2]);
        app.pick(0);
        app.dispatch(READER, abi::PIN, 0);
        app.show_notes();
        app.notes.saved = true;
        assert_eq!(app.dev_posts(), [0]);
        app.pick(0);
        app.cycle(1);
        assert_eq!(app.address(), "/posts/c/");
        app.cycle(1);
        assert_eq!(app.address(), "/posts/a/");
        app.navigate("/dev/");
        assert!(app.notes.index);
        app.dispatch(FILES, abi::OPEN, 1);
        assert_eq!(app.address(), "/posts/b/");
    }

    #[test]
    fn topics_search_and_saved_intersect() {
        let mut data = Vec::new();
        for entry in [
            "a.md",
            "---\nsection: dev\ntag: Rust\n---\n# A\n\n한글 검색\n\n~~~\nfn Render() {}\n~~~",
            "b.md",
            "---\nsection: dev\ntag: GPU\n---\n# B\n\n한글 검색",
        ] {
            data.extend((entry.len() as u32).to_le_bytes());
            data.extend(entry.as_bytes());
        }
        let mut app = Desktop::new("/dev/", &data, true);
        app.notes.query = "한글".into();
        assert_eq!(app.dev_posts(), [0, 1]);
        app.notes.topic = Some(0);
        assert_eq!(app.dev_posts(), [0]);
        app.notes.query = "renDER".into();
        assert_eq!(app.dev_posts(), [0]);
        app.notes.saved = true;
        assert!(app.dev_posts().is_empty());
        app.marks[0] = true;
        assert_eq!(app.dev_posts(), [0]);
    }

    #[test]
    fn outline_uses_layout_offsets_and_returns_to_top() {
        let mut data = Vec::new();
        for entry in [
            "a.md",
            "---\nsection: dev\n---\n# Title\n\nIntro\n\n## First\n\nBody\n\n### Second\n\nMore\n\nEnd",
        ] {
            data.extend((entry.len() as u32).to_le_bytes());
            data.extend(entry.as_bytes());
        }
        let mut app = Desktop::new("/a/", &data, true);
        app.resize(390., 480., 1.);
        app.frame(10.);
        app.frame(26.);
        assert_eq!(app.notes.headings.len(), 2);
        let (idx, y) = app.notes.headings[1];
        let choose = |app: &mut Desktop, op| {
            app.run(Hit {
                win: Some(READER),
                op,
                area: Rect::default(),
                name: "",
            })
        };
        choose(&mut app, Op::Section(idx));
        let url = app.take_share();
        assert_eq!(url, "/a/#section-2");
        app.visit_section("#section-2");
        assert_eq!(app.notes.highlight, Some(idx));
        choose(&mut app, Op::Outline);
        choose(&mut app, Op::Jump(Some(idx)));
        assert!(!app.notes.choosing);
        assert!(app.scroll[0] > 0.);
        assert_eq!(app.scroll[0], y.min(app.limit));
        choose(&mut app, Op::Jump(None));
        assert_eq!(app.scroll[0], 0.);
        assert!(app.controls.iter().any(|h| h.op == Op::Outline));
        app.resize(768., 1024., 1.);
        app.frame(35.);
        assert!(app.controls.iter().any(|h| h.op == Op::Outline));
        assert!(!app.controls.iter().any(|h| h.op == Op::Jump(Some(idx))));
        app.resize(1440., 900., 1.);
        app.wm.maximize(READER);
        app.frame(50.);
        assert!(app.controls.iter().any(|h| h.op == Op::Jump(Some(idx))));
        assert!(!app.controls.iter().any(|h| h.op == Op::Outline));
    }
}
