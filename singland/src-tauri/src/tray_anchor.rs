//! Cross-platform tray flyout anchor geometry.
//!
//! Calculates where the tray quick panel opens: beside the tray icon (or
//! beside the Windows hidden-icons overflow flyout), separated by a consistent
//! gap from the taskbar / menu bar, and clamped cleanly inside the display's
//! work area.

/// Hidden-icons overflow container on Windows (`TopLevelWindowForOverflowXamlIsland`
/// or `NotifyIconOverflowWindow`). When the tray icon sits inside it, the panel
/// opens beside the overflow container and avoids stealing foreground focus so
/// the overflow popup stays open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverflowAnchor {
    /// Physical pixel bounds `[left, top, right, bottom]` of the overflow popup.
    pub rect: [i32; 4],
    /// Native `HWND` value as `isize`.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub window: isize,
}

/// Physical pixel geometry of the tray icon and its host display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrayAnchor {
    /// Tray icon rect `[left, top, right, bottom]` in physical pixels.
    pub icon: [i32; 4],
    /// Monitor work area (excluding taskbar / dock / menu bar) in physical pixels.
    pub work: [i32; 4],
    /// Full monitor rect `[left, top, right, bottom]` in physical pixels.
    pub monitor: [i32; 4],
    /// Effective display scale factor (e.g. `1.0`, `1.25`, `1.5`, `2.0`).
    pub scale: f64,
    /// Present on Windows when the tray icon resides in the hidden-icons flyout.
    pub overflow: Option<OverflowAnchor>,
}

/// Edge of the display where the taskbar or menu bar sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskbarEdge {
    Bottom,
    Top,
    Left,
    Right,
}

impl TrayAnchor {
    /// Nearest monitor edge to the anchor target (icon or overflow popup).
    pub fn edge(&self) -> TaskbarEdge {
        let [left, top, right, bottom] = self.monitor;
        let beside = self.beside();
        let cx = (beside[0] + beside[2]) / 2;
        let cy = (beside[1] + beside[3]) / 2;
        [
            (bottom - cy, TaskbarEdge::Bottom),
            (cy - top, TaskbarEdge::Top),
            (cx - left, TaskbarEdge::Left),
            (right - cx, TaskbarEdge::Right),
        ]
        .into_iter()
        .min_by_key(|(dist, _)| *dist)
        .map_or(TaskbarEdge::Bottom, |(_, edge)| edge)
    }

    /// The rect the panel opens adjacent to: the overflow flyout if present,
    /// otherwise the tray icon itself.
    fn beside(&self) -> [i32; 4] {
        self.overflow.map_or(self.icon, |ov| ov.rect)
    }

    /// Maximum physical pixel height that fits wholly inside the work area
    /// with `gap` pixels of breathing room on top and bottom.
    pub fn max_height(&self, gap: i32) -> i32 {
        let [_, top, _, bottom] = self.work;
        (bottom - top - 2 * gap).max(120)
    }

    /// Computes the physical top-left `(x, y)` for a panel of `width × height`
    /// physical pixels, placed `gap` physical pixels off the taskbar/overflow
    /// popup, centered on the icon along the taskbar axis, and clamped within
    /// the monitor work area.
    pub fn place(&self, width: i32, height: i32, gap: i32) -> (i32, i32) {
        let [left, top, right, bottom] = self.work;
        let [b_left, b_top, b_right, b_bottom] = self.beside();
        let center_x = (b_left + b_right) / 2 - width / 2;
        let center_y = (b_top + b_bottom) / 2 - height / 2;

        let (x, y) = match self.edge() {
            TaskbarEdge::Bottom => (center_x, bottom.min(b_top) - gap - height),
            TaskbarEdge::Top => (center_x, top.max(b_bottom) + gap),
            TaskbarEdge::Left => (left.max(b_right) + gap, center_y),
            TaskbarEdge::Right => (right.min(b_left) - gap - width, center_y),
        };

        let clamp = |value: i32, low: i32, high: i32, len: i32| {
            value.min(high - gap - len).max(low + gap)
        };
        (clamp(x, left, right, width), clamp(y, top, bottom, height))
    }
}

#[cfg(test)]
mod tests {
    use super::{OverflowAnchor, TaskbarEdge, TrayAnchor};

    const MONITOR: [i32; 4] = [0, 0, 1920, 1080];

    fn make_anchor(icon: [i32; 4], work: [i32; 4]) -> TrayAnchor {
        TrayAnchor {
            icon,
            work,
            monitor: MONITOR,
            scale: 1.0,
            overflow: None,
        }
    }

    #[test]
    fn places_panel_above_bottom_taskbar_and_clamps_right_edge() {
        let anchor = make_anchor([1700, 1040, 1724, 1072], [0, 0, 1920, 1032]);
        assert_eq!(anchor.edge(), TaskbarEdge::Bottom);
        assert_eq!(anchor.place(340, 440, 12), (1542, 580));

        // Near right edge: clamped 12px inside right border.
        let near_right = make_anchor([1870, 1040, 1894, 1072], [0, 0, 1920, 1032]);
        assert_eq!(near_right.place(340, 440, 12), (1568, 580));
    }

    #[test]
    fn places_panel_for_top_left_right_and_autohide_taskbars() {
        // macOS / top taskbar
        let top = make_anchor([1700, 4, 1724, 28], [0, 32, 1920, 1080]);
        assert_eq!(top.edge(), TaskbarEdge::Top);
        assert_eq!(top.place(340, 400, 12), (1542, 44));

        // Left taskbar
        let left = make_anchor([8, 900, 40, 924], [48, 0, 1920, 1080]);
        assert_eq!(left.edge(), TaskbarEdge::Left);
        assert_eq!(left.place(340, 400, 12), (60, 668));

        // Right taskbar
        let right = make_anchor([1880, 900, 1912, 924], [0, 0, 1872, 1080]);
        assert_eq!(right.edge(), TaskbarEdge::Right);
        assert_eq!(right.place(340, 400, 12), (1520, 668));

        // Auto-hidden taskbar (work area equals full monitor)
        let auto_hide = make_anchor([1700, 1040, 1724, 1072], MONITOR);
        assert_eq!(auto_hide.edge(), TaskbarEdge::Bottom);
        assert_eq!(auto_hide.place(340, 400, 12), (1542, 628));
    }

    #[test]
    fn places_panel_above_windows_overflow_flyout() {
        let anchor = TrayAnchor {
            overflow: Some(OverflowAnchor {
                rect: [1600, 876, 1756, 1032],
                window: 12345,
            }),
            ..make_anchor([1700, 980, 1724, 1004], [0, 0, 1920, 1032])
        };
        assert_eq!(anchor.edge(), TaskbarEdge::Bottom);
        // Centered on overflow popup [1600..1756] -> center 1678 - 170 = 1508; y = 876 - 12 - 400 = 464
        assert_eq!(anchor.place(340, 400, 12), (1508, 464));
    }

    #[test]
    fn clamps_oversized_panel_inside_top_of_work_area() {
        let anchor = make_anchor([1700, 1040, 1724, 1072], [0, 0, 1920, 1032]);
        assert_eq!(anchor.max_height(12), 1008);
        assert_eq!(anchor.place(340, 2000, 12), (1542, 12));
    }
}
