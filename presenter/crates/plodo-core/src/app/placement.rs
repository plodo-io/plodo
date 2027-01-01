//! Where the main window opens relative to the tray icon (plan 4.2).

/// The OS rule to apply. A parameter, not a `cfg`, so every rule is tested everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// Centred under the icon plus 4 px.
    MacOs,
    /// Centred above the icon.
    Windows,
    /// Centred in the work area (the compositor or the panel decides).
    Linux,
}

/// Gap between the icon and the window on macOS, in pixels.
pub const MACOS_GAP: i64 = 4;

/// Window origin. `icon` is the tray rectangle `[x, y, w, h]`, `window` the window size and
/// `work_area` the primary display's work area `[x, y, w, h]`, all in desktop pixels. The result
/// always lies inside the work area (pinned to its top-left when the window is larger).
pub fn window_origin(
    os: Os,
    icon: Option<[i32; 4]>,
    window: (u32, u32),
    work_area: [i32; 4],
) -> (i32, i32) {
    let [wx, wy, ww, wh] = work_area.map(i64::from);
    let (w, h) = (i64::from(window.0), i64::from(window.1));
    let centred = (wx + (ww - w) / 2, wy + (wh - h) / 2);
    let (x, y) = match (os, icon) {
        (Os::MacOs, Some([ix, iy, iw, ih])) => (
            i64::from(ix) + i64::from(iw) / 2 - w / 2,
            i64::from(iy) + i64::from(ih) + MACOS_GAP,
        ),
        (Os::Windows, Some([ix, iy, iw, _])) => {
            (i64::from(ix) + i64::from(iw) / 2 - w / 2, i64::from(iy) - h)
        }
        _ => centred,
    };
    (clamp(x, wx, ww - w), clamp(y, wy, wh - h))
}

/// Room for the OS frame (a Windows title bar is 31 points) around the content.
const FRAME: f32 = 40.0;
/// Below this the text gets too small to read; the content scrolls instead.
const SMALLEST: f32 = 0.7;

/// How large the window and everything in it is drawn, from 1 down: less than 1 where the display, in points, is too
/// short for `content` points and the frame around them. `work_height` is the work area in desktop pixels.
#[must_use]
pub fn fit(content: f32, work_height: u32, scale: f64) -> f32 {
    if !(scale.is_finite() && scale > 0.0) {
        return 1.0;
    }
    let room = (f64::from(work_height) / scale) as f32 - FRAME;
    (room / content).clamp(SMALLEST, 1.0)
}

/// `v` limited to `[lo, lo + room]`, `lo` when `room` is negative.
fn clamp(v: i64, lo: i64, room: i64) -> i32 {
    let hi = lo + room.max(0);
    v.clamp(lo, hi)
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: [i32; 4] = [0, 0, 1920, 1040];
    const WIN: (u32, u32) = (400, 715);

    #[test]
    fn a_window_taller_than_the_screen_is_drawn_smaller() {
        // 1080p less the taskbar at 100 %: room to spare.
        assert_eq!(fit(634.0, 1032, 1.0), 1.0);
        // The same screen at 200 %: 516 points.
        let k = fit(634.0, 1032, 2.0);
        assert!(634.0 * k <= 516.0 - 31.0 && k >= 0.7, "{k}");
        // Never unreadably small, and a nonsense scale changes nothing.
        assert_eq!(fit(634.0, 400, 2.0), 0.7);
        assert_eq!(fit(634.0, 1032, 0.0), 1.0);
    }

    #[test]
    fn placement_rules() {
        // macOS: menu bar icon at the top right, window hangs below it, 4 px gap
        let icon = Some([1700, 0, 24, 24]);
        assert_eq!(window_origin(Os::MacOs, icon, WIN, AREA), (1512, 28));
        // Windows: icon in the taskbar at the bottom, window sits above it
        let icon = Some([1700, 1040, 24, 40]);
        assert_eq!(
            window_origin(Os::Windows, icon, (400, 674), AREA),
            (1512, 366)
        );
        // no rectangle: centred, on every OS
        for os in [Os::MacOs, Os::Windows, Os::Linux] {
            assert_eq!(window_origin(os, None, WIN, AREA), (760, 162), "{os:?}");
        }
        // Linux ignores the rectangle
        assert_eq!(
            window_origin(Os::Linux, Some([5, 5, 5, 5]), WIN, AREA),
            (760, 162)
        );
        // kept inside: icon at the far right edge and at the far left
        let r = window_origin(Os::MacOs, Some([1900, 0, 20, 20]), WIN, AREA);
        assert_eq!(r.0, 1920 - 400);
        let l = window_origin(Os::MacOs, Some([0, 0, 20, 20]), WIN, AREA);
        assert_eq!(l.0, 0);
        // would leave at the bottom / top
        let b = window_origin(Os::MacOs, Some([900, 1000, 20, 20]), WIN, AREA);
        assert_eq!(b.1, 1040 - 715);
        let t = window_origin(Os::Windows, Some([900, 10, 20, 20]), WIN, AREA);
        assert_eq!(t.1, 0);
        // work area with an offset (second panel, negative origin)
        let area = [-1920, 24, 1920, 1056];
        assert_eq!(window_origin(Os::Linux, None, WIN, area), (-1160, 24 + 170));
        // window larger than the area: pinned to the top-left, no panic
        assert_eq!(window_origin(Os::Linux, None, (5000, 5000), AREA), (0, 0));
        // extreme values do not overflow
        let _ = window_origin(
            Os::MacOs,
            Some([i32::MAX, i32::MAX, i32::MAX, i32::MAX]),
            (u32::MAX, u32::MAX),
            [i32::MIN, i32::MIN, i32::MAX, i32::MAX],
        );
    }
}
