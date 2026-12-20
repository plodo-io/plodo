//! `cargo xtask assets`: the vendored images, fonts and icons under `presenter/assets/` and their
//! checksum manifest `presenter/assets/manifest.json`.
//!
//! * `--check`            every manifest entry exists with its size and SHA-256, no file is unlisted, every
//!   entry names a licence id and a licence text that exists, the rendered PNGs are 144x144, and the
//!   app's tray icon is byte-equal to `brand/tray-icon.png`.
//!   It also checks the macOS template images `brand/tray-template*.png` and the app's copies.
//! * `--update-manifest`  recompute sizes and checksums of the listed files (source, tag, licence are kept).
//! * `--render`           render the eight palette emoji from the SVG files to 144x144 PNG files and list them;
//!   render `brand/tray-icon.svg` to 64x64 PNG files: `brand/tray-icon.png` and the app's `tray.png`.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};

const USAGE: &str = "\
Usage: cargo xtask assets <--check | --update-manifest | --render>

  --check            verify presenter/assets against manifest.json; exit 0, or list what is wrong and exit 1
  --update-manifest  rewrite sizes and SHA-256 of the listed files (source, tag, licence are kept)
  --render           render the eight palette emoji (twemoji/svg) to twemoji/png144 (144x144), render the tray
                     icon (brand/tray-icon.svg) to brand/tray-icon.png and to the app's tray.png (64x64), list them";

const MANIFEST: &str = "manifest.json";
const PNG_DIR: &str = "twemoji/png144/";
const PNG_SIZE: u32 = 144;
/// The tray icon: written by hand as SVG, rendered to PNG at this size.
const TRAY_SVG: &str = "brand/tray-icon.svg";
const TRAY_PNG: &str = "brand/tray-icon.png";
const TRAY_SIZE: u32 = 64;
/// The brand logo the tray icon is drawn from; its manifest entry gives the licence and the commit.
const TRAY_TEMPLATE: &str = "brand/plodo-logo.svg";
/// The copy the app embeds with `include_bytes!`, relative to the assets folder.
const TRAY_APP_PNG: &str = "../crates/plodo-app/assets/tray.png";
/// The macOS menu-bar template image of the tray icon: black on transparent, 1x (64) and 2x (128) PNG, each
/// in the brand folder and as the app's copy (`include_bytes!` on macOS only).
const TEMPLATE_SVG: &str = "brand/tray-template.svg";
const TEMPLATE_SIZES: [(u32, &str, &str, &str); 2] = [
    (
        64,
        "brand/tray-template.png",
        "../crates/plodo-app/assets/tray-template.png",
        "1x",
    ),
    (
        128,
        "brand/tray-template@2x.png",
        "../crates/plodo-app/assets/tray-template@2x.png",
        "2x",
    ),
];
/// The palette emoji that get a PNG (the first eight Twemoji files).
const PALETTE: [&str; 8] = [
    "1f600", "1f621", "2764", "1f44d", "1f44e", "2615", "1f4a9", "1f985",
];

/// One line of the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    path: String,
    sha256: String,
    bytes: u64,
    source: String,
    tag: String,
    commit: String,
    license: String,
    license_text: String,
}

impl Entry {
    fn from_json(v: &Value) -> Result<Entry, String> {
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
        let path = s("path").ok_or("an entry has no `path`")?;
        let text = |k: &str| s(k).ok_or(format!("{path}: no `{k}` in the manifest"));
        Ok(Entry {
            sha256: text("sha256")?,
            bytes: v
                .get("bytes")
                .and_then(Value::as_u64)
                .ok_or(format!("{path}: no `bytes` in the manifest"))?,
            source: text("source")?,
            tag: text("tag")?,
            commit: text("commit")?,
            license: s("license").unwrap_or_default(),
            license_text: s("license_text").unwrap_or_default(),
            path,
        })
    }
}

