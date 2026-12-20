//! The accessibility tree of every control (plan section 9.7: the table of 15 rows and the six
//! requirements; section 10.1: the `--tree` assertions).
//!
//! Two views of the same app are checked:
//! - the built binary, `plodo --tree OUT.json --scene NAME --size 382x674 --frames 1`: its JSON holds
//!   every element with `role`, `label`, `help` (the tooltip), `focusable` and `expanded`, and no
//!   more (no selected, checked, disabled, popup or live-region state);
//! - the app in process (`build_app().headless_runtime`): Rune's accessibility tree
//!   (`Runtime::accessibility_json`: `role`, `name`, `description` = the tooltip, `hasPopup`,
//!   `states`, `actions`) and `Runtime::elements()`, for those states and for the states no scene
//!   poses (the open dropdown, the overlay).
//!
//! The expected strings are the plan's table, not the product code. A row the app does not meet is
//! listed in `KNOWN_GAPS`; its test asserts that the gap is still there, so that the list is
//! corrected when the UI is fixed.

use std::collections::HashMap;
use std::process::Command;
use std::sync::Mutex;

use plodo_app::scenes::SCENES;
use plodo_core::app::{Intent, State, apply};
use plodo_core::emoji::PALETTE;
use rune::rune_json::{self, Value};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

const SIZE: (f32, f32) = (382.0, 674.0);
const WINDOW_SCENES: [&str; 5] = [
    "setup-empty",
    "setup-3",
    "session-live",
    "session-reconnecting",
    "settings",
];

// OPEN: each line is a place where the app differs from the plan's table 9.7. The test of that
// name asserts the difference, not the table; fix the UI, then delete the line and the assertion.
/// (test name, what is wrong).
const KNOWN_GAPS: &[(&str, &str)] = &[];

fn is_gap(test: &str) -> bool {
    KNOWN_GAPS.iter().any(|(t, _)| *t == test)
}

// ---- the tree, from the binary ----------------------------------------------------------------

/// One element of `--tree` output.
#[derive(Clone, Debug)]
struct Bin {
    key: Option<String>,
    role: String,
    label: Option<String>,
    help: Option<String>,
    focusable: bool,
}

fn text(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

type BinCache = Mutex<Option<HashMap<String, Vec<Bin>>>>;
static BIN: BinCache = Mutex::new(None);

/// The tree of a scene from the built binary (run once per scene).
fn binary_tree(scene: &str) -> Vec<Bin> {
    let mut cache = BIN.lock().unwrap_or_else(|e| e.into_inner());
    let cache = cache.get_or_insert_with(HashMap::new);
    if let Some(t) = cache.get(scene) {
        return t.clone();
    }
    let out = std::env::temp_dir().join(format!("plodo-tree-{}-{scene}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_plodo"))
        .arg("--tree")
        .arg(&out)
        .args(["--scene", scene, "--size", "382x674", "--frames", "1"])
        .output()
        .expect("the binary runs");
    assert!(status.status.success(), "plodo --tree failed for {scene}");
    let json = std::fs::read_to_string(&out).expect("the tree file");
    std::fs::remove_file(&out).ok();
    let doc = rune_json::parse_owned(&json).expect("the tree is JSON");
    let elements = doc["elements"].as_array().expect("elements array");
    let tree: Vec<Bin> = elements
        .iter()
        .map(|e| Bin {
            key: text(&e["key"]),
            role: text(&e["role"]).unwrap_or_default(),
            label: text(&e["label"]),
            help: text(&e["help"]),
            focusable: e["focusable"].as_bool().unwrap_or(false),
        })
        .collect();
    cache.insert(scene.to_owned(), tree.clone());
    tree
}

/// The element `key` of a binary tree.
fn bin<'a>(tree: &'a [Bin], key: &str) -> &'a Bin {
    tree.iter()
        .find(|b| b.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("no element {key} in the --tree output"))
}

// ---- the tree, in process ---------------------------------------------------------------------

