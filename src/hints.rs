//! Show a control's action and its currently available keyboard equivalent.
use super::*;
use design::WHITE;
use explorer::Action as File;

#[derive(Clone, Copy)]
pub(super) struct Hint {
    pub(super) hit: Hit,
    pub(super) touch: bool,
}

pub(super) fn app_key(app: usize) -> &'static str {
    const KEYS: [&str; STUDIO] = [
        "Alt+1", "Alt+2", "Alt+3", "Alt+4", "Alt+5", "Alt+6", "Alt+7", "Alt+8", "Alt+9", "Alt+0",
    ];
    KEYS.get(app).copied().unwrap_or("")
}

impl Desktop {
    fn binding(&self, h: Hit) -> &'static str {
        if self.lock.active || matches!(self.menu, desk::EDIT | explorer::INFO) {
            return "";
        }
        let active = h.win == Some(self.wm.front) && self.menu == 0;
        match h.op {
            Op::Dock(i) if self.wm.front == i && self.wm.open(i) => "Alt+M",
            Op::Welcome(None) => "Escape",
            Op::Dock(i) | Op::Launch(i) | Op::Welcome(Some(i)) => app_key(i),
            Op::Menu(2) => "Alt+Q",
            Op::Lock => "Alt+L",
            Op::Tile => "Alt+T",
            Op::Desktop => "Alt+D",
            Op::Overview(overview::Action::Toggle) => "Alt+W",
            Op::Widget(desk::Action::Edit) => "Alt+E",
            Op::Search => "Control+K",
            Op::CycleWindow(true) => "Alt+]",
            Op::CycleWindow(false) => "Alt+[",
            Op::Min if active => "Alt+M",
            Op::Max if active && !self.wm.mobile => "Alt+Enter",
            Op::Monocle if active => "Alt+Z",
            Op::Reading(reading::Action::Focus) if active => "F",
            Op::Viewer(a) if active && self.gallery.draft.is_none() => match a {
                viewer::Action::Full => "F",
                viewer::Action::Play => "Space",
                viewer::Action::Zoom(0) => "0",
                viewer::Action::Zoom(-1) => "-",
                viewer::Action::Zoom(_) => "=",
                _ => "",
            },
            Op::Slide(d) if active && self.gallery.draft.is_none() => {
                if d < 0 {
                    "ArrowLeft"
                } else {
                    "ArrowRight"
                }
            }
            _ => "",
        }
    }

    pub(super) fn hintable(&self, h: Hit) -> bool {
        if matches!(h.op, Op::Welcome(_))
            || self.lock.active
            || self.preview_visible()
            || h.name.is_empty()
        {
            return false;
        }
        matches!(
            h.op,
            Op::Menu(5)
                | Op::Calendar
                | Op::Inbox
                | Op::Share(_)
                | Op::Close
                | Op::Max
                | Op::Min
                | Op::Pin(_)
                | Op::Save(_)
                | Op::NoteSearch
                | Op::Outline
                | Op::Player(player::Action::Toggle)
                | Op::File(
                    _,
                    File::Info(_)
                        | File::Back
                        | File::Forward
                        | File::Up
                        | File::Split
                        | File::Clear
                )
                | Op::Board(dashboard::Action::Pause | dashboard::Action::Slide(_))
        ) || (matches!(h.op, Op::File(_, File::Search))
            && h.name == tr!("검색 시작", "Start search"))
            || !self.binding(h).is_empty()
    }
    pub(super) fn hold_hint(&mut self, x: f32, y: f32) -> bool {
        let Some(hit) = self.at(x, y).filter(|&h| self.hintable(h)) else {
            return false;
        };
        // Keep the desktop's existing long press for widget editing.
        if self.menu == 0 && hit.win.is_none() && y < self.wm.h - 72. {
            return false;
        }
        self.pointer(3, x, y);
        self.hint = Some(Hint { hit, touch: true });
        self.invalidate();
        true
    }
    pub(super) fn clear_hint(&mut self) {
        if self.hint.take().is_some() {
            self.invalidate();
        }
    }
    pub(super) fn hint_move(&mut self, hit: Option<Hit>) {
        if self
            .hint
            .is_some_and(|hint| !hit.is_some_and(|h| hint.matches(h)))
        {
            self.clear_hint();
        }
    }
    pub(super) fn draw_hint(&mut self) {
        let Some(hint) = self.hint else {
            return;
        };
        let Some(i) = self
            .controls
            .iter()
            .position(|&h| hint.matches(h) && self.hintable(h))
        else {
            self.hint = None;
            return;
        };
        let hit = self.controls[i];
        let label = match hit.op {
            Op::Dock(id) if self.wm.front == id && self.wm.open(id) => {
                tr_fmt!("{} 최소화", "Minimize {}", app_names()[id])
            }
            Op::Dock(id) => app_names()[id].to_owned(),
            Op::Save(i) => if self.marks[i] {
                tr!("책갈피 해제", "Remove bookmark")
            } else {
                tr!("책갈피 추가", "Bookmark")
            }
            .into(),
            Op::Menu(2) => tr!("빠른 설정", "Quick settings").into(),
            Op::Max if hit.win.is_some_and(|id| self.wm.windows[id].max) => {
                tr!("창 복원", "Restore window").into()
            }
            _ => self.label(i),
        };
        let key = match self.binding(hit) {
            "Control+K" => "Ctrl+K",
            "ArrowLeft" => "←",
            "ArrowRight" => "→",
            "=" => "+",
            other => other,
        };
        let text_w = label
            .chars()
            .map(|c| if c.is_ascii() { 7.5 } else { 13. })
            .sum::<f32>();
        let key_w = if key.is_empty() {
            0.
        } else {
            (key.len() as f32 * 7. + 16.).max(28.)
        };
        let width = (text_w + key_w + 28.).min(self.wm.w - 16.);
        let a = hit.area;
        let x = (a.x + (a.w - width) / 2.).clamp(8., self.wm.w - width - 8.);
        let gap = if hint.touch { 18. } else { 9. };
        let y = if a.y >= 44. + gap {
            a.y - gap - 36.
        } else {
            a.bottom() + gap
        };
        let b = r(x.round(), y.clamp(8., self.wm.h - 44.).round(), width, 36.);
        self.gpu_layer(N * 2 + 9, b.inset(-12.));
        let c = &mut self.canvas;
        c.alpha(b, 12., 0x102338, 241);
        c.centered_title(
            r(b.x + 8., b.y, b.w - key_w - 16., 36.),
            &label,
            13.,
            WHITE,
            true,
        );
        if key_w > 0. {
            let chip = r(b.right() - key_w - 6., b.y + 6., key_w, 24.);
            c.alpha(chip, 7., WHITE, 40);
            c.center(chip, key, 12., WHITE, true);
        }
    }
}
impl Hint {
    fn matches(&self, h: Hit) -> bool {
        self.hit.op == h.op && self.hit.win == h.win && self.hit.area == h.area
    }
}

