//! Visual check of the six scenes, through the built binary (`plodo --snap`), without a display.
//!
//! This box paints on the CPU; the files in `snapshots/reference/` are screenshots of the old
//! app, so nothing here is byte equality. See `snapshots/README.md`.
//!
//! - every window scene renders at both content sizes: the asked size, not blank;
//! - `setup-3` and `session-live` against their reference: (a) boxes, (b) flat colours, (c) one
//!   whole-picture number (printed, no limit yet);
//! - `-- --ignored sheets` writes the review sheets into `snapshots/review/`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use plodo_ui::theme::T;
use serde_json::Value;

/// The five scenes that show the main window (the sixth, `overlay-burst`, is the overlay's).
const WINDOW_SCENES: [&str; 5] = [
    "setup-empty",
    "setup-3",
    "session-live",
    "session-reconnecting",
    "settings",
];
/// The two content sizes (plan 4.2).
const SIZES: [(u32, u32); 2] = [(382, 674), (400, 715)];
/// Edge boxes: pixels of slack; flat colours: levels of 255 of slack.
const EDGE_TOLERANCE: f64 = 2.0;
const ESTIMATE_TOLERANCE: f64 = 6.0;
const COLOUR_TOLERANCE: u8 = 2;

/// What differs from the reference and has not been fixed. A check that fails and is not listed
/// fails the test; a listed one that no longer fails fails it too (the list cannot rot).
/// Ids: `SCENE box KEY[#N]` and `SCENE colour NAME` (render against the token). The screenshot
/// against the token (`reference-colour`) is printed only: the tokens are the reference for colour.
const KNOWN_DIFFERENCES: &[(&str, &str)] = &[
    // CAPTURE: the screenshot of Setup starts 2.3 px of the old app's layout too low in the picture, i.e. its top 2.3 px
    // are cut off. Bulma 0.7.5 gives the tab bar `padding-top: 1rem` (`TabMenu.vue`), a link with `0.5em 1em`
    // padding, a 1.5 line height and a 1 px border: 14.667 + 7.333 + 22 + 7.333 + 1 = 52.3 px, and the UI has exactly
    // that. The screenshot's tab bar is 50 px, and the other screenshot's (session-live, with the id tag) is 51 px: for
    // the same CSS, so the captures differ from each other by 1 px. The label's ink agrees: the "S" of "Session" is 2 px
    // higher in the screenshot (rows 25 to 35, the UI's 27 to 37). Everything below the tab bar is derived from the
    // CSS (see `snapshots/README.md`) and agrees with the screenshot to 0.1 to 0.6 px once this 2.3 px is taken out, so
    // the setup boxes below that have an edge are 2.4 to 2.9 px off for this one reason. Not changed: no offset is added
    // to hit a number.
    (
        "setup-3 box tabs",
        "off by 2.3 px: the UI has [0.0, 0.0, 382.0, 52.3], the screenshot [0.0, 0.0, 382.0, 50.0]",
    ),
    (
        "setup-3 box content",
        "off by 2.3 px: the UI has [0.0, 52.3, 382.0, 637.3], the screenshot [0.0, 50.0, 382.0, 637.0]",
    ),
    (
        "setup-3 box setup-slot0",
        "off by 2.9 px: the UI has [47.8, 374.4, 119.4, 423.9], the screenshot [48.0, 372.0, 119.0, 421.0]",
    ),
    (
        "setup-3 box setup-slot1",
        "off by 2.9 px: the UI has [126.8, 374.4, 198.4, 423.9], the screenshot [127.0, 372.0, 198.0, 421.0]",
    ),
    (
        "setup-3 box setup-slot2",
        "off by 2.9 px: the UI has [205.7, 374.4, 277.3, 423.9], the screenshot [206.0, 372.0, 277.0, 421.0]",
    ),
    (
        "setup-3 box setup-reset",
        "off by 2.9 px: the UI has [284.7, 374.4, 334.2, 423.9], the screenshot [285.0, 372.0, 334.0, 421.0]",
    ),
    // Start session, two causes. (1) The crop above: the top edge is 2.9 px off (445.9 against 443.0). (2) The width: the
    // old CSS gives the play icon a `1.5em` box in the button (`.button .icon`: 33 px, with margins `calc(-0.375em - 1px)`
    // and `0.1875em`), which makes the button 205.1 px wide in the UI; the screenshot's is 200 px, so each of the left and
    // the right edge is 2.5 px off. The ink agrees with the screenshot to the pixel: the play glyph is 20 x 22 px at x 110
    // (the `setup-start-icon` box) and the label's ink runs from x 141 to x 267 in both. So the CSS model puts everything
    // where the screenshot has it except the two button edges, and the 5 px sit in the label's box, which Rune measures
    // wider than the browser did (room around the glyphs: the ink ends 3.5 px before the box in the UI). Not isolated
    // further, and the text measuring is not changed to hit a number. The x edges hide in this entry because entries are
    // by id: they stay 2.5 px off when the crop is taken out (Owner review 81).
    (
        "setup-3 box setup-start",
        "off by 2.9 px: the UI has [88.5, 445.9, 293.5, 495.4], the screenshot [91.0, 443.0, 291.0, 493.0]",
    ),
    // WIDEST OPTION: a Bulma `select` is as wide as its widest `option` (the browser sizes it so), with `padding-right:
    // 2.5em` for the arrow. The scene has one display, "Primary (2560x1440)": 137.8 px of text + 47.9 px = 185.7 px.
    // The screenshot's select is 196 px wide, so on the screenshot's machine an option was about 10.3 px longer than
    // the shown one (not visible in the picture). The right edge, the text's size and its distance from the left edge
    // of the select (10 px) agree; the left edge and with it the text are 10.7 and 12 px off.
    (
        "session-live box session-select-trigger",
        "off by 10.7 px: the UI has [181.7, 146.0, 366.3, 179.0], the screenshot [171.0, 145.0, 367.0, 178.0]",
    ),
    (
        "session-live box session-select-text",
        "off by 12.0 px: the UI has [192.0, 157.0, 329.0, 171.0], the screenshot [180.0, 156.0, 318.0, 170.0]",
    ),
];