/// One node of Rune's accessibility tree.
#[derive(Clone, Debug)]
struct Node {
    key: Option<String>,
    role: String,
    name: Option<String>,
    tooltip: Option<String>,
    popup: Option<String>,
    states: Vec<String>,
    actions: Vec<String>,
}

impl Node {
    fn has(&self, state: &str) -> bool {
        self.states.iter().any(|s| s == state)
    }
    fn can(&self, action: &str) -> bool {
        self.actions.iter().any(|s| s == action)
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().filter_map(text).collect())
        .unwrap_or_default()
}

fn flatten(v: &Value, out: &mut Vec<Node>) {
    out.push(Node {
        key: text(&v["key"]),
        role: text(&v["role"]).unwrap_or_default(),
        name: text(&v["name"]),
        tooltip: text(&v["description"]),
        popup: text(&v["hasPopup"]),
        states: strings(&v["states"]),
        actions: strings(&v["actions"]),
    });
    if let Some(children) = v["children"].as_array() {
        for c in children {
            flatten(c, out);
        }
    }
}

/// The app in process, in a pose, after a few frames.
fn runtime(pose: impl FnOnce(&mut State)) -> Runtime<State> {
    let mut rt = plodo_app::build_app().headless_runtime(SIZE, Env::new(true, 1.0));
    rt.frame(0.0);
    pose(&mut rt.state);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    rt
}

fn scene_pose(name: &str) -> fn(&mut State) {
    SCENES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, f)| *f)
        .unwrap_or_else(|| panic!("no scene {name}"))
}

fn scene(name: &str) -> Runtime<State> {
    runtime(scene_pose(name))
}

fn nodes<T: 'static>(rt: &Runtime<T>) -> Vec<Node> {
    let mut out = Vec::new();
    flatten(&rt.accessibility_json(), &mut out);
    out
}

fn node<'a>(tree: &'a [Node], key: &str) -> &'a Node {
    node_opt(tree, key).unwrap_or_else(|| panic!("no node {key} in the accessibility tree"))
}

fn node_opt<'a>(tree: &'a [Node], key: &str) -> Option<&'a Node> {
    tree.iter().find(|n| n.key.as_deref() == Some(key))
}

fn emoji_names() -> Vec<&'static str> {
    PALETTE.iter().map(|e| e.name).collect()
}

/// `Some(name)` when `s` is `prefix` + an emoji name of the palette.
fn after_prefix<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let name = s.strip_prefix(prefix)?;
    emoji_names().contains(&name).then_some(name)
}

/// One table row: role (any of the given), name and tooltip, in both views.
#[track_caller]
fn check_row(
    scene_name: &str,
    key: &str,
    roles: &[&str],
    name: &str,
    tooltip: Option<&str>,
) -> Node {
    let rt = scene(scene_name);
    let tree = nodes(&rt);
    let n = node(&tree, key).clone();
    assert!(
        roles.contains(&n.role.as_str()),
        "{scene_name}/{key}: role {} not in {roles:?}",
        n.role
    );
    assert_eq!(n.name.as_deref(), Some(name), "{scene_name}/{key}: name");
    // Rune's tree leaves the description out when it equals the name ("Start over"): the tooltip
    // is read from the element list, where `help` is the `El::help` text.
    let help = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.help);
    assert_eq!(help.as_deref(), tooltip, "{scene_name}/{key}: tooltip");
    assert!(
        n.tooltip.is_none() || n.tooltip.as_deref() == tooltip,
        "{scene_name}/{key}: description {:?}",
        n.tooltip
    );
    // The binary says the same where its JSON has the field.
    let b = binary_tree(scene_name);
    let b = bin(&b, key);
    assert_eq!(
        b.label.as_deref(),
        Some(name),
        "--tree {scene_name}/{key}: label"
    );
    assert_eq!(
        b.help.as_deref(),
        tooltip,
        "--tree {scene_name}/{key}: help"
    );
    n
}

