//! The overlay degradation rule (plan section 8, last paragraph).
//!
//! After `show()` the overlay reports click-through, always-on-top and placement. If any of the
//! three is not supported the overlay is hidden again and the reason is shown next to the switch:
//! an opaque or click-blocking window over a live presentation must be impossible.

use serde::Serialize;

/// What the overlay reported for one capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    /// Works.
    Supported,
    /// The platform cannot do it.
    Unsupported,
    /// It should work but failed.
    Failed,
}

/// The three capabilities read after `show()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayReport {
    /// Clicks pass through the overlay.
    pub click_through: Capability,
    /// The overlay stays above other windows.
    pub always_on_top: Capability,
    /// The overlay can be put on the chosen display.
    pub placement: Capability,
}

impl OverlayReport {
    /// A report with everything supported.
    pub const ALL_SUPPORTED: Self = Self {
        click_through: Capability::Supported,
        always_on_top: Capability::Supported,
        placement: Capability::Supported,
    };

    /// Whether another try may do better: nothing is missing from this platform. Showing an overlay that cannot let
    /// clicks through again would only get in the presenter's way.
    pub fn may_pass(&self) -> bool {
        ![self.click_through, self.always_on_top, self.placement].contains(&Capability::Unsupported)
    }
}

/// Whether the celebration can be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayStatus {
    /// Usable.
    Ok,
    /// Not usable; the text names what is missing.
    Unavailable(String),
}

/// Applies the rule: `Ok` only when all three are `Supported`.
// OPEN: the plan fixes no wording for the reason; "Celebration unavailable: ..." is mine.
pub fn evaluate(report: &OverlayReport) -> OverlayStatus {
    let mut problems = Vec::new();
    for (name, cap) in [
        ("click-through", report.click_through),
        ("always-on-top", report.always_on_top),
        ("placement", report.placement),
    ] {
        match cap {
            Capability::Supported => {}
            Capability::Unsupported => problems.push(format!("{name} unsupported")),
            Capability::Failed => problems.push(format!("{name} failed")),
        }
    }
    if problems.is_empty() {
        OverlayStatus::Ok
    } else {
        OverlayStatus::Unavailable(format!("Celebration unavailable: {}", problems.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_rule_all_combinations() {
        use Capability::*;
        let all = [Supported, Unsupported, Failed];
        let mut ok = 0;
        for c in all {
            for a in all {
                for p in all {
                    let r = OverlayReport {
                        click_through: c,
                        always_on_top: a,
                        placement: p,
                    };
                    match evaluate(&r) {
                        OverlayStatus::Ok => {
                            ok += 1;
                            assert_eq!((c, a, p), (Supported, Supported, Supported));
                        }
                        OverlayStatus::Unavailable(why) => {
                            assert!(why.starts_with("Celebration unavailable: "));
                            assert_eq!(why.contains("click-through"), c != Supported, "{why}");
                            assert_eq!(why.contains("always-on-top"), a != Supported, "{why}");
                            assert_eq!(why.contains("placement"), p != Supported, "{why}");
                            assert_eq!(why.contains("failed"), [c, a, p].contains(&Failed));
                            assert_eq!(
                                why.contains("unsupported"),
                                [c, a, p].contains(&Unsupported)
                            );
                        }
                    }
                }
            }
        }
        assert_eq!(ok, 1);
        assert_eq!(evaluate(&OverlayReport::ALL_SUPPORTED), OverlayStatus::Ok);
    }
}
