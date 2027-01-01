//! `cargo xtask macapp`: the Mac App Store variant of the app bundle, ready to sign (docs/presenter/RELEASING.md).
//!
//! It takes what `rune bundle --format app` wrote for a store build (`--no-default-features`), joins the two processor
//! architectures, adds what Info.plist lacks, and refuses a binary with the updater or a private Apple API in it.
//! Signing and packaging are Apple's tools alone, in `ci/sign-mac-store.sh`: the job that holds the certificates runs
//! no code that cargo built.

use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

use crate::msix::{copy_tree, value};

const USAGE: &str = "Usage: cargo xtask macapp --version X.Y.Z --arm64 APP [--x86_64 APP] --out APP

  --arm64, --x86_64  the .app `rune bundle --format app` wrote for a store build of that architecture
  --out              the .app to write (replaced)";

const BINARY: &str = "Contents/MacOS/plodo";

/// What only the updater puts into the binary (`xtask ci` looks for the same in the store build).
pub const UPDATER_STRINGS: [&str; 4] = [
    "latest.json",
    "apply-update",
    "releases/latest/download",
    "v1/app/latest",
];

/// Besides [`UPDATER_STRINGS`] (a store app is updated by its store): the private Apple APIs Rune has behind its features (App Review
/// guideline 2.5.1), and a Swift library looked for beside the app: an Intel build for a macOS older than 12 links it so,
/// and does not start (`MACOSX_DEPLOYMENT_TARGET` must be set for it).
const FORBIDDEN: [&str; 11] = [
    "@rpath/libswift",
    "CGSSetWindowBackgroundBlurRadius",
    "CGSMainConnectionID",
    "CGSSetConnectionProperty",
    "_CGSDefaultConnection",
    "SetsCursorInBackground",
    "_windowResize",
    "_helpCursor",
    "_zoomInCursor",
    "_zoomOutCursor",
    "_wantsKeyDownForEvent",
];

fn forbidden_in(binary: &[u8]) -> Option<&'static str> {
    UPDATER_STRINGS
        .into_iter()
        .chain(FORBIDDEN)
        .find(|t| binary.windows(t.len()).any(|w| w == t.as_bytes()))
}

/// `X.Y.Z`: what App Store Connect takes as a version and as a build number.
fn is_release_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// The bundle's Info.plist for the store, from the one `rune bundle` wrote.
fn store_plist(plist: &str, version: &str) -> Result<String, String> {
    if !is_release_version(version) {
        return Err(format!(
            "not a version for the App Store: `{version}` (X.Y.Z)"
        ));
    }
    for key in [
        "CFBundleIdentifier",
        "CFBundleIconFile",
        "LSMinimumSystemVersion",
        "LSApplicationCategoryType",
    ] {
        if !plist.contains(&format!("<key>{key}</key>")) {
            return Err(format!("Info.plist has no {key}"));
        }
    }
    for key in ["CFBundleShortVersionString", "CFBundleVersion"] {
        if !plist.contains(&format!("<key>{key}</key>\n  <string>{version}</string>")) {
            return Err(format!("Info.plist: {key} is not {version}"));
        }
    }
    let end = "</dict>\n</plist>\n";
    let body = plist
        .strip_suffix(end)
        .ok_or("Info.plist does not end as expected")?;
    Ok(format!(
        "{body}  <key>CFBundleSupportedPlatforms</key>\n  <array>\n    <string>MacOSX</string>\n  </array>\n{end}"
    ))
}