// ---- keys -------------------------------------------------------------------------------------

fn press(rt: &mut Runtime<State>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(1.0 / 60.0);
}

fn focused(rt: &Runtime<State>) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.focused)
        .and_then(|e| e.key)
}

// ---- row 1: the tabs --------------------------------------------------------------------------

#[test]
fn tree_tabs() {
    // The tablist and its two tabs; the active one is selected.
    for (scene_name, active, other) in [
        ("setup-empty", "tabs-session", "tabs-settings"),
        ("session-live", "tabs-session", "tabs-settings"),
        ("settings", "tabs-settings", "tabs-session"),
    ] {
        let rt = scene(scene_name);
        let tree = nodes(&rt);
        assert_eq!(node(&tree, "tabs").role, "tab-list", "{scene_name}");
        for (key, name) in [("tabs-session", "Session"), ("tabs-settings", "Settings")] {
            let n = node(&tree, key);
            assert_eq!(n.role, "tab", "{scene_name}/{key}");
            assert_eq!(n.name.as_deref(), Some(name), "{scene_name}/{key}");
            assert_eq!(n.tooltip, None, "{scene_name}/{key}: no tooltip");
        }
        assert!(
            node(&tree, active).has("selected"),
            "{scene_name}: {active}"
        );
        assert!(
            node(&tree, other).has("unselected") && !node(&tree, other).has("selected"),
            "{scene_name}: {other}"
        );
        let b = binary_tree(scene_name);
        assert_eq!(bin(&b, "tabs").role, "tablist");
        assert_eq!(bin(&b, "tabs-session").role, "tab");
        assert_eq!(bin(&b, "tabs-session").label.as_deref(), Some("Session"));
        assert_eq!(bin(&b, "tabs-settings").label.as_deref(), Some("Settings"));
    }
}

// ---- rows 2 and 3: the option slots and the dropdown -------------------------------------------

#[test]
fn tree_option_slot_empty() {
    for (n, key) in ["setup-slot0", "setup-slot1", "setup-slot2"]
        .iter()
        .enumerate()
    {
        let name = format!("Choose reaction {}", n + 1);
        let node = check_row("setup-empty", key, &["button"], &name, None);
        assert_eq!(node.popup.as_deref(), Some("menu"), "{key}: has a popup");
        assert!(node.has("collapsed"), "{key}: closed");
    }
}

#[test]
fn tree_option_slot_chosen() {
    let rt = scene("setup-3");
    let tree = nodes(&rt);
    let b = binary_tree("setup-3");
    for key in ["setup-slot0", "setup-slot1", "setup-slot2"] {
        let n = node(&tree, key);
        assert_eq!(n.role, "button", "{key}");
        let emoji = after_prefix(n.name.as_deref().unwrap_or(""), "Remove ")
            .unwrap_or_else(|| panic!("{key}: name {:?} is not `Remove <emoji name>`", n.name));
        assert_eq!(n.tooltip, None, "{key}");
        assert_eq!(n.popup, None, "{key}: a chosen slot has no popup");
        assert_eq!(
            bin(&b, key).label.as_deref(),
            Some(format!("Remove {emoji}").as_str())
        );
        assert_eq!(bin(&b, key).role, "button");
    }
}

#[test]
fn tree_dropdown_item() {
    // No scene poses an open dropdown: open it in process.
    let rt = runtime(|s| {
        *s = State::new();
        apply(s, Intent::OpenDropdown(1));
    });
    let tree = nodes(&rt);
    let items: Vec<&Node> = tree.iter().filter(|n| n.role == "menu-item").collect();
    let names: Vec<&str> = items.iter().filter_map(|n| n.name.as_deref()).collect();
    assert_eq!(
        names,
        emoji_names(),
        "one menu item per palette emoji, by name"
    );
    for n in &items {
        assert_eq!(n.tooltip, None);
        assert!(
            n.can("click") && n.can("focus"),
            "{:?} is reachable",
            n.name
        );
    }
    // The trigger knows that its popup is open.
    let trigger = node(&tree, "setup-slot1");
    assert!(trigger.has("expanded"), "the slot is expanded");
    assert_eq!(trigger.popup.as_deref(), Some("menu"));
    // In the element list the items are `menuitem`.
    let roles: Vec<&str> = rt
        .elements()
        .into_iter()
        .filter(|e| {
            e.key
                .as_deref()
                .is_some_and(|k| k.starts_with("setup-menu-row"))
        })
        .map(|e| e.role)
        .collect();
    assert_eq!(roles, vec!["menuitem"; 8]);
}

