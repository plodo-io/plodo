//! Update channel rule (R5-4): the channel is fixed when the build is made, never by a setting.
//!
//! A stable build accepts only a manifest whose identity is `"stable"` and ignores any stored
//! preference, so a beta preference left behind cannot keep a user on the beta feed. A beta build
//! accepts `"beta"` manifests and `"stable"` ones (the hand-over to the final release).
//! The identity strings are rune-update's: the `channel` field of a `schema: 1` manifest
//! (`feed/static_json.rs`, `with_expected_identity`), values `"stable"` and `"beta"`
//! (`model.rs`, `BuildChannel::parse`).

/// Identity string of the stable channel in a manifest's `channel` field.
pub const IDENTITY_STABLE: &str = "stable";
/// Identity string of the beta channel in a manifest's `channel` field.
pub const IDENTITY_BETA: &str = "beta";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Beta,
}

impl Channel {
    /// The identity string rune-update's feed carries for this channel.
    pub const fn identity(self) -> &'static str {
        match self {
            Self::Stable => IDENTITY_STABLE,
            Self::Beta => IDENTITY_BETA,
        }
    }
}

/// What a build does with a stored channel preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefAction {
    /// Leave the stored value alone.
    Keep,
    /// Remove the stored value (the caller does it; this module touches no file).
    Clear,
}

/// The channel of a build, from its own version string (call it with `env!("CARGO_PKG_VERSION")`,
/// so the answer is fixed when the build is made). A pre-release part that starts with `beta`
/// (`2.0.0-beta.3`) is Beta; everything else, also an unparsable string, is Stable.
pub fn build_channel(version: &str) -> Channel {
    let version = version.split('+').next().unwrap_or(version);
    match version.split_once('-') {
        Some((_, pre)) if pre.starts_with("beta") => Channel::Beta,
        _ => Channel::Stable,
    }
}

/// Whether a build of channel `build` accepts a manifest with identity `manifest_identity`.
/// `pref` is the stored preference; it never decides anything, on either channel.
pub fn accepts(build: Channel, manifest_identity: &str, pref: Option<&str>) -> bool {
    let _ = pref;
    match build {
        Channel::Stable => manifest_identity == IDENTITY_STABLE,
        Channel::Beta => manifest_identity == IDENTITY_BETA || manifest_identity == IDENTITY_STABLE,
    }
}

/// What a build does with a stored preference: a stable build clears a stored `beta`.
pub fn stored_pref_action(build: Channel, pref: Option<&str>) -> PrefAction {
    match (build, pref) {
        (Channel::Stable, Some(p)) if p.trim().eq_ignore_ascii_case(IDENTITY_BETA) => {
            PrefAction::Clear
        }
        _ => PrefAction::Keep,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_build_channel_from_version() {
        assert_eq!(build_channel("2.0.0"), Channel::Stable);
        assert_eq!(build_channel("2.0.0-beta.1"), Channel::Beta);
        assert_eq!(build_channel("2.0.0-beta"), Channel::Beta);
        assert_eq!(build_channel("2.0.0-beta.1+build5"), Channel::Beta);
        assert_eq!(build_channel("2.0.0-rc.1"), Channel::Stable);
        assert_eq!(build_channel("2.0.0-alpha.1"), Channel::Stable);
        assert_eq!(build_channel("2.0.0+beta"), Channel::Stable);
        assert_eq!(build_channel(""), Channel::Stable);
    }

    #[test]
    fn channel_identity_strings() {
        assert_eq!(Channel::Stable.identity(), "stable");
        assert_eq!(Channel::Beta.identity(), "beta");
    }

    #[test]
    fn channel_stable_build_accepts_only_stable_manifest() {
        for pref in [None, Some("beta"), Some("stable"), Some("")] {
            assert!(accepts(Channel::Stable, "stable", pref));
            assert!(!accepts(Channel::Stable, "beta", pref));
            assert!(!accepts(Channel::Stable, "dev", pref));
            assert!(!accepts(Channel::Stable, "", pref));
            assert!(!accepts(Channel::Stable, "Stable", pref));
        }
    }

    #[test]
    fn channel_beta_build_accepts_beta_and_stable_manifest() {
        for pref in [None, Some("beta"), Some("stable")] {
            assert!(accepts(Channel::Beta, "beta", pref));
            assert!(accepts(Channel::Beta, "stable", pref));
            assert!(!accepts(Channel::Beta, "dev", pref));
            assert!(!accepts(Channel::Beta, "", pref));
        }
    }

    #[test]
    fn r5_4_stable_ignores_beta_pref() {
        // a beta preference left set must not let a stable build take a beta manifest
        assert!(!accepts(Channel::Stable, "beta", Some("beta")));
        assert!(accepts(Channel::Stable, "stable", Some("beta")));
        assert_eq!(
            stored_pref_action(Channel::Stable, Some("beta")),
            PrefAction::Clear
        );
    }

    #[test]
    fn channel_stored_pref_action_for_every_combination() {
        use PrefAction::{Clear, Keep};
        assert_eq!(stored_pref_action(Channel::Stable, Some("beta")), Clear);
        assert_eq!(stored_pref_action(Channel::Stable, Some(" BETA ")), Clear);
        assert_eq!(stored_pref_action(Channel::Stable, Some("stable")), Keep);
        assert_eq!(stored_pref_action(Channel::Stable, None), Keep);
        assert_eq!(stored_pref_action(Channel::Beta, Some("beta")), Keep);
        assert_eq!(stored_pref_action(Channel::Beta, Some("stable")), Keep);
        assert_eq!(stored_pref_action(Channel::Beta, None), Keep);
    }
}