// ---- the binary -------------------------------------------------------------------------------

fn work_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("plodo-snapshots");
    std::fs::create_dir_all(&dir).expect("work dir");
    dir
}

fn snapshots_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../snapshots")
}

fn plodo() -> Command {
    plodo_at(None)
}

/// The binary with the UI zoom forced to `zoom` (`None`: the platform's own).
fn plodo_at(zoom: Option<&str>) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_plodo"));
    // Nothing of the user's is read or written by a headless run; the folder is for safety.
    c.env("RUNE_PREFS_DIR", work_dir().join("prefs"));
    // The Windows CI runner has a software Direct3D adapter, on which a headless render came out mostly blank and
    // differed from run to run (first CI result, 2026-12-20). The pictures and the references are the CPU painter's, as
    // on Linux: ask for it.
    #[cfg(windows)]
    c.env("RUNE_CPU_FIRST", "only");
    if let Some(z) = zoom {
        c.env(plodo_app::view::ZOOM_ENV, z);
    }
    c
}

struct Render {
    png: PathBuf,
    image: Image,
    tree: Value,
}

fn render(scene: &str, size: (u32, u32)) -> Render {
    render_at(scene, size, None)
}

/// `render` at a forced UI zoom (the parity test: 1.0, the old app's size).
fn render_at(scene: &str, size: (u32, u32), zoom: Option<&str>) -> Render {
    let dir = work_dir();
    let stem = match zoom {
        Some(z) => format!("{scene}-{}x{}-z{z}", size.0, size.1),
        None => format!("{scene}-{}x{}", size.0, size.1),
    };
    let png = dir.join(format!("{stem}.png"));
    let tree = dir.join(format!("{stem}.json"));
    let out = plodo_at(zoom)
        .args(["--snap"])
        .arg(&png)
        .arg("--tree")
        .arg(&tree)
        .args(["--scene", scene, "--scale", "1", "--size"])
        .arg(format!("{}x{}", size.0, size.1))
        .output()
        .expect("the binary runs");
    assert!(
        out.status.success(),
        "{scene}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let image = Image::read(&png);
    let tree = serde_json::from_slice(&std::fs::read(&tree).expect("tree written")).expect("json");
    Render { png, image, tree }
}

// ---- pictures ---------------------------------------------------------------------------------

#[derive(Clone)]
struct Image {
    w: u32,
    h: u32,
    /// RGBA, row by row.
    px: Vec<u8>,
}

impl Image {
    fn new(w: u32, h: u32, fill: [u8; 3]) -> Self {
        let px = (0..w * h)
            .flat_map(|_| [fill[0], fill[1], fill[2], 255])
            .collect();
        Self { w, h, px }
    }

    fn read(path: &Path) -> Self {
        let mut reader = png::Decoder::new(std::io::BufReader::new(
            std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
        ))
        .read_info()
        .expect("a png");
        let mut buf = vec![0; reader.output_buffer_size().expect("size")];
        let info = reader.next_frame(&mut buf).expect("a frame");
        let (w, h) = (info.width, info.height);
        let data = &buf[..info.buffer_size()];
        let px = match info.color_type {
            png::ColorType::Rgba => data.to_vec(),
            png::ColorType::Rgb => data
                .chunks(3)
                .flat_map(|c| [c[0], c[1], c[2], 255])
                .collect(),
            other => panic!("unsupported colour type {other:?}"),
        };
        Self { w, h, px }
    }

    fn at(&self, x: i64, y: i64) -> [u8; 3] {
        let x = x.clamp(0, i64::from(self.w) - 1) as usize;
        let y = y.clamp(0, i64::from(self.h) - 1) as usize;
        let i = (y * self.w as usize + x) * 4;
        [self.px[i], self.px[i + 1], self.px[i + 2]]
    }

    fn set(&mut self, x: i64, y: i64, c: [u8; 3]) {
        if x < 0 || y < 0 || x >= i64::from(self.w) || y >= i64::from(self.h) {
            return;
        }
        let i = (y as usize * self.w as usize + x as usize) * 4;
        self.px[i..i + 3].copy_from_slice(&c);
    }

    fn blit(&mut self, src: &Image, x0: i64, y0: i64) {
        for y in 0..i64::from(src.h) {
            for x in 0..i64::from(src.w) {
                self.set(x0 + x, y0 + y, src.at(x, y));
            }
        }
    }

    fn write(&self, path: &Path) {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        let file = std::fs::File::create(path).expect("create png");
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), self.w, self.h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .expect("header")
            .write_image_data(&self.px)
            .expect("data");
    }

    /// The bounding box `[left, top, right, bottom]` of the pixels in `rect` that differ from
    /// the pixel at the rect's top-left corner by more than 20 (sum over the channels): the same
    /// rule the reference boxes were measured with.
    fn ink(&self, rect: [f64; 4]) -> Option<[f64; 4]> {
        let x0 = (rect[0].floor() as i64).clamp(0, i64::from(self.w));
        let y0 = (rect[1].floor() as i64).clamp(0, i64::from(self.h));
        let x1 = (rect[2].ceil() as i64).clamp(0, i64::from(self.w));
        let y1 = (rect[3].ceil() as i64).clamp(0, i64::from(self.h));
        let bg = self.at(x0, y0);
        let mut found: Option<[i64; 4]> = None;
        for y in y0..y1 {
            for x in x0..x1 {
                let c = self.at(x, y);
                let d: i32 = (0..3)
                    .map(|i| (i32::from(c[i]) - i32::from(bg[i])).abs())
                    .sum();
                if d > 20 {
                    let b = found.get_or_insert([x, y, x + 1, y + 1]);
                    b[0] = b[0].min(x);
                    b[1] = b[1].min(y);
                    b[2] = b[2].max(x + 1);
                    b[3] = b[3].max(y + 1);
                }
            }
        }
        found.map(|b| b.map(|v| v as f64))
    }

    fn blank(&self) -> bool {
        let first = &self.px[..4];
        self.px.chunks(4).filter(|p| *p != first).count() < 100
    }
}