// ---- rows 4 and 5: reset and start ------------------------------------------------------------

#[test]
fn tree_reset() {
    check_row(
        "setup-3",
        "setup-reset",
        &["button"],
        "Start over",
        Some("Start over"),
    );
}

#[test]
fn tree_start_session() {
    // Rune names a button that Return activates `default-button`: a button for AT.
    let roles = ["button", "default-button"];
    let on = check_row("setup-3", "setup-start", &roles, "Start session", None);
    assert!(!on.has("disabled"), "setup-3: Start session is enabled");
    let off = check_row("setup-empty", "setup-start", &roles, "Start session", None);
    assert!(
        off.has("disabled"),
        "setup-empty: Start session is reported disabled"
    );
    let rt = scene("setup-empty");
    let start = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("setup-start"))
        .expect("start");
    assert!(
        start.disabled && !start.focusable,
        "disabled and not focusable"
    );
}

// ---- rows 6 and 7: the session id and the browser ---------------------------------------------

#[test]
fn tree_session_id_button() {
    for scene_name in ["session-live", "session-reconnecting"] {
        let id_name = {
            let tree = nodes(&scene(scene_name));
            node(&tree, "session-group-id").name.clone().expect("name")
        };
        assert!(
            id_name.starts_with("Copy session ID ") && id_name.len() > "Copy session ID ".len(),
            "{id_name}"
        );
        for key in ["session-group-id", "session-group-copy"] {
            check_row(
                scene_name,
                key,
                &["button"],
                &id_name,
                Some("Copy to clipboard"),
            );
        }
    }
}

#[test]
fn tree_open_in_browser() {
    check_row(
        "session-live",
        "session-group-open",
        &["button", "link"],
        "Open session in browser",
        Some("Open in browser"),
    );
}

// ---- rows 8 to 10: select, switch, end --------------------------------------------------------

#[test]
fn tree_display_select() {
    for (scene_name, key) in [
        ("session-live", "session-select-trigger"),
        ("settings", "settings-select-trigger"),
    ] {
        let n = check_row(scene_name, key, &["combo-box"], "Celebration screen", None);
        assert_eq!(
            n.popup.as_deref(),
            Some("listbox"),
            "{scene_name}: listbox popup"
        );
        assert!(n.has("collapsed"), "{scene_name}: closed");
        assert_eq!(
            bin(&binary_tree(scene_name), key).role,
            "combobox",
            "--tree {scene_name}"
        );
    }
}

#[test]
fn tree_show_celebration_switch() {
    check_row(
        "session-live",
        "session-switch",
        &["switch"],
        "Show celebration",
        Some("Toggle celebration on screen"),
    );
    // The checked state, both ways.
    for celebrate in [true, false] {
        let rt = runtime(|s| {
            scene_pose("session-live")(s);
            apply(s, Intent::SetCelebrate(celebrate));
        });
        let n = node(&nodes(&rt), "session-switch").clone();
        let (yes, no) = if celebrate {
            ("checked", "unchecked")
        } else {
            ("unchecked", "checked")
        };
        assert!(
            n.has(yes) && !n.has(no),
            "celebrate={celebrate}: {:?}",
            n.states
        );
    }
}

#[test]
fn tree_end_session() {
    check_row(
        "session-live",
        "session-end",
        &["button"],
        "End session",
        None,
    );
}