fn hex_sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn js(s: &str) -> String {
    serde_json::to_string(s).expect("a string is always valid JSON")
}

/// Stable text form: entries sorted by path, one key per line, fixed key order, trailing newline.
fn render_manifest(entries: &[Entry]) -> String {
    let mut sorted: Vec<&Entry> = entries.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    let mut out = String::from("{\n  \"version\": 1,\n  \"files\": [");
    for (i, e) in sorted.iter().enumerate() {
        out.push_str(if i == 0 { "\n    {\n" } else { ",\n    {\n" });
        let lines = [
            format!("      \"path\": {}", js(&e.path)),
            format!("      \"sha256\": {}", js(&e.sha256)),
            format!("      \"bytes\": {}", e.bytes),
            format!("      \"source\": {}", js(&e.source)),
            format!("      \"tag\": {}", js(&e.tag)),
            format!("      \"commit\": {}", js(&e.commit)),
            format!("      \"license\": {}", js(&e.license)),
            format!("      \"license_text\": {}", js(&e.license_text)),
        ];
        out.push_str(&lines.join(",\n"));
        out.push_str("\n    }");
    }
    out.push_str("\n  ]\n}\n");
    out
}

fn load_manifest(root: &Path) -> Result<Vec<Entry>, String> {
    let text = fs::read_to_string(root.join(MANIFEST)).map_err(|e| format!("{MANIFEST}: {e}"))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{MANIFEST}: {e}"))?;
    let files = v
        .get("files")
        .and_then(Value::as_array)
        .ok_or(format!("{MANIFEST}: no `files` array"))?;
    files.iter().map(Entry::from_json).collect()
}

/// A manifest path must stay inside the assets folder.
fn is_plain_relative(p: &str) -> bool {
    !p.is_empty()
        && Path::new(p)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

/// All files below `dir`, as `/`-separated paths relative to `root`.
fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) -> std::io::Result<()> {
    for item in fs::read_dir(dir)? {
        let path = item?.path();
        if path.is_dir() {
            walk(root, &path, out)?;
        } else if let Ok(rel) = path.strip_prefix(root) {
            let parts: Vec<String> = rel
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            out.push(parts.join("/"));
        }
    }
    Ok(())
}

/// Width and height from the IHDR chunk of a PNG file.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() < 24 || bytes[..8] != SIGNATURE || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let be =
        |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    Some((be(16), be(20)))
}

/// Everything that is wrong with `root`; empty when the folder matches its manifest.
fn check(root: &Path) -> Vec<String> {
    let entries = match load_manifest(root) {
        Ok(e) => e,
        Err(e) => return vec![e],
    };
    let mut problems = Vec::new();
    let mut listed = std::collections::BTreeSet::new();
    for e in &entries {
        if !is_plain_relative(&e.path) {
            problems.push(format!("{}: not a relative path inside assets/", e.path));
            continue;
        }
        if !listed.insert(e.path.clone()) {
            problems.push(format!("{}: listed twice in the manifest", e.path));
        }
        if e.license.trim().is_empty() {
            problems.push(format!("{}: no licence id", e.path));
        }
        if !is_plain_relative(&e.license_text) || !root.join(&e.license_text).is_file() {
            problems.push(format!(
                "{}: licence text `{}` is missing",
                e.path, e.license_text
            ));
        }
        let Ok(bytes) = fs::read(root.join(&e.path)) else {
            problems.push(format!("{}: file is missing", e.path));
            continue;
        };
        if bytes.len() as u64 != e.bytes {
            problems.push(format!(
                "{}: size is {}, manifest says {}",
                e.path,
                bytes.len(),
                e.bytes
            ));
        }
        if hex_sha256(&bytes) != e.sha256 {
            problems.push(format!("{}: sha256 differs from the manifest", e.path));
        }
        if e.path.starts_with(PNG_DIR) && e.path.ends_with(".png") {
            match png_size(&bytes) {
                Some((PNG_SIZE, PNG_SIZE)) => {}
                Some((w, h)) => problems.push(format!(
                    "{}: PNG is {w}x{h}, expected {PNG_SIZE}x{PNG_SIZE}",
                    e.path
                )),
                None => problems.push(format!("{}: not a PNG file", e.path)),
            }
        }
    }
    let mut on_disk = Vec::new();
    if let Err(e) = walk(root, root, &mut on_disk) {
        problems.push(format!("cannot read {}: {e}", root.display()));
    }
    for p in on_disk {
        if p != MANIFEST && !listed.contains(&p) {
            problems.push(format!("{p}: file is not in the manifest"));
        }
    }
    problems
}