/// Writes the store bundle to `out`, leaving the inputs as they are.
fn assemble(arm64: &Path, x86_64: Option<&Path>, out: &Path, version: &str) -> Result<(), String> {
    let io = |e: io::Error| format!("{}: {e}", out.display());
    let plist = fs::read_to_string(arm64.join("Contents/Info.plist"))
        .map_err(|e| format!("{}: {e}", arm64.display()))?;
    let plist = store_plist(&plist, version)?;
    for app in [Some(arm64), x86_64].into_iter().flatten() {
        let binary = app.join(BINARY);
        let bytes = fs::read(&binary).map_err(|e| format!("{}: {e}", binary.display()))?;
        if let Some(text) = forbidden_in(&bytes) {
            return Err(format!("{} contains `{text}`", binary.display()));
        }
    }
    if out.exists() {
        fs::remove_dir_all(out).map_err(io)?;
    }
    copy_tree(arm64, out).map_err(io)?;
    // Rune's ad hoc signature is of the single-architecture binary and the old Info.plist: signing makes a new one.
    let seal = out.join("Contents/_CodeSignature");
    if seal.exists() {
        fs::remove_dir_all(seal).map_err(io)?;
    }
    fs::write(out.join("Contents/Info.plist"), plist).map_err(io)?;
    if let Some(other) = x86_64 {
        let status = Command::new("lipo")
            .arg("-create")
            .arg(arm64.join(BINARY))
            .arg(other.join(BINARY))
            .arg("-output")
            .arg(out.join(BINARY))
            .status()
            .map_err(|e| format!("lipo: {e}"))?;
        if !status.success() {
            return Err("lipo failed (two different architectures are needed)".to_string());
        }
    }
    Ok(())
}

