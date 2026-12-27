//! `cargo xtask msix`: the folder that `makeappx` packs into the Microsoft Store package (docs/presenter/RELEASING.md).
//!
//! It holds the files of a store build of the app, the logos of `packaging/msix/Assets` and the manifest made from
//! `packaging/msix/AppxManifest.xml`. The Store signs the package, so nothing is signed here.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::ci::workspace_root;

const USAGE: &str = "Usage: cargo xtask msix --version X.Y.Z --app DIR --out DIR

  --app   the folder `rune bundle --format win-dir` wrote for a store build (`--no-default-features`)
  --out   the folder for `makeappx pack` (emptied first)";

fn packaging_dir() -> PathBuf {
    workspace_root().join("packaging/msix")
}

fn assets_dir() -> PathBuf {
    packaging_dir().join("Assets")
}

/// `X.Y.Z` as the package version `X.Y.Z.0`: the Store keeps the fourth part for itself.
fn msix_version(version: &str) -> Result<String, String> {
    let bad = || format!("not a version for the Store: `{version}` (X.Y.Z, X at least 1)");
    let parts: Vec<&str> = version.split('.').collect();
    let numbers = parts
        .iter()
        .map(|p| {
            let digits = !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
            digits.then(|| p.parse::<u16>().ok()).flatten()
        })
        .collect::<Option<Vec<u16>>>()
        .ok_or_else(bad)?;
    match numbers[..] {
        [major, minor, patch] if major > 0 => Ok(format!("{major}.{minor}.{patch}.0")),
        _ => Err(bad()),
    }
}

/// The manifest of the package: the template with its one placeholder, `@VERSION@`, filled in.
fn render_manifest(template: &str, version: &str) -> Result<String, String> {
    if !template.contains("@VERSION@") {
        return Err("the manifest template has no @VERSION@".to_string());
    }
    let out = template.replace("@VERSION@", &msix_version(version)?);
    if out.contains('@') {
        return Err("the manifest template has a placeholder nothing fills".to_string());
    }
    Ok(out)
}

pub fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Empties `out` and fills it with what the package holds.
fn stage(app: &Path, out: &Path, version: &str) -> Result<(), String> {
    if !app.join("plodo.exe").is_file() {
        return Err(format!("no plodo.exe in {}", app.display()));
    }
    let template = packaging_dir().join("AppxManifest.xml");
    let template = fs::read_to_string(&template).map_err(|e| e.to_string())?;
    let manifest = render_manifest(&template, version)?;
    let io = |e: io::Error| format!("{}: {e}", out.display());
    if out.exists() {
        fs::remove_dir_all(out).map_err(io)?;
    }
    copy_tree(app, out).map_err(io)?;
    copy_tree(&assets_dir(), &out.join("Assets")).map_err(io)?;
    fs::write(out.join("AppxManifest.xml"), manifest).map_err(io)
}

/// The value after `name`.
pub fn value<'a>(args: &'a [String], name: &str) -> Option<&'a String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
}