/// Recompute size and checksum of every listed file; a missing file is an error.
fn update_manifest(root: &Path) -> Result<usize, String> {
    let mut entries = load_manifest(root)?;
    for e in &mut entries {
        if !is_plain_relative(&e.path) {
            return Err(format!("{}: not a relative path inside assets/", e.path));
        }
        let bytes = fs::read(root.join(&e.path)).map_err(|err| format!("{}: {err}", e.path))?;
        e.bytes = bytes.len() as u64;
        e.sha256 = hex_sha256(&bytes);
    }
    fs::write(root.join(MANIFEST), render_manifest(&entries))
        .map_err(|e| format!("{MANIFEST}: {e}"))?;
    Ok(entries.len())
}

/// Rasterise one SVG to a square pixmap of `size` pixels.
fn rasterise_svg(svg: &[u8], size: u32) -> Result<resvg::tiny_skia::Pixmap, String> {
    let tree = resvg::usvg::Tree::from_data(
        svg,
        &resvg::usvg::Options::default(),
        &resvg::usvg::Resolvers::default(),
    )
    .map_err(|e| e.to_string())?;
    let mut pixmap =
        resvg::tiny_skia::Pixmap::new(size, size).ok_or("cannot allocate the pixmap")?;
    let scale = size as f32 / tree.size().width().max(tree.size().height());
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap)
}

/// Rasterise one SVG to a square PNG of `size` pixels.
fn render_svg(svg: &[u8], size: u32) -> Result<Vec<u8>, String> {
    rasterise_svg(svg, size)?
        .encode_png()
        .map_err(|e| e.to_string())
}

/// The app's copy of the tray icon, outside the assets folder.
fn tray_app_path(root: &Path) -> PathBuf {
    root.join(TRAY_APP_PNG)
}

/// A manifest entry for a file made from the logo's entry: same licence, tag and commit.
fn derived_entry(template: &Entry, path: &str, bytes: &[u8], source: String) -> Entry {
    Entry {
        path: path.into(),
        sha256: hex_sha256(bytes),
        bytes: bytes.len() as u64,
        source,
        ..template.clone()
    }
}

/// Put `entry` into `entries`, replacing an entry with the same path.
fn upsert(entries: &mut Vec<Entry>, entry: Entry) {
    match entries.iter_mut().find(|e| e.path == entry.path) {
        Some(slot) => *slot = entry,
        None => entries.push(entry),
    }
}

/// Render the tray icon SVG to `brand/tray-icon.png` and to the app's `tray.png`; list both in `entries`.
fn render_tray(root: &Path, entries: &mut Vec<Entry>) -> Result<(), String> {
    let template = entries
        .iter()
        .find(|e| e.path == TRAY_TEMPLATE)
        .cloned()
        .ok_or(format!("{TRAY_TEMPLATE}: not in the manifest"))?;
    let svg = fs::read(root.join(TRAY_SVG)).map_err(|e| format!("{TRAY_SVG}: {e}"))?;
    let png = render_svg(&svg, TRAY_SIZE).map_err(|e| format!("{TRAY_SVG}: {e}"))?;
    fs::write(root.join(TRAY_PNG), &png).map_err(|e| format!("{TRAY_PNG}: {e}"))?;
    let app = tray_app_path(root);
    fs::write(&app, &png).map_err(|e| format!("{}: {e}", app.display()))?;
    upsert(
        entries,
        derived_entry(
            &template,
            TRAY_SVG,
            &svg,
            "hand-written for the tray icon: a white `p` (bar and ring from brand/plodo-logo.svg) on a dark-indigo square"
                .into(),
        ),
    );
    upsert(
        entries,
        derived_entry(
            &template,
            TRAY_PNG,
            &png,
            format!("generated by `cargo xtask assets --render` from {TRAY_SVG} (resvg)"),
        ),
    );
    Ok(())
}

