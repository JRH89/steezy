use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PaneId(pub u64);

#[derive(Debug, Clone)]
pub struct Tab {
    #[allow(dead_code)]
    pub id: u64,
    pub title: String,
    pub split_tree: SplitNode,
    pub focused_pane: PaneId,
    pub zoomed_pane: Option<PaneId>,
    pub has_activity: bool,
    /// Renamed by the user: terminal title changes no longer rename it.
    pub named: bool,
    /// The Hive space it was opened in (for tabs with no Hive session).
    pub space: Option<u64>,
}

impl Tab {
    pub fn new(id: u64, root_pane: PaneId) -> Self {
        Self {
            id,
            title: format!("tab-{id}"),
            split_tree: SplitNode::Leaf(root_pane),
            focused_pane: root_pane,
            zoomed_pane: None,
            has_activity: false,
            named: false,
            space: None,
        }
    }

    pub fn layouts(&self, area: Rect, gap: f32) -> Vec<(PaneId, Rect)> {
        if let Some(z) = self.zoomed_pane {
            return vec![(z, area)];
        }
        let mut out = Vec::new();
        self.split_tree.collect_layouts(area, gap, &mut out);
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusDir {
    Left,
    Right,
    Up,
    Down,
}

/// Find the closest pane in `dir` relative to `current` from `layouts`.
pub fn find_neighbor_pane(layouts: &[(PaneId, Rect)], current: PaneId, dir: FocusDir) -> Option<PaneId> {
    let cur_rect = layouts.iter().find(|(id, _)| *id == current)?.1;
    let cx = cur_rect.x + cur_rect.w * 0.5;
    let cy = cur_rect.y + cur_rect.h * 0.5;

    let mut best: Option<(f32, PaneId)> = None;
    for &(id, r) in layouts {
        if id == current {
            continue;
        }
        let nx = r.x + r.w * 0.5;
        let ny = r.y + r.h * 0.5;
        let dx = nx - cx;
        let dy = ny - cy;
        let valid = match dir {
            FocusDir::Left => dx < -1.0,
            FocusDir::Right => dx > 1.0,
            FocusDir::Up => dy < -1.0,
            FocusDir::Down => dy > 1.0,
        };
        if !valid {
            continue;
        }
        let dist = dx * dx + dy * dy;
        if best.is_none_or(|(b, _)| dist < b) {
            best = Some((dist, id));
        }
    }
    best.map(|(_, id)| id)
}

impl fmt::Display for PaneId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "pane-{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDir {
    /// Left | Right
    Horizontal,
    /// Top / Bottom
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

/// Binary split tree for native terminal panes.
#[derive(Debug, Clone)]
pub enum SplitNode {
    Leaf(PaneId),
    Split {
        dir: SplitDir,
        ratio: f32,
        first: Box<SplitNode>,
        second: Box<SplitNode>,
    },
}

impl SplitNode {
    pub fn collect_layouts(&self, area: Rect, gap: f32, out: &mut Vec<(PaneId, Rect)>) {
        match self {
            SplitNode::Leaf(id) => out.push((*id, area)),
            SplitNode::Split {
                dir,
                ratio,
                first,
                second,
            } => {
                let ratio = ratio.clamp(0.15, 0.85);
                match dir {
                    SplitDir::Horizontal => {
                        let avail = (area.w - gap).max(1.0);
                        let w1 = (avail * ratio).floor();
                        let w2 = (avail - w1).max(1.0);
                        first.collect_layouts(
                            Rect {
                                x: area.x,
                                y: area.y,
                                w: w1,
                                h: area.h,
                            },
                            gap,
                            out,
                        );
                        second.collect_layouts(
                            Rect {
                                x: area.x + w1 + gap,
                                y: area.y,
                                w: w2,
                                h: area.h,
                            },
                            gap,
                            out,
                        );
                    }
                    SplitDir::Vertical => {
                        let avail = (area.h - gap).max(1.0);
                        let h1 = (avail * ratio).floor();
                        let h2 = (avail - h1).max(1.0);
                        first.collect_layouts(
                            Rect {
                                x: area.x,
                                y: area.y,
                                w: area.w,
                                h: h1,
                            },
                            gap,
                            out,
                        );
                        second.collect_layouts(
                            Rect {
                                x: area.x,
                                y: area.y + h1 + gap,
                                w: area.w,
                                h: h2,
                            },
                            gap,
                            out,
                        );
                    }
                }
            }
        }
    }

    pub fn split_pane(&mut self, target: PaneId, new_id: PaneId, dir: SplitDir) -> bool {
        match self {
            SplitNode::Leaf(id) if *id == target => {
                *self = SplitNode::Split {
                    dir,
                    ratio: 0.5,
                    first: Box::new(SplitNode::Leaf(*id)),
                    second: Box::new(SplitNode::Leaf(new_id)),
                };
                true
            }
            SplitNode::Leaf(_) => false,
            SplitNode::Split { first, second, .. } => {
                first.split_pane(target, new_id, dir) || second.split_pane(target, new_id, dir)
            }
        }
    }

    /// Removes `target` from the tree, collapsing its parent split.
    /// Returns `Err(())` if `target` is the root leaf itself.
    pub fn remove_pane(self, target: PaneId) -> Result<Self, ()> {
        match self {
            SplitNode::Leaf(id) if id == target => Err(()),
            SplitNode::Leaf(id) => Ok(SplitNode::Leaf(id)),
            SplitNode::Split {
                dir,
                ratio,
                first,
                second,
            } => {
                if let SplitNode::Leaf(id) = *first {
                    if id == target {
                        return Ok(*second);
                    }
                }
                if let SplitNode::Leaf(id) = *second {
                    if id == target {
                        return Ok(*first);
                    }
                }
                let first = first.remove_pane(target).unwrap_or_else(|_| unreachable!());
                let second = second.remove_pane(target).unwrap_or_else(|_| unreachable!());
                Ok(SplitNode::Split {
                    dir,
                    ratio,
                    first: Box::new(first),
                    second: Box::new(second),
                })
            }
        }
    }

    pub fn pane_ids(&self, out: &mut Vec<PaneId>) {
        match self {
            SplitNode::Leaf(id) => out.push(*id),
            SplitNode::Split { first, second, .. } => {
                first.pane_ids(out);
                second.pane_ids(out);
            }
        }
    }

    /// Hit-test split dividers within `tolerance` pixels and return the matching split path.
    pub fn hit_test_divider(
        &self,
        area: Rect,
        gap: f32,
        px: f32,
        py: f32,
        tolerance: f32,
    ) -> Option<(Vec<bool>, SplitDir, Rect)> {
        match self {
            SplitNode::Leaf(_) => None,
            SplitNode::Split {
                dir,
                ratio,
                first,
                second,
            } => {
                let ratio = ratio.clamp(0.15, 0.85);
                match dir {
                    SplitDir::Horizontal => {
                        let avail = (area.w - gap).max(1.0);
                        let w1 = (avail * ratio).floor();
                        let div_x = area.x + w1;
                        if px >= div_x - tolerance
                            && px <= div_x + gap + tolerance
                            && py >= area.y
                            && py <= area.y + area.h
                        {
                            return Some((Vec::new(), *dir, area));
                        }
                        let r1 = Rect {
                            x: area.x,
                            y: area.y,
                            w: w1,
                            h: area.h,
                        };
                        let r2 = Rect {
                            x: area.x + w1 + gap,
                            y: area.y,
                            w: (avail - w1).max(1.0),
                            h: area.h,
                        };
                        if let Some((mut path, d, r)) =
                            first.hit_test_divider(r1, gap, px, py, tolerance)
                        {
                            path.insert(0, false);
                            return Some((path, d, r));
                        }
                        if let Some((mut path, d, r)) =
                            second.hit_test_divider(r2, gap, px, py, tolerance)
                        {
                            path.insert(0, true);
                            return Some((path, d, r));
                        }
                        None
                    }
                    SplitDir::Vertical => {
                        let avail = (area.h - gap).max(1.0);
                        let h1 = (avail * ratio).floor();
                        let div_y = area.y + h1;
                        if py >= div_y - tolerance
                            && py <= div_y + gap + tolerance
                            && px >= area.x
                            && px <= area.x + area.w
                        {
                            return Some((Vec::new(), *dir, area));
                        }
                        let r1 = Rect {
                            x: area.x,
                            y: area.y,
                            w: area.w,
                            h: h1,
                        };
                        let r2 = Rect {
                            x: area.x,
                            y: area.y + h1 + gap,
                            w: area.w,
                            h: (avail - h1).max(1.0),
                        };
                        if let Some((mut path, d, r)) =
                            first.hit_test_divider(r1, gap, px, py, tolerance)
                        {
                            path.insert(0, false);
                            return Some((path, d, r));
                        }
                        if let Some((mut path, d, r)) =
                            second.hit_test_divider(r2, gap, px, py, tolerance)
                        {
                            path.insert(0, true);
                            return Some((path, d, r));
                        }
                        None
                    }
                }
            }
        }
    }

    pub fn equalize(&mut self) {
        if let SplitNode::Split {
            ratio,
            first,
            second,
            ..
        } = self
        {
            *ratio = 0.5;
            first.equalize();
            second.equalize();
        }
    }

    pub fn swap_panes(&mut self, a: PaneId, b: PaneId) {
        if a == b {
            return;
        }
        match self {
            SplitNode::Leaf(id) => {
                if *id == a {
                    *id = b;
                } else if *id == b {
                    *id = a;
                }
            }
            SplitNode::Split { first, second, .. } => {
                first.swap_panes(a, b);
                second.swap_panes(a, b);
            }
        }
    }

    pub fn set_ratio_at_path(&mut self, path: &[bool], new_ratio: f32) {
        if let SplitNode::Split {
            ratio,
            first,
            second,
            ..
        } = self
        {
            if let Some((&go_second, rest)) = path.split_first() {
                if go_second {
                    second.set_ratio_at_path(rest, new_ratio);
                } else {
                    first.set_ratio_at_path(rest, new_ratio);
                }
            } else {
                *ratio = new_ratio.clamp(0.15, 0.85);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_and_remove_panes() {
        let mut root = SplitNode::Leaf(PaneId(1));
        assert!(root.split_pane(PaneId(1), PaneId(2), SplitDir::Horizontal));
        assert!(root.split_pane(PaneId(2), PaneId(3), SplitDir::Vertical));

        let mut layouts = Vec::new();
        root.collect_layouts(
            Rect {
                x: 0.0,
                y: 0.0,
                w: 1000.0,
                h: 800.0,
            },
            4.0,
            &mut layouts,
        );
        assert_eq!(layouts.len(), 3);
        assert_eq!(layouts[0].0, PaneId(1));
        assert_eq!(layouts[1].0, PaneId(2));
        assert_eq!(layouts[2].0, PaneId(3));

        root = root.remove_pane(PaneId(2)).unwrap();
        let mut ids = Vec::new();
        root.pane_ids(&mut ids);
        assert_eq!(ids, vec![PaneId(1), PaneId(3)]);
    }

    #[test]
    fn divider_hit_test_and_ratio_update() {
        let mut root = SplitNode::Leaf(PaneId(1));
        root.split_pane(PaneId(1), PaneId(2), SplitDir::Horizontal);
        let area = Rect {
            x: 0.0,
            y: 30.0,
            w: 1000.0,
            h: 700.0,
        };
        let hit = root.hit_test_divider(area, 4.0, 499.0, 200.0, 5.0);
        assert!(hit.is_some());
        let (path, dir, _) = hit.unwrap();
        assert_eq!(dir, SplitDir::Horizontal);
        root.set_ratio_at_path(&path, 0.7);
        let mut layouts = Vec::new();
        root.collect_layouts(area, 4.0, &mut layouts);
        assert!(layouts[0].1.w > 650.0);
    }

    #[test]
    fn directional_focus_picks_neighbor_pane() {
        let mut root = SplitNode::Leaf(PaneId(1));
        root.split_pane(PaneId(1), PaneId(2), SplitDir::Horizontal);
        let mut layouts = Vec::new();
        root.collect_layouts(
            Rect {
                x: 0.0,
                y: 0.0,
                w: 1000.0,
                h: 600.0,
            },
            4.0,
            &mut layouts,
        );
        assert_eq!(find_neighbor_pane(&layouts, PaneId(1), FocusDir::Right), Some(PaneId(2)));
        assert_eq!(find_neighbor_pane(&layouts, PaneId(2), FocusDir::Left), Some(PaneId(1)));
    }

    #[test]
    fn equalize_resets_ratios_and_swap_exchanges_leaves() {
        let mut root = SplitNode::Leaf(PaneId(1));
        root.split_pane(PaneId(1), PaneId(2), SplitDir::Horizontal);
        root.set_ratio_at_path(&[], 0.8);
        root.equalize();
        let mut layouts = Vec::new();
        root.collect_layouts(
            Rect {
                x: 0.0,
                y: 0.0,
                w: 1004.0,
                h: 600.0,
            },
            4.0,
            &mut layouts,
        );
        assert!((layouts[0].1.w - 500.0).abs() < 2.0);
        root.swap_panes(PaneId(1), PaneId(2));
        let mut ids = Vec::new();
        root.pane_ids(&mut ids);
        assert_eq!(ids, vec![PaneId(2), PaneId(1)]);
    }
}