/// Mean absolute difference per channel (0 to 1) and the share of pixels that differ by more
/// than 16 in some channel.
fn difference(a: &Image, b: &Image) -> (f64, f64) {
    assert_eq!((a.w, a.h), (b.w, b.h), "same size");
    let (mut sum, mut far) = (0u64, 0u64);
    for (p, q) in a.px.chunks(4).zip(b.px.chunks(4)) {
        let d: Vec<u64> = (0..3).map(|i| u64::from(p[i].abs_diff(q[i]))).collect();
        sum += d.iter().sum::<u64>();
        far += u64::from(d.iter().any(|&v| v > 16));
    }
    let n = f64::from(a.w) * f64::from(a.h);
    (sum as f64 / (n * 3.0 * 255.0), far as f64 / n)
}

// ---- the tree ---------------------------------------------------------------------------------

/// The `nth` element with `key`, as `[x, y, w, h]`.
fn find(tree: &Value, key: &str, nth: usize) -> Option<[f64; 4]> {
    let list = tree["elements"].as_array().expect("elements");
    let hit = list
        .iter()
        .filter(|e| e["key"].as_str() == Some(key))
        .nth(nth)?;
    let r: Vec<f64> = hit["rect"]
        .as_array()?
        .iter()
        .map(|v| v.as_f64().expect("number"))
        .collect();
    Some([r[0], r[1], r[2], r[3]])
}