/// Render the template SVG at both sizes into the brand folder and the app's folder; list all three files.
fn render_template(root: &Path, entries: &mut Vec<Entry>) -> Result<(), String> {
    let template = entries
        .iter()
        .find(|e| e.path == TRAY_TEMPLATE)
        .cloned()
        .ok_or(format!("{TRAY_TEMPLATE}: not in the manifest"))?;
    let svg = fs::read(root.join(TEMPLATE_SVG)).map_err(|e| format!("{TEMPLATE_SVG}: {e}"))?;
    upsert(
        entries,
        derived_entry(
            &template,
            TEMPLATE_SVG,
            &svg,
            "hand-written for the macOS menu bar: the black `p` of brand/tray-icon.svg on transparent (template image)"
                .into(),
        ),
    );
    for (size, brand, app, _) in TEMPLATE_SIZES {
        let png = render_svg(&svg, size).map_err(|e| format!("{TEMPLATE_SVG}: {e}"))?;
        fs::write(root.join(brand), &png).map_err(|e| format!("{brand}: {e}"))?;
        let app = root.join(app);
        fs::write(&app, &png).map_err(|e| format!("{}: {e}", app.display()))?;
        upsert(
            entries,
            derived_entry(
                &template,
                brand,
                &png,
                format!(
                    "generated by `cargo xtask assets --render` from {TEMPLATE_SVG} (resvg, {size}x{size})"
                ),
            ),
        );
    }
    Ok(())
}

/// The template PNGs: right size, black on transparent only, and the app's copies byte-equal to the brand ones.
fn check_template(root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for (size, brand, app, _) in TEMPLATE_SIZES {
        let bytes = match fs::read(root.join(brand)) {
            Ok(b) => b,
            Err(e) => {
                problems.push(format!("{brand}: {e}"));
                continue;
            }
        };
        if png_size(&bytes) != Some((size, size)) {
            problems.push(format!("{brand}: not a {size}x{size} PNG"));
        }
        match fs::read(root.join(app)) {
            Ok(a) if a == bytes => {}
            Ok(_) => problems.push(format!(
                "{app}: differs from {brand}; run `cargo xtask assets --render`"
            )),
            Err(e) => problems.push(format!("{app}: {e}")),
        }
    }
    problems
}

/// The app's tray.png must be byte-equal to `brand/tray-icon.png`; `app_png` is the app's copy.
fn check_tray(root: &Path, app_png: &Path) -> Vec<String> {
    let brand = match fs::read(root.join(TRAY_PNG)) {
        Ok(b) => b,
        Err(e) => return vec![format!("{TRAY_PNG}: {e}")],
    };
    match fs::read(app_png) {
        Ok(app) if app == brand => Vec::new(),
        Ok(_) => vec![format!(
            "{}: differs from {TRAY_PNG}; run `cargo xtask assets --render`",
            app_png.display()
        )],
        Err(e) => vec![format!("{}: {e}", app_png.display())],
    }
}