#[wasm_bindgen]
impl Desktop {
    pub fn key_hint(&self, index: usize) -> String {
        self.binding(self.controls[index]).into()
    }
    pub fn hover_hint(&mut self, x: f32, y: f32) -> bool {
        if self.pressed.is_some()
            || self.hint.is_some()
            || self.wm.dragging()
            || self.explorer.dragging()
        {
            return false;
        }
        let Some(hit) = self
            .at(x, y)
            .filter(|&h| self.hover == Some(h.op) && self.hintable(h))
        else {
            return false;
        };
        self.hint = Some(Hint { hit, touch: false });
        self.invalidate();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desktop() -> Desktop {
        let mut os = Desktop::new("/", &[], true);
        os.resize(1024., 768., 1.);
        os.menu = 0;
        os.boot = false;
        os.frame(0.);
        os
    }
    fn center(h: Hit) -> (f32, f32) {
        (h.area.x + h.area.w / 2., h.area.y + h.area.h / 2.)
    }

    #[test]
    fn dock_bindings_follow_app_identity_and_state() {
        let mut os = desktop();
        for i in 0..STUDIO {
            let key = app_key(i).strip_prefix("Alt+").unwrap();
            assert!(os.key(key, true));
            assert_eq!(os.wm.front, i);
        }
        os.launch(FILES);
        let file = *os
            .controls
            .iter()
            .find(|h| h.op == Op::Dock(FILES))
            .unwrap();
        assert_eq!(os.binding(file), "Alt+M");
        os.wm.hide(FILES, false);
        assert_eq!(os.binding(file), "Alt+1");
    }
    #[test]
    fn hold_shows_help_without_launching_and_preserves_desktop_gesture() {
        let mut os = desktop();
        let dock = *os
            .controls
            .iter()
            .find(|h| h.op == Op::Dock(GALLERY))
            .unwrap();
        let (x, y) = center(dock);
        os.touch(0, x, y);
        assert!(os.desktop_hold(x, y));
        os.leave();
        os.frame(17.);
        assert!(os.hint.is_some_and(|h| h.touch));
        assert!(!os.wm.open(GALLERY));
        assert!(os.pressed.is_none());
        os.touch(0, 110., 350.);
        assert!(os.hint.is_none());
        assert!(os.desktop_hold(110., 350.));
        assert_eq!(os.menu, desk::EDIT);
    }
    #[test]
    fn only_active_window_displays_window_shortcuts() {
        let mut os = desktop();
        os.launch(FILES);
        os.launch(TERM);
        os.invalidate();
        os.frame(17.);
        let hit = |id| Hit {
            win: Some(id),
            op: Op::Min,
            area: Rect::default(),
            name: "최소화",
        };
        assert_eq!(os.binding(hit(FILES)), "");
        assert_eq!(os.binding(hit(TERM)), "Alt+M");
    }
    #[test]
    fn same_action_in_another_window_cannot_retain_a_tooltip() {
        let mut os = desktop();
        os.launch(FILES);
        os.launch(TERM);
        os.invalidate();
        os.frame(17.);
        let button = |id| {
            center(
                *os.controls
                    .iter()
                    .find(|h| h.win == Some(id) && h.op == Op::Close)
                    .unwrap(),
            )
        };
        let (x, y) = button(FILES);
        let (u, v) = button(TERM);
        os.pointer(1, x, y);
        assert!(os.hover_hint(x, y));
        os.pointer(1, u, v);
        assert!(os.hint.is_none());
        os.leave();
        assert!(!os.hover_hint(u, v));
    }
}