// ---- rows 11 to 13: stat card, status pill, reconnect -----------------------------------------

/// `session-card0`, `session-card1`, ... (not their container `session-cards`).
fn is_card(key: &str) -> bool {
    key.strip_prefix("session-card")
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

#[test]
fn tree_stat_card() {
    for scene_name in ["session-live", "session-reconnecting"] {
        let tree = nodes(&scene(scene_name));
        let cards: Vec<&Node> = tree
            .iter()
            .filter(|n| n.key.as_deref().is_some_and(is_card))
            .collect();
        assert!(!cards.is_empty(), "{scene_name}: cards");
        for c in cards {
            assert_eq!(c.role, "group", "{scene_name}");
            let name = c.name.as_deref().expect("card name");
            // "<emoji name>: rate N per minute, total M"
            let (emoji, rest) = name
                .split_once(": rate ")
                .unwrap_or_else(|| panic!("{name}"));
            assert!(emoji_names().contains(&emoji), "{name}: emoji name");
            let (rate, total) = rest
                .split_once(" per minute, total ")
                .unwrap_or_else(|| panic!("{name}"));
            for (what, n) in [("rate", rate), ("total", total)] {
                assert!(
                    !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()),
                    "{name}: {what}"
                );
            }
            assert!(
                c.has("live-polite"),
                "{name}: polite live region, got {:?}",
                c.states
            );
            assert_eq!(c.tooltip, None, "{name}");
        }
        // The same names in the binary's output.
        let named = binary_tree(scene_name)
            .iter()
            .filter(|e| e.key.as_deref().is_some_and(is_card))
            .filter(|e| {
                e.role == "group" && e.label.as_deref().is_some_and(|l| l.contains(": rate "))
            })
            .count();
        assert!(named >= 1, "--tree {scene_name}: stat cards named");
    }
}

#[test]
fn tree_status_pill() {
    // The accessible name has no seconds, by decision; the text on screen does.
    for (scene_name, name) in [
        ("setup-empty", "Ready"),
        ("session-live", "Connected"),
        ("session-reconnecting", "Reconnecting"),
    ] {
        let n = check_row(scene_name, "pill", &["status"], name, None);
        assert!(
            n.has("live-polite"),
            "{scene_name}: the pill is a polite live region"
        );
    }
}

#[test]
fn tree_reconnect() {
    // The button shows whenever a session exists (plan line 110, decision B9): connected and reconnecting.
    for scene_name in ["session-live", "session-reconnecting"] {
        check_row(
            scene_name,
            "pill-reconnect",
            &["button"],
            "Reconnect",
            Some("Reconnect"),
        );
    }
    for scene_name in ["setup-empty", "setup-3", "settings"] {
        assert!(
            node_opt(&nodes(&scene(scene_name)), "pill-reconnect").is_none(),
            "{scene_name}: no Reconnect without a session"
        );
    }
}

// ---- row 14: the links ------------------------------------------------------------------------

/// The app's four links (plan row 14): each has the role `link`, its text as name, and takes focus.
/// Setup has `supporting` (PayPal) and `https://www.plodo.io`; Settings has `Open issue` and
/// `open source` (GitHub).
const LINKS: [(&str, &str); 4] = [
    ("setup-empty", "supporting"),
    ("setup-empty", "https://www.plodo.io"),
    ("settings", "Open issue"),
    ("settings", "open source"),
];

#[test]
fn tree_links() {
    assert!(!is_gap("tree_links"));
    for (scene_name, link) in LINKS {
        let tree = nodes(&scene(scene_name));
        let found: Vec<&Node> = tree
            .iter()
            .filter(|n| n.role == "link" && n.name.as_deref() == Some(link))
            .collect();
        assert_eq!(found.len(), 1, "{scene_name}: link {link:?}");
        assert!(found[0].can("focus"), "{scene_name}: {link:?} takes focus");
        let b = binary_tree(scene_name);
        let e: Vec<&Bin> = b
            .iter()
            .filter(|e| e.role == "link" && e.label.as_deref() == Some(link))
            .collect();
        assert_eq!(e.len(), 1, "--tree {scene_name}: link {link:?}");
        assert!(e[0].focusable, "--tree {scene_name}: {link:?} focusable");
    }
}

