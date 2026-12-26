//! Displays: plain data, labels, the persisted key and its re-resolution (plan 4.4, B15).

use serde::{Deserialize, Serialize};

/// One display, physical desktop pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayInfo {
    /// OS name of the display.
    pub name: String,
    /// The name the user knows it by, where the OS tells it.
    pub title: Option<String>,
    /// Top-left corner on the desktop.
    pub position: (i32, i32),
    /// Size in physical pixels (B15).
    pub size: (u32, u32),
    /// Scale factor.
    pub scale: f64,
    /// True for the primary display.
    pub primary: bool,
}

/// What is persisted of the chosen display (a live handle cannot be).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayKey {
    /// OS name.
    pub name: String,
    /// Top-left corner.
    pub position: (i32, i32),
    /// Physical size.
    pub size: (u32, u32),
}

impl DisplayInfo {
    /// The persisted key of this display.
    pub fn key(&self) -> DisplayKey {
        DisplayKey {
            name: self.name.clone(),
            position: self.position,
            size: self.size,
        }
    }
}

/// Index of the primary display: the flagged one, else the first.
pub fn primary_index(displays: &[DisplayInfo]) -> Option<usize> {
    displays
        .iter()
        .position(|d| d.primary)
        .or(if displays.is_empty() { None } else { Some(0) })
}

/// Dropdown entries, the primary first. A screen with a name is `Name (WxH)`, numbered when two entries would read the
/// same; one without is `Primary (WxH)` or `External N: (WxH)`, N counting from 1 in list order
/// (ScreenSelectionDropdown.vue).
pub fn labels(displays: &[DisplayInfo]) -> Vec<(DisplayKey, String)> {
    let Some(p) = primary_index(displays) else {
        return vec![];
    };
    let others = displays.iter().enumerate().filter(|(i, _)| *i != p);
    let ordered = std::iter::once(&displays[p]).chain(others.map(|(_, d)| d));
    let mut out: Vec<(DisplayKey, String)> = Vec::new();
    for (n, d) in ordered.enumerate() {
        let (w, h) = d.size;
        let label = match &d.title {
            Some(title) => {
                let plain = format!("{title} ({w}x{h})");
                let mut label = plain.clone();
                let mut copy = 1;
                while out.iter().any(|(_, l)| *l == label) {
                    copy += 1;
                    label = format!("{plain} {copy}");
                }
                label
            }
            None if n == 0 => format!("Primary ({w}x{h})"),
            None => format!("External {n}: ({w}x{h})"),
        };
        out.push((d.key(), label));
    }
    out
}

/// Finds the display a stored key stands for: an exact match, else the only display with the
/// same name and size (the desktop arrangement moved it).
// OPEN: the plan says "re-resolve" without a rule; exact, then unique name+size, is my reading.
pub fn resolve(key: &DisplayKey, displays: &[DisplayInfo]) -> Option<usize> {
    if let Some(i) = displays.iter().position(|d| d.key() == *key) {
        return Some(i);
    }
    let mut same = displays
        .iter()
        .enumerate()
        .filter(|(_, d)| d.name == key.name && d.size == key.size);
    match (same.next(), same.next()) {
        (Some((i, _)), None) => Some(i),
        _ => None,
    }
}

/// The display to use: the stored choice if it is present, else the primary one.
pub fn effective(preferred: Option<&DisplayKey>, displays: &[DisplayInfo]) -> Option<DisplayKey> {
    let idx = preferred
        .and_then(|k| resolve(k, displays))
        .or_else(|| primary_index(displays))?;
    Some(displays[idx].key())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(name: &str, x: i32, w: u32, h: u32, primary: bool) -> DisplayInfo {
        DisplayInfo {
            name: name.into(),
            title: None,
            position: (x, 0),
            size: (w, h),
            scale: 1.0,
            primary,
        }
    }

    #[test]
    fn b15_display_labels() {
        let list = vec![
            d("B", 1920, 2560, 1440, false),
            d("A", 0, 3840, 2160, true),
            d("C", 4480, 1280, 720, false),
        ];
        let l: Vec<String> = labels(&list).into_iter().map(|(_, s)| s).collect();
        assert_eq!(
            l,
            [
                "Primary (3840x2160)",
                "External 1: (2560x1440)",
                "External 2: (1280x720)"
            ]
        );
        assert!(labels(&[]).is_empty());
        // no flagged primary: the first is taken
        let l = labels(&[d("X", 0, 10, 20, false)]);
        assert_eq!(l[0].1, "Primary (10x20)");
    }

    #[test]
    fn named_displays_are_listed_by_name() {
        let named = |title: &str, x, primary| DisplayInfo {
            title: Some(title.into()),
            ..d("M", x, 1920, 1080, primary)
        };
        let list = [
            named("Projector", 1920, false),
            named("Laptop", 0, true),
            named("Projector", 3840, false),
        ];
        let l: Vec<String> = labels(&list).into_iter().map(|(_, s)| s).collect();
        assert_eq!(
            l,
            [
                "Laptop (1920x1080)",
                "Projector (1920x1080)",
                "Projector (1920x1080) 2"
            ]
        );
    }

    #[test]
    fn display_reresolve_and_fallback() {
        let a = d("A", 0, 1920, 1080, true);
        let b = d("B", 1920, 2560, 1440, false);
        let list = vec![a.clone(), b.clone()];
        // exact
        assert_eq!(resolve(&b.key(), &list), Some(1));
        // moved by a rearrangement: unique name+size
        let mut moved = b.clone();
        moved.position = (-2560, 0);
        assert_eq!(resolve(&b.key(), &[a.clone(), moved.clone()]), Some(1));
        // gone: no match, fallback is the primary
        assert_eq!(resolve(&b.key(), std::slice::from_ref(&a)), None);
        assert_eq!(
            effective(Some(&b.key()), std::slice::from_ref(&a)),
            Some(a.key())
        );
        assert_eq!(effective(None, &list), Some(a.key()));
        assert_eq!(effective(Some(&b.key()), &[]), None);
        // two identical monitors: exact wins, a moved one is ambiguous
        let t1 = d("T", 0, 100, 100, true);
        let t2 = d("T", 100, 100, 100, false);
        assert_eq!(resolve(&t2.key(), &[t1.clone(), t2.clone()]), Some(1));
        let mut gone = t2.key();
        gone.position = (999, 0);
        assert_eq!(resolve(&gone, &[t1, t2]), None);
        // serde round trip
        let json = serde_json::to_string(&b.key()).unwrap();
        assert_eq!(serde_json::from_str::<DisplayKey>(&json).unwrap(), b.key());
    }
}