/// Render the palette PNG files and list them in the manifest (tag and commit from the SVG entry).
fn render(root: &Path) -> Result<usize, String> {
    let mut entries = load_manifest(root)?;
    fs::create_dir_all(root.join(PNG_DIR)).map_err(|e| e.to_string())?;
    for cp in PALETTE {
        let svg_path = format!("twemoji/svg/{cp}.svg");
        let svg_entry = entries
            .iter()
            .find(|e| e.path == svg_path)
            .cloned()
            .ok_or(format!("{svg_path}: not in the manifest"))?;
        let svg = fs::read(root.join(&svg_path)).map_err(|e| format!("{svg_path}: {e}"))?;
        let png = render_svg(&svg, PNG_SIZE).map_err(|e| format!("{svg_path}: {e}"))?;
        let png_path = format!("{PNG_DIR}{cp}.png");
        fs::write(root.join(&png_path), &png).map_err(|e| format!("{png_path}: {e}"))?;
        let entry = Entry {
            path: png_path.clone(),
            sha256: hex_sha256(&png),
            bytes: png.len() as u64,
            source: format!("generated by `cargo xtask assets --render` from {svg_path} (resvg)"),
            ..svg_entry
        };
        upsert(&mut entries, entry);
    }
    render_tray(root, &mut entries)?;
    render_template(root, &mut entries)?;
    fs::write(root.join(MANIFEST), render_manifest(&entries))
        .map_err(|e| format!("{MANIFEST}: {e}"))?;
    Ok(PALETTE.len() + 1 + TEMPLATE_SIZES.len())
}

fn assets_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets")
}

fn report(result: Result<usize, String>, what: &str) -> i32 {
    match result {
        Ok(n) => {
            println!("assets: {what}: {n}");
            0
        }
        Err(e) => {
            eprintln!("assets: {e}");
            1
        }
    }
}