pub fn run(args: &[String]) -> i32 {
    let (Some(version), Some(arm64), Some(out)) = (
        value(args, "--version"),
        value(args, "--arm64"),
        value(args, "--out"),
    ) else {
        eprintln!("{USAGE}");
        return 2;
    };
    let x86_64 = value(args, "--x86_64").map(Path::new);
    match assemble(Path::new(arm64), x86_64, Path::new(out), version) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("xtask: macapp: {err}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};

    /// What `rune bundle` writes, cut to the keys that matter here.
    const PLIST: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>CFBundleIdentifier</key>\n  <string>io.plodo.presenter</string>\n  <key>CFBundleShortVersionString</key>\n  <string>2.0.7</string>\n  <key>CFBundleVersion</key>\n  <string>2.0.7</string>\n  <key>LSMinimumSystemVersion</key>\n  <string>13.0</string>\n  <key>CFBundleIconFile</key>\n  <string>plodo.icns</string>\n  <key>LSApplicationCategoryType</key>\n  <string>public.app-category.productivity</string>\n</dict>\n</plist>\n";

    #[test]
    fn the_plist_says_it_is_a_mac_app_and_keeps_what_rune_wrote() {
        let out = store_plist(PLIST, "2.0.7").unwrap();
        assert!(out.contains(
            "<key>CFBundleSupportedPlatforms</key>\n  <array>\n    <string>MacOSX</string>"
        ));
        assert!(out.ends_with("</dict>\n</plist>\n"), "{out}");
        assert!(out.contains("io.plodo.presenter"));
        // The export compliance answer is the owner's to give, in App Store Connect.
        assert!(!out.contains("ITSAppUsesNonExemptEncryption"), "{out}");
    }

    #[test]
    fn a_plist_the_store_would_refuse_is_refused() {
        for key in [
            "LSApplicationCategoryType",
            "CFBundleIconFile",
            "LSMinimumSystemVersion",
            "CFBundleIdentifier",
        ] {
            let broken = PLIST.replace(key, "Other");
            assert!(store_plist(&broken, "2.0.7").is_err(), "{key}");
        }
        assert!(
            store_plist(PLIST, "2.0.8").is_err(),
            "not the version asked for"
        );
        for bad in ["0.0.0-test", "2.1.0-beta.1", "2.0", "2.0.x", ""] {
            assert!(
                store_plist(&PLIST.replace("2.0.7", bad), bad).is_err(),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn nothing_of_the_updater_and_no_private_api_may_be_in_the_binary() {
        assert_eq!(forbidden_in(b"all is well \x00 CGEventGetFlags"), None);
        for text in [
            "releases/latest/download",
            "latest.json",
            "apply-update",
            "v1/app/latest",
            "@rpath/libswiftCoreMedia.dylib",
            "CGSSetWindowBackgroundBlurRadius",
            "SetsCursorInBackground",
            "_windowResizeNorthEastCursor",
            "_wantsKeyDownForEvent:",
        ] {
            let binary = [b"\x00\x01".as_slice(), text.as_bytes(), b"\x00"].concat();
            assert!(forbidden_in(&binary).is_some(), "{text}");
        }
    }

    fn fake_app(dir: &Path, binary: &[u8]) -> PathBuf {
        let app = dir.join("plodo.app");
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::write(app.join("Contents/Info.plist"), PLIST).unwrap();
        fs::write(app.join("Contents/MacOS/plodo"), binary).unwrap();
        app
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("plodo-macapp-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_app_is_copied_checked_and_left_as_it_was() {
        let dir = tmp("assemble");
        let app = fake_app(&dir.join("in"), b"program");
        let out = dir.join("out/plodo.app");
        assemble(&app, None, &out, "2.0.7").unwrap();
        assert_eq!(
            fs::read(out.join("Contents/MacOS/plodo")).unwrap(),
            b"program"
        );
        assert!(
            fs::read_to_string(out.join("Contents/Info.plist"))
                .unwrap()
                .contains("MacOSX")
        );
        assert_eq!(
            fs::read_to_string(app.join("Contents/Info.plist")).unwrap(),
            PLIST
        );
        let bad = fake_app(&dir.join("bad"), b"see latest.json");
        assert!(assemble(&bad, None, &out, "2.0.7").is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    /// The signing script with Apple's own tools, ad hoc: what CI runs, without the credentials.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_signing_script_sandboxes_the_app_and_makes_a_package() {
        use std::process::Command;
        let dir = tmp("sign");
        let app = fake_app(&dir, &fs::read("/usr/bin/true").unwrap());
        let script = crate::ci::workspace_root().join("ci/sign-mac-store.sh");
        let entitlements = |app: &Path| {
            let out = Command::new("codesign")
                .args(["-d", "--entitlements", "-", "--xml"])
                .arg(app)
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        let sign = |pkg: &Path, profile: Option<&Path>| {
            let mut c = Command::new("bash");
            c.arg(&script).arg(&app).arg(pkg);
            for v in ["MAC_APP_IDENTITY", "MAC_INSTALLER_IDENTITY", "MAC_PROFILE"] {
                c.env_remove(v);
            }
            if let Some(p) = profile {
                c.env("MAC_PROFILE", p);
            }
            c.status().unwrap()
        };

        let pkg = dir.join("plodo.pkg");
        assert!(sign(&pkg, None).success());
        assert!(pkg.is_file());
        let ent = entitlements(&app);
        assert!(ent.contains("com.apple.security.app-sandbox"), "{ent}");
        assert!(ent.contains("com.apple.security.network.client"), "{ent}");
        assert!(!ent.contains("application-identifier"), "{ent}");

        // With a profile the identifiers come from it, so that none is written in the repository.
        let profile = |app_id: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>Entitlements</key><dict><key>com.apple.application-identifier</key><string>TEAM123456.{app_id}</string><key>com.apple.developer.team-identifier</key><string>TEAM123456</string></dict></dict></plist>\n"
            )
        };
        let good = dir.join("good.provisionprofile");
        fs::write(&good, profile("io.plodo.presenter")).unwrap();
        assert!(sign(&pkg, Some(&good)).success());
        let ent = entitlements(&app);
        assert!(ent.contains("TEAM123456.io.plodo.presenter"), "{ent}");
        assert!(ent.contains("com.apple.developer.team-identifier"), "{ent}");
        assert!(app.join("Contents/embedded.provisionprofile").is_file());

        let other = dir.join("other.provisionprofile");
        fs::write(&other, profile("com.example.other")).unwrap();
        assert!(
            !sign(&pkg, Some(&other)).success(),
            "a profile of another app"
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
