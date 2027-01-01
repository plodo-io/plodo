//! What a new download is asked before it is installed. Rune's updater runs the staged app once and waits for it to
//! end: `--version` on Windows and Linux (Windows reads the banner), `--stage-warm` on macOS. Both are answered before
//! anything else starts, or a second plodo opens while the first one waits for it.

use plodo_core::channel::{Channel, build_channel};

/// The line `--version` prints, in the form the updater compares: `plodo 2.1.0 (stable)`.
#[must_use]
pub fn version_banner(args: &[String], version: &str) -> Option<String> {
    if args.first().map(String::as_str) != Some("--version") {
        return None;
    }
    let channel = match build_channel(version) {
        Channel::Stable => "stable",
        Channel::Beta => "beta",
    };
    Some(format!("plodo {version} ({channel})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_answered_in_the_updater_s_form() {
        let ask = [String::from("--version")];
        assert_eq!(
            version_banner(&ask, "2.1.0").as_deref(),
            Some("plodo 2.1.0 (stable)")
        );
        assert_eq!(
            version_banner(&ask, "2.1.0-beta.2").as_deref(),
            Some("plodo 2.1.0-beta.2 (beta)")
        );
        assert_eq!(version_banner(&[], "2.1.0"), None);
    }
}