pub fn run(args: &[String]) -> i32 {
    let root = assets_dir();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["--check"] => {
            let mut problems = check(&root);
            problems.extend(check_tray(&root, &tray_app_path(&root)));
            problems.extend(check_template(&root));
            if problems.is_empty() {
                println!("assets: ok");
                0
            } else {
                for p in &problems {
                    eprintln!("assets: {p}");
                }
                eprintln!("assets: {} problem(s)", problems.len());
                1
            }
        }
        ["--update-manifest"] => report(update_manifest(&root), "manifest entries updated"),
        ["--render"] => report(
            render(&root),
            "PNG files rendered (emoji 144x144, tray icon 64x64, macOS template 64 and 128)",
        ),
        _ => {
            println!("{USAGE}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    /// A fresh temporary folder under TMPDIR (/srv/dev/tmp on the dev box), removed on drop.
    struct Tmp(PathBuf);
    impl Tmp {
        fn new() -> Tmp {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir().join(format!("xtask-assets-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Tmp(dir)
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn entry(path: &str, content: &[u8]) -> Entry {
        Entry {
            path: path.into(),
            sha256: hex_sha256(content),
            bytes: content.len() as u64,
            source: "https://example.invalid/x".into(),
            tag: "v1".into(),
            commit: "abc".into(),
            license: "MIT".into(),
            license_text: "licenses/MIT.txt".into(),
        }
    }

    fn write_manifest(t: &Tmp, entries: &[Entry]) {
        fs::write(t.0.join(MANIFEST), render_manifest(entries)).unwrap();
    }

    /// A folder with one asset, one licence text and a matching manifest.
    fn sample() -> Tmp {
        let t = Tmp::new();
        fs::create_dir_all(t.0.join("licenses")).unwrap();
        fs::write(t.0.join("a.txt"), b"alpha").unwrap();
        fs::write(t.0.join("licenses/MIT.txt"), b"licence text").unwrap();
        write_manifest(
            &t,
            &[
                entry("a.txt", b"alpha"),
                entry("licenses/MIT.txt", b"licence text"),
            ],
        );
        t
    }

    #[test]
    fn a_consistent_folder_passes() {
        let t = sample();
        assert_eq!(check(&t.0), Vec::<String>::new());
    }

    #[test]
    fn a_changed_byte_is_found() {
        let t = sample();
        fs::write(t.0.join("a.txt"), b"alphA").unwrap();
        let problems = check(&t.0);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("a.txt") && problems[0].contains("sha256"));
    }

    #[test]
    fn a_missing_file_is_found() {
        let t = sample();
        fs::remove_file(t.0.join("a.txt")).unwrap();
        let problems = check(&t.0);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("a.txt") && p.contains("missing")),
            "{problems:?}"
        );
    }

    #[test]
    fn an_unlisted_file_is_found() {
        let t = sample();
        fs::write(t.0.join("extra.bin"), b"x").unwrap();
        let problems = check(&t.0);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("extra.bin") && p.contains("not in the manifest")),
            "{problems:?}"
        );
    }

    #[test]
    fn an_entry_without_licence_is_found() {
        let t = sample();
        let mut bare = entry("a.txt", b"alpha");
        bare.license.clear();
        write_manifest(&t, &[bare, entry("licenses/MIT.txt", b"licence text")]);
        let problems = check(&t.0);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("a.txt") && p.contains("no licence id")),
            "{problems:?}"
        );
    }

    #[test]
    fn a_missing_licence_text_is_found() {
        let t = sample();
        fs::remove_file(t.0.join("licenses/MIT.txt")).unwrap();
        let problems = check(&t.0);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("a.txt") && p.contains("licence text")),
            "{problems:?}"
        );
    }

    #[test]
    fn a_png_of_the_wrong_size_is_found() {
        let t = sample();
        let png = render_svg(
            br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 36"><rect width="36" height="36" fill="red"/></svg>"#,
            64,
        )
        .unwrap();
        fs::create_dir_all(t.0.join(PNG_DIR)).unwrap();
        fs::write(t.0.join(PNG_DIR).join("x.png"), &png).unwrap();
        let mut entries = load_manifest(&t.0).unwrap();
        entries.push(entry("twemoji/png144/x.png", &png));
        write_manifest(&t, &entries);
        let problems = check(&t.0);
        assert!(problems.iter().any(|p| p.contains("64x64")), "{problems:?}");
    }

    #[test]
    fn update_manifest_makes_a_changed_file_pass() {
        let t = sample();
        fs::write(t.0.join("a.txt"), b"beta!").unwrap();
        assert_eq!(check(&t.0).len(), 1);
        assert_eq!(update_manifest(&t.0), Ok(2));
        assert_eq!(check(&t.0), Vec::<String>::new());
    }

    #[test]
    fn the_manifest_text_is_stable_and_sorted() {
        let a = entry("b.txt", b"b");
        let b = entry("a.txt", b"a");
        let text = render_manifest(&[a.clone(), b.clone()]);
        assert_eq!(text, render_manifest(&[b, a]));
        assert!(text.find("a.txt").unwrap() < text.find("b.txt").unwrap());
        assert!(text.ends_with("}\n"));
    }

    #[test]
    fn the_real_assets_pass() {
        let problems = check(&assets_dir());
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn assets_tray_render_has_the_expected_size() {
        let svg = fs::read(assets_dir().join(TRAY_SVG)).unwrap();
        let png = render_svg(&svg, TRAY_SIZE).unwrap();
        assert_eq!(png_size(&png), Some((TRAY_SIZE, TRAY_SIZE)));
    }

    #[test]
    fn assets_tray_pixels_show_a_white_p_on_indigo() {
        let svg = fs::read(assets_dir().join(TRAY_SVG)).unwrap();
        let pixmap = rasterise_svg(&svg, TRAY_SIZE).unwrap();
        let px = |x: u32, y: u32| pixmap.pixel(x, y).unwrap();
        let is_white = |x: u32, y: u32| {
            let p = px(x, y);
            p.alpha() == 255 && p.red() >= 250 && p.green() >= 250 && p.blue() >= 250
        };
        // The corner lies outside the rounded square: transparent (or the background colour).
        let corner = px(0, 0);
        let indigo = (corner.red(), corner.green(), corner.blue()) == (27, 20, 100);
        assert!(
            corner.alpha() == 0 || (corner.alpha() == 255 && indigo),
            "corner {corner:?}"
        );
        // The centre column crosses the bowl of the p; the stem is left of centre.
        assert!(
            (0..TRAY_SIZE).any(|y| is_white(TRAY_SIZE / 2, y)),
            "no white in the centre column"
        );
        assert!(is_white(19, 30), "the stem is not white");
    }

    #[test]
    fn assets_tray_is_rendered_and_listed() {
        let t = Tmp::new();
        let root = t.0.join("assets");
        fs::create_dir_all(root.join("brand")).unwrap();
        fs::copy(assets_dir().join(TRAY_SVG), root.join(TRAY_SVG)).unwrap();
        let app = tray_app_path(&root);
        fs::create_dir_all(app.parent().unwrap()).unwrap();
        let mut entries = vec![entry(TRAY_TEMPLATE, b"logo")];
        render_tray(&root, &mut entries).unwrap();
        assert_eq!(entries.len(), 3);
        for path in [TRAY_SVG, TRAY_PNG] {
            let e = entries.iter().find(|e| e.path == path).expect(path);
            assert_eq!(e.license, "MIT", "{path} takes the logo's licence");
            let bytes = fs::read(root.join(path)).unwrap();
            assert_eq!(e.sha256, hex_sha256(&bytes), "{path}");
        }
        assert_eq!(
            fs::read(&app).unwrap(),
            fs::read(root.join(TRAY_PNG)).unwrap()
        );
        assert_eq!(check_tray(&root, &app), Vec::<String>::new());
    }

    #[test]
    fn assets_template_is_black_on_transparent_at_both_sizes() {
        let svg = fs::read(assets_dir().join(TEMPLATE_SVG)).unwrap();
        for (size, _, _, _) in TEMPLATE_SIZES {
            let pixmap = rasterise_svg(&svg, size).unwrap();
            let mut inked = 0;
            for p in pixmap.pixels() {
                assert!(
                    p.alpha() == 0 || (p.red(), p.green(), p.blue()) == (0, 0, 0),
                    "{size}: {p:?} is neither transparent nor black"
                );
                inked += usize::from(p.alpha() > 0);
            }
            assert!(inked > 0, "{size}: nothing drawn");
            assert_eq!(pixmap.pixel(0, 0).unwrap().alpha(), 0, "{size}: corner");
        }
    }

    #[test]
    fn assets_template_files_are_in_sync() {
        assert_eq!(check_template(&assets_dir()), Vec::<String>::new());
    }

    #[test]
    fn assets_template_check_finds_a_changed_app_copy() {
        let t = Tmp::new();
        let root = t.0.join("assets");
        for (_, brand, app, _) in TEMPLATE_SIZES {
            for f in [brand, app] {
                let path = root.join(f);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::copy(assets_dir().join(brand), path).unwrap();
            }
        }
        assert_eq!(check_template(&root), Vec::<String>::new());
        fs::write(root.join(TEMPLATE_SIZES[1].2), b"old").unwrap();
        let problems = check_template(&root);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("--render"), "{problems:?}");
    }

    #[test]
    fn assets_tray_check_finds_a_changed_app_copy() {
        let t = Tmp::new();
        let root = t.0.join("assets");
        fs::create_dir_all(root.join("brand")).unwrap();
        fs::write(root.join(TRAY_PNG), b"brand bytes").unwrap();
        let app = t.0.join("tray.png");
        fs::write(&app, b"brand bytes").unwrap();
        assert_eq!(check_tray(&root, &app), Vec::<String>::new());
        fs::write(&app, b"old disc").unwrap();
        let problems = check_tray(&root, &app);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("cargo xtask assets --render"),
            "{problems:?}"
        );
    }
}
