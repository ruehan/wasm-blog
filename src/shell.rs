use super::*;
use design::*;

impl Desktop {
    pub(super) fn magnifier(&mut self, x: f32, y: f32, ink: u32) {
        let path: Vec<_> = (0..=24)
            .map(|i| {
                let angle = i as f32 * std::f32::consts::TAU / 24.;
                (x - 1.5 + 6. * angle.cos(), y - 1.5 + 6. * angle.sin())
            })
            .collect();
        self.canvas.line(&path, GLYPH_STROKE, ink);
        self.canvas
            .line(&[(x + 3., y + 3.), (x + 7., y + 7.)], GLYPH_STROKE, ink);
    }
    pub(super) fn shell(&mut self, t: Theme) {
        let (w, h) = (self.wm.w, self.wm.h);
        if self.menu != 0 {
            self.hits.clear();
            self.add(None, r(0., 0., w, h), Op::None, "");
        }
        let open = self.menu == 5;
        if self.motion.panel > 0. && (open || self.menu == 0) {
            self.dashboard_surface(t, open);
        }
        let bounds = if (self.menu == 0 || open) && self.focus.is_none() && !self.preview_visible()
        {
            r(0., h - 112., w, 112.)
        } else {
            r(0., 0., w, h)
        };
        self.gpu_layer(N + 3, bounds);
        if self.menu == overview::MENU {
            self.draw_overview(t);
            self.dock(t);
            return;
        }
        self.dock(t);
        if self.menu == explorer::INFO {
            self.file_info(t);
            return;
        }
        match self.motion.popup {
            notifications::MENU => self.notification_panel(t),
            1 => self.launcher(t),
            2 => self.quick_panel(t),
            3 => {
                let (x, y) = (self.context.0.min(w - 245.), self.context.1.min(h - 422.));
                self.popup_surface(r(x, y, 235., 414.), t, Self::paint_context);
            }
            4 => self.popup_surface(
                r((w - 286.) / 2., (h - 284.) / 2., 286., 284.),
                t,
                Self::paint_calendar,
            ),
            _ => {}
        }
    }
    fn paint_calendar(&mut self, a: Rect, t: Theme) {
        self.frosted(a, CARD_RADIUS, t);
        let (year, month, day, weekday) = self.calendar;
        self.canvas.center(
            r(a.x, a.y + 7., a.w, 43.),
            &tr_fmt!("{year}년 {month}월", "{year} / {month}"),
            17.,
            t.ink,
            true,
        );
        let start = (weekday + 7 - (day as usize - 1) % 7) % 7;
        for (i, name) in [
            tr!("일", "Su"),
            tr!("월", "Mo"),
            tr!("화", "Tu"),
            tr!("수", "We"),
            tr!("목", "Th"),
            tr!("금", "Fr"),
            tr!("토", "Sa"),
        ]
        .iter()
        .enumerate()
        {
            self.canvas.center(
                r(a.x + 17. + 36. * i as f32, a.y + 51., 36., 22.),
                name,
                12.,
                t.muted,
                true,
            );
        }
        for d in 1..=crate::widgets::days(year, month) {
            let pos = start + d as usize - 1;
            let b = r(
                a.x + 17. + (pos % 7) as f32 * 36.,
                a.y + 77. + (pos / 7) as f32 * 32.,
                36.,
                32.,
            );
            if d == day as i32 {
                self.canvas.circle(b.x + 18., b.y + 16., 14., 0x7657f2);
            }
            self.canvas.center(
                b,
                &d.to_string(),
                13.,
                if d == day as i32 { WHITE } else { t.ink },
                true,
            );
        }
    }
    fn paint_context(&mut self, panel: Rect, t: Theme) {
        let (x, y) = (panel.x, panel.y);
        let entries = [
            (
                Op::Widget(desk::Action::Edit),
                tr!("바탕화면 위젯 편집", "Edit widgets"),
            ),
            (
                Op::Widget(desk::Action::Visibility),
                self.desk.visibility_label(),
            ),
            (Op::Documents, tr!("문서 폴더 열기", "Open Documents")),
            (Op::Launch(TERM), tr!("터미널 열기", "Open Terminal")),
            (
                Op::Shortcuts,
                tr!("바탕화면 아이콘 전환", "Toggle desktop icons"),
            ),
            (Op::Align, tr!("아이콘 정렬", "Sort icons")),
            (Op::Reset, tr!("창 정돈", "Arrange windows")),
            (Op::Lock, tr!("화면 잠금", "Lock screen")),
            (Op::Wallpaper, tr!("배경화면 변경", "Change wallpaper")),
            (Op::Launch(PREFS), tr!("시스템 설정", "Settings")),
        ];
        self.frosted(panel, CARD_RADIUS, t);
        for (idx, (op, title)) in entries.into_iter().enumerate() {
            let a = r(x + 8., y + 7. + idx as f32 * 40., 219., 39.);
            if self.hot(op) {
                self.canvas.alpha(a, 9., t.ink, 20);
            }
            self.canvas
                .text(r(a.x + 12., a.y, 159., a.h), title, 14., t.ink, true);

            self.add(None, a, op, title);
        }
    }
}