#[test]
fn tree_links_settings_links() {
    assert!(!is_gap("tree_links_settings_links"));
    let names = |scene_name: &str| -> Vec<String> {
        let mut v: Vec<String> = nodes(&scene(scene_name))
            .iter()
            .filter(|n| n.role == "link")
            .filter_map(|n| n.name.clone())
            .collect();
        v.sort();
        v
    };
    assert_eq!(names("settings"), ["Open issue", "open source"]);
    assert_eq!(names("setup-empty"), ["https://www.plodo.io", "supporting"]);
}

// ---- requirement 1: every control is named; Tab order is visual order --------------------------

#[test]
fn tree_every_control_is_named() {
    const CONTROL: [&str; 6] = ["button", "tab", "switch", "combobox", "link", "menuitem"];
    for scene_name in WINDOW_SCENES {
        let rt = scene(scene_name);
        let tree = nodes(&rt);
        let mut controls = 0;
        for e in rt.elements().into_iter().filter(|e| !e.exiting) {
            if !(e.focusable || CONTROL.contains(&e.role)) {
                continue;
            }
            controls += 1;
            assert!(
                !e.role.is_empty() && e.role != "group",
                "{scene_name}: {:?} has no role",
                e.key
            );
            let name = e.accessible_name.as_deref().unwrap_or("");
            assert!(
                !name.trim().is_empty(),
                "{scene_name}: {:?} ({}) has no name",
                e.key,
                e.role
            );
        }
        assert!(
            controls >= 3,
            "{scene_name}: only {controls} controls found"
        );
        // The same in Rune's tree: the nodes that take the focus action have a name.
        for n in tree.iter().filter(|n| n.can("focus")) {
            assert!(
                n.name.as_deref().is_some_and(|s| !s.trim().is_empty()),
                "{scene_name}: {:?} ({}) focusable without a name",
                n.key,
                n.role
            );
        }
        // And in the binary: every focusable element has a role and a label.
        for b in binary_tree(scene_name).iter().filter(|b| b.focusable) {
            assert!(
                !b.role.is_empty() && b.label.as_deref().is_some_and(|s| !s.trim().is_empty()),
                "--tree {scene_name}: {:?} focusable without role or label",
                b.key
            );
        }
    }
}

/// Presses Tab until the focus comes back to a control met before; the keys in the order met.
fn tab_walk(rt: &mut Runtime<State>) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..60 {
        press(rt, Key::Tab, Mods::default());
        match focused(rt) {
            Some(k) if seen.contains(&k) => return seen,
            Some(k) => seen.push(k),
            None => panic!("Tab left the focus nowhere after {seen:?}"),
        }
    }
    panic!("Tab never came back to the start: {seen:?} (a keyboard trap)");
}

