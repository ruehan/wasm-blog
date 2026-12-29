//! Balanced binary splits. Each gap has its own index between adjacent leaves.
//! The split tree uses launch order, independent of stacking and keyboard focus.
use crate::wm::*;

#[derive(Clone, Copy, Default)]
pub struct Divider {
    pub area: Rect,
    pub vertical: bool,
    pub span: f32,
    pub offset: f32,
}
#[derive(Clone, Default)]
pub struct Layout {
    pub tiles: [Option<Rect>; N],
    pub dividers: [Option<Divider>; N - 1],
}

#[derive(Clone, Copy)]
struct Plan {
    root_vertical: bool,
    flips: usize,
}
// Keep the reader on the long side when two tools share its other side.
fn middle(ids: &[usize]) -> usize {
    if matches!(ids, [FILES, _, READER]) {
        2
    } else {
        ids.len() / 2
    }
}
impl Plan {
    fn vertical(self, depth: usize, gap: usize) -> bool {
        self.root_vertical ^ (depth % 2 == 1) ^ (self.flips & (1 << gap) != 0)
    }
    // Evaluate minimum sizes before dividing. Dragging cannot shrink the
    // descendants of either branch below the usable size of their apps.
    fn minimum(self, ids: &[usize], start: usize, depth: usize) -> (f32, f32) {
        if let [id] = ids {
            return (
                match *id {
                    FILES => 250.,
                    READER => 360.,
                    PROFILE | PROJECTS | STUDIO => 320.,
                    TIMELINE | GARAGE => 300.,
                    _ => 340.,
                },
                min_height(*id),
            );
        }
        let mid = middle(ids);
        let (w, h) = self.minimum(&ids[..mid], start, depth + 1);
        let (u, v) = self.minimum(&ids[mid..], start + mid, depth + 1);
        if self.vertical(depth, start + mid - 1) {
            (w + GAP + u, h.max(v))
        } else {
            (w.max(u), h + GAP + v)
        }
    }
    fn place(
        self,
        ids: &[usize],
        start: usize,
        depth: usize,
        area: Rect,
        ratios: &[f32; N - 1],
        out: &mut Layout,
    ) {
        if let [id] = ids {
            out.tiles[*id] = Some(area);
            return;
        }
        let mid = middle(ids);
        let index = start + mid - 1;
        let (first, second) = ids.split_at(mid);
        let vertical = self.vertical(depth, index);
        let extent = |(w, h)| if vertical { w } else { h };
        let min = extent(self.minimum(first, start, depth + 1));
        let span = extent((area.w, area.h)) - GAP;
        let max = span - extent(self.minimum(second, start + mid, depth + 1));
        let ratio = if ratios[index] > 0. {
            ratios[index]
        } else if vertical && ids == [FILES, READER] {
            0.35
        } else if mid == 2 && ids.len() == 3 {
            0.4
        } else if ids.len() == 3 {
            0.55
        } else {
            0.5
        };
        let offset = (ratio * span).round().clamp(min, max.max(min));
        let part = |at, len| {
            if vertical {
                r(area.x + at, area.y, len, area.h)
            } else {
                r(area.x, area.y + at, area.w, len)
            }
        };
        out.dividers[index] = Some(Divider {
            area: part(offset, GAP),
            vertical,
            span,
            offset,
        });
        self.place(first, start, depth + 1, part(0., offset), ratios, out);
        self.place(
            second,
            start + mid,
            depth + 1,
            part(offset + GAP, span - offset),
            ratios,
            out,
        );
    }
}
pub fn arrange(ids: &[usize], screen: Rect, ratios: &[f32; N - 1]) -> Option<Layout> {
    if ids.len() < 2 {
        return None;
    }
    // Each internal node contributes one horizontal/vertical choice.
    let mut selected = None;
    let mut best = u32::MAX;
    for flips in 0usize..1 << (ids.len() - 1) {
        let plan = Plan {
            root_vertical: screen.w >= screen.h * 0.9,
            flips,
        };
        let cost = flips.count_ones() + 2 * u32::from(flips & (1 << (middle(ids) - 1)) != 0);
        if cost >= best {
            continue;
        }
        let (w, h) = plan.minimum(ids, 0, 0);
        if w <= screen.w && h <= screen.h {
            selected = Some(plan);
            best = cost;
            if cost == 0 {
                break;
            }
        }
    }
    let mut out = Layout::default();
    selected?.place(ids, 0, 0, screen, ratios, &mut out);
    Some(out)
}