fn edges(r: [f64; 4]) -> [f64; 4] {
    [r[0], r[1], r[0] + r[2], r[1] + r[3]]
}

fn token(name: &str) -> [u8; 3] {
    let c = &T.colors;
    let rgba = match name {
        "bg" => c.bg,
        "surface" => c.surface,
        "footer" => c.footer,
        "primary" => c.primary,
        "secondary" => c.secondary,
        "success" => c.success,
        other => panic!("unknown token {other}"),
    };
    let h = rgba.hex();
    [(h >> 16) as u8, (h >> 8) as u8, h as u8]
}

fn hex(s: &str) -> [u8; 3] {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).expect("hex");
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

fn close(a: [u8; 3], b: [u8; 3]) -> bool {
    (0..3).all(|i| a[i].abs_diff(b[i]) <= COLOUR_TOLERANCE)
}

fn rgb(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

// ---- the checks against a reference -----------------------------------------------------------

/// Every check that failed, as `(id, what)`.
fn check_reference(scene: &str) -> (Vec<(String, String)>, f64, f64) {
    let dir = snapshots_dir().join("reference");
    let boxes: Value = serde_json::from_slice(
        &std::fs::read(dir.join(format!("{scene}.boxes.json"))).expect("boxes file"),
    )
    .expect("json");
    let reference = Image::read(&dir.join(boxes["reference"].as_str().expect("reference")));
    let size = (reference.w, reference.h);
    assert_eq!(boxes["size"], serde_json::json!([size.0, size.1]));
    // The references are the old app at its own size: draw at zoom 1.0 whatever the platform's own zoom is.
    let shot = render_at(scene, size, Some("1"));
    let mut failed = Vec::new();

    for b in boxes["boxes"].as_array().expect("boxes") {
        let key = b["key"].as_str().expect("key");
        let nth = b["nth"].as_u64().unwrap_or(0) as usize;
        let id = if nth == 0 {
            format!("{scene} box {key}")
        } else {
            format!("{scene} box {key}#{nth}")
        };
        let want: Vec<f64> = b["rect"]
            .as_array()
            .expect("rect")
            .iter()
            .map(|v| v.as_f64().expect("number"))
            .collect();
        let want = edges([want[0], want[1], want[2], want[3]]);
        let tol = if b["measured"] == "edge" {
            EDGE_TOLERANCE
        } else {
            ESTIMATE_TOLERANCE
        };
        let Some(rect) = find(&shot.tree, key, nth) else {
            failed.push((id, "no such element in the tree".to_owned()));
            continue;
        };
        let got = if b["kind"] == "ink" {
            match shot.image.ink(edges(rect)) {
                Some(g) => g,
                None => {
                    failed.push((id, "nothing drawn in its rectangle".to_owned()));
                    continue;
                }
            }
        } else {
            edges(rect)
        };
        let off = (0..4).map(|i| (got[i] - want[i]).abs()).fold(0.0, f64::max);
        if off > tol {
            failed.push((
                id,
                format!("off by {off:.1} px (limit {tol}); got {got:.1?}, want {want:.1?}"),
            ));
        }
    }

    for c in boxes["colours"].as_array().expect("colours") {
        let name = c["name"].as_str().expect("name");
        let key = c["key"].as_str().expect("key");
        let nth = c["nth"].as_u64().unwrap_or(0) as usize;
        let tok = token(c["token"].as_str().expect("token"));
        let r = find(&shot.tree, key, nth).unwrap_or_else(|| panic!("{key} in the tree"));
        let (x, y) = if key == "root" {
            (5, 5)
        } else {
            ((r[0] + 5.0) as i64, (r[1] + r[3] / 2.0) as i64)
        };
        let got = shot.image.at(x, y);
        if !close(got, tok) {
            failed.push((
                format!("{scene} colour {name}"),
                format!("render {} at ({x}, {y}), token {}", rgb(got), rgb(tok)),
            ));
        }
        let refc = hex(c["reference"].as_str().expect("reference"));
        if !close(refc, tok) {
            // Information, never a failure: the screenshots were saved without a colour profile.
            println!(
                "INFO {scene} reference-colour {name}: screenshot {}, token {}",
                rgb(refc),
                rgb(tok)
            );
        }
    }

    let (mad, far) = difference(&shot.image, &reference);
    (failed, mad, far)
}

fn known(id: &str) -> bool {
    KNOWN_DIFFERENCES.iter().any(|(k, _)| *k == id)
}

// The references are the old app's screenshots. The UI was redesigned on 2026-12-20 (Liquid Glass bars, grouped lists,
// rounded cards, native emoji; PROGRESS.md D40), so they no longer describe it. Kept for the harness, not run.
#[test]
#[ignore = "the UI was redesigned (D40): the references show the old look"]
fn snapshots_references_match_within_the_known_differences() {
    let mut failed = Vec::new();
    for scene in ["setup-3", "session-live"] {
        let (fails, mad, far) = check_reference(scene);
        println!(
            "whole-picture difference {scene}: mean {mad:.4} per channel, {:.1} % of pixels differ by more than 16",
            far * 100.0
        );
        for (id, what) in &fails {
            println!("DIFFERENCE {id}: {what}");
        }
        failed.extend(fails);
    }
    let new: Vec<_> = failed.iter().filter(|(id, _)| !known(id)).collect();
    let gone: Vec<_> = KNOWN_DIFFERENCES
        .iter()
        .filter(|(k, _)| !failed.iter().any(|(id, _)| id == k))
        .collect();
    assert!(new.is_empty(), "differences not in the list: {new:#?}");
    assert!(
        gone.is_empty(),
        "listed differences that are gone (remove them): {gone:#?}"
    );
}

// ---- every window scene at both sizes ---------------------------------------------------------

#[test]
fn snapshots_every_window_scene_renders_at_both_sizes() {
    for scene in WINDOW_SCENES {
        for size in SIZES {
            let shot = render(scene, size);
            assert_eq!(
                (shot.image.w, shot.image.h),
                size,
                "{scene}: size of {}",
                shot.png.display()
            );
            assert!(!shot.image.blank(), "{scene} at {size:?} is blank");
            assert!(find(&shot.tree, "root", 0).is_some(), "{scene}: root");
        }
    }
}

/// In the picture the binary makes (not in a headless runtime): per scene and size the content fills the window with the
/// tab bar and the footer floating over it, the slots of Setup stand in one row above Start session, the cards of a session do not
/// overlap, and the content that runs under the footer is the scroll view's (it reaches no further than the view).
#[test]
fn snapshots_layout_has_no_overlap_in_any_scene() {
    let apart = |a: [f64; 4], b: [f64; 4]| a[1] + a[3] <= b[1] + 0.5 || b[1] + b[3] <= a[1] + 0.5;
    for scene in WINDOW_SCENES {
        for size in SIZES {
            let at = format!("{scene} at {size:?}");
            let t = render(scene, size).tree;
            let get = |k: &str| find(&t, k, 0).unwrap_or_else(|| panic!("{at}: no {k}"));
            let (tabs, content, footer) = (get("tabs"), get("content"), get("footer"));
            // The view is laid out in the window's points divided by its page zoom.
            let window_h = f64::from(size.1) / f64::from(plodo_app::view::UI_ZOOM);
            assert!(
                content[1].abs() < 0.5 && (content[1] + content[3] - window_h).abs() < 0.5,
                "{at}: the content fills the window"
            );
            assert!(tabs[1].abs() < 0.5, "{at}: the tab bar floats at the top");
            assert!(
                (footer[1] + footer[3] - (window_h - 10.0)).abs() < 0.5,
                "{at}: the footer floats 10 points above the window's end"
            );
            assert!(footer[1] > tabs[1] + tabs[3], "{at}: the bars do not meet");
            if scene.starts_with("setup") {
                let row = get("setup-slots");
                let slots = ["setup-slot0", "setup-slot1", "setup-slot2"].map(get);
                for s in slots {
                    assert!(
                        (s[1] - row[1]).abs() < 0.5 && s[3] <= row[3] + 0.5,
                        "{at}: slots in one row {s:?} {row:?}"
                    );
                }
                assert!(
                    apart(row, get("setup-start")),
                    "{at}: Start is under the slots"
                );
            }
            if scene.starts_with("session") {
                for i in 0..2 {
                    let (a, b) = (
                        get(&format!("session-card{i}")),
                        get(&format!("session-card{}", i + 1)),
                    );
                    assert!(apart(a, b), "{at}: card {i} and the next");
                }
                let end = get("session-end");
                assert!(
                    apart(end, get("session-card0")),
                    "{at}: End session over the cards"
                );
            }
        }
    }
}

#[test]
fn snapshots_same_scene_twice_gives_the_same_picture() {
    let a = render("session-live", SIZES[0]);
    let b = render("session-live", SIZES[0]);
    assert!(a.image.px == b.image.px, "two runs differ");
}

#[test]
fn snapshots_reference_boxes_files_are_marked_inferred_and_measured() {
    let dir = snapshots_dir().join("reference");
    for scene in ["setup-3", "session-live"] {
        let boxes: Value = serde_json::from_slice(
            &std::fs::read(dir.join(format!("{scene}.boxes.json"))).expect("boxes file"),
        )
        .expect("json");
        let kinds: BTreeMap<&str, usize> =
            boxes["boxes"]
                .as_array()
                .expect("boxes")
                .iter()
                .fold(BTreeMap::new(), |mut m, b| {
                    *m.entry(b["measured"].as_str().expect("measured"))
                        .or_default() += 1;
                    m
                });
        assert!(
            kinds.keys().all(|k| *k == "edge" || *k == "estimate"),
            "{kinds:?}"
        );
        assert!(kinds.contains_key("edge") && kinds.contains_key("estimate"));
        println!("{scene}: {kinds:?}");
    }
}

// ---- the review sheets ------------------------------------------------------------------------

/// A 3x5 font: letters, digits, hyphen. Each glyph is five rows of three bits.
fn glyph(c: char) -> [u8; 5] {
    match c {
        'a' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'b' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'c' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'd' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'e' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'f' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'g' => [0b011, 0b100, 0b101, 0b101, 0b011],
        'h' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'i' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'j' => [0b001, 0b001, 0b001, 0b101, 0b010],
        'k' => [0b101, 0b101, 0b110, 0b101, 0b101],
        'l' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'm' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'n' => [0b110, 0b101, 0b101, 0b101, 0b101],
        'o' => [0b010, 0b101, 0b101, 0b101, 0b010],
        'p' => [0b110, 0b101, 0b110, 0b100, 0b100],
        'q' => [0b010, 0b101, 0b101, 0b111, 0b011],
        'r' => [0b110, 0b101, 0b110, 0b101, 0b101],
        's' => [0b011, 0b100, 0b010, 0b001, 0b110],
        't' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'u' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'v' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'w' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'x' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b110, 0b001, 0b010, 0b100, 0b111],
        '3' => [0b110, 0b001, 0b010, 0b001, 0b110],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b110, 0b001, 0b110],
        '6' => [0b011, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b110],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        _ => [0; 5],
    }
}