#[test]
fn tree_tab_order_is_visual_order() {
    for scene_name in ["setup-3", "session-live"] {
        let mut rt = scene(scene_name);
        // Where each focusable element is before any key moves the page.
        let at: HashMap<String, [f32; 4]> = rt
            .elements()
            .into_iter()
            .filter(|e| e.focusable && !e.exiting && !e.disabled)
            .filter_map(|e| e.key.map(|k| (k, e.rect)))
            .collect();
        assert!(at.len() >= 5, "{scene_name}: controls {at:?}");
        let order = tab_walk(&mut rt);
        // Every control, once.
        let mut sorted = order.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(
            sorted.len(),
            order.len(),
            "{scene_name}: a control twice: {order:?}"
        );
        // The tabs are one stop: Tab enters the group at the selected tab, the arrow keys move
        // between the two (plan 9.7 requirement 1).
        let mut want: Vec<&String> = at.keys().filter(|k| *k != "tabs-settings").collect();
        want.sort();
        assert_eq!(
            sorted.iter().collect::<Vec<_>>(),
            want,
            "{scene_name}: Tab reaches every focusable control, once"
        );
        // Top to bottom, left to right: a step goes down, or right on the same line.
        for pair in order.windows(2) {
            let (a, b) = (at[&pair[0]], at[&pair[1]]);
            let same_line = b[1] < a[1] + a[3] * 0.5 && a[1] < b[1] + b[3] * 0.5;
            assert!(
                if same_line { b[0] >= a[0] } else { b[1] > a[1] },
                "{scene_name}: {} ({a:?}) then {} ({b:?}) is not visual order",
                pair[0],
                pair[1]
            );
        }
        // Shift+Tab from the start lands on the last one.
        let mut rt = scene(scene_name);
        let shift = Mods {
            shift: true,
            ..Mods::default()
        };
        press(&mut rt, Key::Tab, shift);
        assert_eq!(
            focused(&rt).as_ref(),
            order.last(),
            "{scene_name}: Shift+Tab from nothing lands on the last control"
        );
    }
}

// ---- requirement 3: the overlay ---------------------------------------------------------------

#[test]
fn tree_overlay_has_no_accessible_nodes() {
    use plodo_app::overlay_wire;
    use plodo_ui::overlay::Celebration;

    // The app side: the overlay is attached to the real app, which still starts.
    let mut app = plodo_app::build_app();
    overlay_wire::attach(&mut app);
    let mut main = app.headless_runtime(plodo_app::CONTENT, Env::new(true, 1.0));
    main.frame(0.0);

    // The window of the overlay takes no keys and no input.
    let wire = overlay_wire::spec();
    assert_eq!(
        format!("{:?}", wire.options.keys),
        "None",
        "KeyPolicy::None"
    );
    assert_eq!(
        format!("{:?}", wire.options.input),
        "None",
        "OverlayInput::None"
    );

    // The view of the overlay, with a few particles.
    const OVERLAY: (f32, f32) = (400.0, 300.0);
    let spec = rune::AppSpec {
        poll: wire.poll,
        ..rune::AppSpec::new(
            overlay_wire::NAME,
            OVERLAY,
            || Celebration::new(OVERLAY, 7),
            wire.view,
        )
    };
    let mut rt = rune::App::new(spec).headless_runtime(OVERLAY, Env::new(true, 1.0));
    rt.frame(0.0);
    for e in PALETTE.iter().take(3) {
        let id = e.id.to_string();
        rt.update(move |c, tx| {
            c.spawn(&id, tx);
        });
    }
    let mut seen = 0;
    for _ in 0..30 {
        rt.frame(1.0 / 30.0);
        // Nothing but the window and its structure: no name, no tooltip, no popup, no action.
        for n in nodes(&rt) {
            let named = n.name.as_deref().is_some_and(|s| !s.is_empty());
            assert!(
                !named || n.role == "window",
                "overlay node {:?} ({}) has a name {:?}",
                n.key,
                n.role,
                n.name
            );
            assert!(n.tooltip.is_none() && n.popup.is_none(), "{:?}", n.key);
            assert!(
                !n.can("focus") && !n.can("click"),
                "overlay node {:?} takes actions",
                n.key
            );
        }
        let elements = rt.elements();
        let particles = elements
            .iter()
            .filter(|e| {
                e.key
                    .as_deref()
                    .is_some_and(|k| k.starts_with("celebration-"))
            })
            .count();
        seen = seen.max(particles);
        for e in &elements {
            assert!(!e.focusable, "overlay element {:?} is focusable", e.key);
            assert!(
                e.label.is_none() && e.help.is_none(),
                "overlay element {:?} has a label {:?} or a tooltip",
                e.key,
                e.label
            );
        }
    }
    assert!(seen >= 3, "the particles were on screen ({seen})");
}