pub fn run(args: &[String]) -> i32 {
    let (Some(version), Some(app), Some(out)) = (
        value(args, "--version"),
        value(args, "--app"),
        value(args, "--out"),
    ) else {
        eprintln!("{USAGE}");
        return 2;
    };
    // Paths are relative to where the command was run.
    match stage(Path::new(app), Path::new(out), version) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("xtask: msix: {err}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEMPLATE: &str = include_str!("../../packaging/msix/AppxManifest.xml");

    #[test]
    fn a_release_version_gets_the_zero_the_store_keeps_for_itself() {
        assert_eq!(msix_version("2.0.7"), Ok("2.0.7.0".to_string()));
        assert_eq!(msix_version("65535.0.0"), Ok("65535.0.0.0".to_string()));
    }

    #[test]
    fn versions_the_store_would_refuse_or_confuse_are_refused() {
        // A pre-release would take the number of its release; the first part cannot be 0; parts are 16 bit.
        for bad in [
            "2.1.0-beta.1",
            "0.0.0-test",
            "0.1.0",
            "2.0",
            "2.0.0.1",
            "2.0.65536",
            "2.x.0",
            "2.0.+1",
            "",
        ] {
            assert!(msix_version(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_manifest_has_the_identity_of_the_store_listing() {
        let m = render_manifest(TEMPLATE, "2.0.7").unwrap();
        for wanted in [
            r#"Name="thinkabilityApS.plodo""#,
            r#"Publisher="CN=5E388DCB-74D9-4FB1-AECC-D03E344D0121""#,
            "<PublisherDisplayName>thinkability ApS</PublisherDisplayName>",
            // The id of the old Electron package, so that pins and the taskbar entry stay.
            r#"Application Id="thinkabilityApS.plodo""#,
            r#"Version="2.0.7.0""#,
            r#"ProcessorArchitecture="x64""#,
            r#"Executable="plodo.exe""#,
            r#"<rescap:Capability Name="runFullTrust" />"#,
        ] {
            assert!(m.contains(wanted), "{wanted} is missing:\n{m}");
        }
        assert!(!m.contains('@'), "a placeholder is left:\n{m}");
    }

    #[test]
    fn a_template_with_an_unknown_placeholder_is_refused() {
        assert!(render_manifest("<a v=\"@VERSION@\" n=\"@NAME@\"/>", "2.0.0").is_err());
        assert!(render_manifest("<a/>", "2.0.0").is_err(), "no version");
    }

    /// Width and height from a PNG's header.
    fn png_size(path: &Path) -> (u32, u32) {
        let b = fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(&b[..8], b"\x89PNG\r\n\x1a\n", "{}", path.display());
        let at = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        (at(16), at(20))
    }

    #[test]
    fn every_logo_the_manifest_names_has_its_size() {
        let dir = assets_dir();
        for (file, size) in [
            ("StoreLogo.png", (50, 50)),
            ("Square44x44Logo.png", (44, 44)),
            ("Square150x150Logo.png", (150, 150)),
            ("Wide310x150Logo.png", (310, 150)),
        ] {
            assert!(TEMPLATE.contains(&format!("Assets\\{file}")), "{file}");
            assert_eq!(png_size(&dir.join(file)), size, "{file}");
        }
        for px in [16, 24, 32, 48, 256] {
            let file = format!("Square44x44Logo.targetsize-{px}_altform-unplated.png");
            assert_eq!(png_size(&dir.join(&file)), (px, px), "{file}");
        }
    }

    #[test]
    fn the_command_needs_all_three_arguments_and_an_app() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(run(&args(&["--version", "2.0.0", "--app", "x"])), 2);
        assert_eq!(run(&args(&["--out"])), 2);
        let tmp = std::env::temp_dir().join(format!("plodo-msix-run-{}", std::process::id()));
        let (app, out) = (tmp.join("app"), tmp.join("out"));
        fs::create_dir_all(&app).unwrap();
        let line = args(&[
            "--version",
            "2.0.0",
            "--app",
            app.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ]);
        assert_eq!(run(&line), 1, "no plodo.exe");
        fs::write(app.join("plodo.exe"), b"exe").unwrap();
        assert_eq!(run(&line), 0);
        assert!(out.join("AppxManifest.xml").is_file());
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn the_folder_to_pack_has_the_app_the_logos_and_the_manifest() {
        let tmp = std::env::temp_dir().join(format!("plodo-msix-{}", std::process::id()));
        let (app, out) = (tmp.join("app"), tmp.join("out"));
        fs::create_dir_all(app.join("Assets")).unwrap();
        fs::write(app.join("plodo.exe"), b"exe").unwrap();
        fs::write(app.join("Assets/plodo.ico"), b"ico").unwrap();
        // Left from an earlier run: it must not be packed.
        fs::create_dir_all(&out).unwrap();
        fs::write(out.join("stale.txt"), b"old").unwrap();
        stage(&app, &out, "2.0.7").unwrap();
        for f in [
            "plodo.exe",
            "Assets/plodo.ico",
            "Assets/StoreLogo.png",
            "AppxManifest.xml",
        ] {
            assert!(out.join(f).is_file(), "{f}");
        }
        assert!(!out.join("stale.txt").exists());
        fs::remove_file(app.join("plodo.exe")).unwrap();
        assert!(stage(&app, &out, "2.0.7").is_err(), "no exe, no package");
        fs::remove_dir_all(tmp).unwrap();
    }
}