/// A band of height 24 with `text` (3x5 font, scale 3) on white.
fn label(w: u32, text: &str) -> Image {
    let mut band = Image::new(w, 24, [255, 255, 255]);
    let mut x = 6;
    for ch in text.to_lowercase().chars() {
        for (row, bits) in glyph(ch).iter().enumerate() {
            for col in 0..3 {
                if bits >> (2 - col) & 1 == 1 {
                    for dy in 0..3 {
                        for dx in 0..3 {
                            band.set(x + col * 3 + dx, 4 + row as i64 * 3 + dy, [30, 30, 30]);
                        }
                    }
                }
            }
        }
        x += 12;
    }
    band
}

/// Pictures side by side, each under its label, on grey with a 8 px gutter.
fn side_by_side(items: &[(&str, &Image)]) -> Image {
    let w: u32 = items.iter().map(|(_, i)| i.w + 8).sum::<u32>() + 8;
    let h: u32 = items.iter().map(|(_, i)| i.h).max().unwrap_or(0) + 24 + 16;
    let mut sheet = Image::new(w, h, [200, 200, 200]);
    let mut x = 8;
    for (name, img) in items {
        sheet.blit(&label(img.w, name), x, 8);
        sheet.blit(img, x, 8 + 24);
        x += i64::from(img.w) + 8;
    }
    sheet
}

#[test]
#[ignore = "writes the review sheets into snapshots/review/; run once, by hand"]
fn sheets() {
    let out = snapshots_dir().join("review");
    let reference = snapshots_dir().join("reference");
    let mut written = Vec::new();

    // Each reference against the render, same scale.
    for (scene, file) in [
        ("setup-3", "setup-3.png"),
        ("session-live", "session-live.png"),
    ] {
        let want = Image::read(&reference.join(file));
        let got = render(scene, (want.w, want.h)).image;
        let sheet = side_by_side(&[
            (&format!("reference {scene}"), &want),
            (&format!("render {scene}"), &got),
        ]);
        let path = out.join(format!("compare-{scene}.png"));
        sheet.write(&path);
        written.push(path);
    }

    // The five window scenes, one sheet per content size.
    for size in SIZES {
        let shots: Vec<(String, Image)> = WINDOW_SCENES
            .iter()
            .map(|s| ((*s).to_owned(), render(s, size).image))
            .collect();
        let items: Vec<(&str, &Image)> = shots.iter().map(|(n, i)| (n.as_str(), i)).collect();
        let path = out.join(format!("scenes-{}x{}.png", size.0, size.1));
        side_by_side(&items).write(&path);
        written.push(path);
    }

    // The overlay: frames of `overlay-burst` at fixed times, joined by Rune's own `--strip`.
    let strip = out.join("overlay-burst-strip.png");
    std::fs::create_dir_all(&out).expect("review folder");
    let run = plodo()
        .args(["--window", "plodo-celebration", "--scene", "overlay-burst"])
        .args(["--size", "1280x720", "--scale", "0.25", "--fps", "4"])
        .args(["--frames", "12", "--cols", "4", "--strip"])
        .arg(&strip)
        .output()
        .expect("the binary runs");
    assert!(
        run.status.success() && strip.exists(),
        "overlay strip: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    written.push(strip);

    let mut list = String::new();
    for p in &written {
        let size = std::fs::metadata(p).map_or(0, |m| m.len());
        writeln!(list, "{} ({size} bytes)", p.display()).expect("string");
    }
    println!("sheets written:\n{list}");
    assert!(written.len() >= 5);
}

// ---- no label overlaps another or leaves the window, at any window size ---------------------------

/// Window sizes from small to large: the layout is width-driven, so labels must hold at other widths too.
const ADAPTIVE_SIZES: [(u32, u32); 5] =
    [(320, 560), (354, 634), (400, 715), (520, 860), (700, 900)];

#[test]
fn snapshots_no_label_overlaps_another_or_leaves_the_window() {
    let overlap = |a: [f64; 4], b: [f64; 4]| {
        a[0] + a[2] > b[0] + 1.0
            && b[0] + b[2] > a[0] + 1.0
            && a[1] + a[3] > b[1] + 1.0
            && b[1] + b[3] > a[1] + 1.0
    };
    let mut problems = Vec::new();
    for scene in WINDOW_SCENES {
        for size in ADAPTIVE_SIZES {
            let at = format!("{scene} at {size:?}");
            let t = render(scene, size).tree;
            let view_w = t["viewport"][0].as_f64().expect("viewport width");
            let content = find(&t, "content", 0).expect("content");
            // What shows between the floating bars: the area content is read in at rest.
            let (tabs, footer) = (
                find(&t, "tabs", 0).expect("tabs"),
                find(&t, "footer", 0).expect("footer"),
            );
            let content = [
                content[0],
                tabs[1] + tabs[3],
                content[2],
                footer[1] - (tabs[1] + tabs[3]),
            ];
            // (text, rect clipped to the scrolling content where the text lives in it)
            let mut labels: Vec<(String, [f64; 4])> = Vec::new();
            for e in t["elements"].as_array().expect("elements") {
                let text = e["text"].as_str().unwrap_or("");
                if e["role"].as_str() != Some("text") || text.trim().is_empty() {
                    continue;
                }
                let r: Vec<f64> = e["rect"]
                    .as_array()
                    .expect("rect")
                    .iter()
                    .map(|v| v.as_f64().expect("n"))
                    .collect();
                let mut rect = [r[0], r[1], r[2], r[3]];
                if e["path"].as_str().unwrap_or("").starts_with("root/content") {
                    // Scrolled content is clipped by its viewport: only what shows can overlap.
                    let (x1, y1) = (
                        (rect[0] + rect[2]).min(content[0] + content[2]),
                        (rect[1] + rect[3]).min(content[1] + content[3]),
                    );
                    rect = [
                        rect[0].max(content[0]),
                        rect[1].max(content[1]),
                        (x1 - rect[0].max(content[0])).max(0.0),
                        (y1 - rect[1].max(content[1])).max(0.0),
                    ];
                    if rect[2] <= 0.0 || rect[3] <= 0.0 {
                        continue;
                    }
                }
                if rect[0] < -0.5 || rect[0] + rect[2] > view_w + 0.5 {
                    problems.push(format!(
                        "{at}: \"{text}\" leaves the window {rect:?} (width {view_w})"
                    ));
                }
                labels.push((text.to_string(), rect));
            }
            for (i, (ta, ra)) in labels.iter().enumerate() {
                for (tb, rb) in &labels[i + 1..] {
                    if overlap(*ra, *rb) {
                        problems.push(format!("{at}: \"{ta}\" {ra:?} overlaps \"{tb}\" {rb:?}"));
                    }
                }
            }
        }
    }
    assert!(
        problems.is_empty(),
        "{} problems:\n{}",
        problems.len(),
        problems.join("\n")
    );
}
