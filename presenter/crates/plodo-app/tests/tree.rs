//! Accessibility checks: every control of every window scene has a role and a name, and the overlay offers nothing to
//! assistive technology or to the keyboard. These are properties a user relies on, not pixel positions; the behaviour of
//! the controls is covered by the flow tests (`flows.rs`).
//!
//! Two views of the same app are checked: the built binary (`plodo --tree OUT.json --scene NAME`) and the app in process
//! (`build_app().headless_runtime`, Rune's accessibility tree and `Runtime::elements()`).

use std::collections::HashMap;
use std::process::Command;
use std::sync::Mutex;

use plodo_app::scenes::SCENES;
use plodo_core::app::State;
use plodo_core::emoji::PALETTE;
use rune::rune_json::{self, Value};
use rune::{Env, Runtime};

const SIZE: (f32, f32) = (382.0, 674.0);
const WINDOW_SCENES: [&str; 7] = [
    "setup-empty",
    "setup-3",
    "session-waiting",
    "session-live",
    "recap",
    "session-reconnecting",
    "settings",
];

// ---- the tree, from the binary ----------------------------------------------------------------

/// One element of `--tree` output.
#[derive(Clone, Debug)]
struct Bin {
    key: Option<String>,
    role: String,
    label: Option<String>,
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
            focusable: e["focusable"].as_bool().unwrap_or(false),
        })
        .collect();
    cache.insert(scene.to_owned(), tree.clone());
    tree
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
    actions: Vec<String>,
}

impl Node {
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

// ---- keys -------------------------------------------------------------------------------------

// ---- row 1: the tabs --------------------------------------------------------------------------

// ---- rows 2 and 3: the option slots and the dropdown -------------------------------------------

// ---- rows 4 and 5: reset and start ------------------------------------------------------------

// ---- rows 6 and 7: the session id and the browser ---------------------------------------------

// ---- rows 8 to 10: select, switch, end --------------------------------------------------------

// ---- rows 11 to 13: stat card, status pill, reconnect -----------------------------------------

// ---- row 14: the links ------------------------------------------------------------------------

// ---- every control is named -------------------------------------------------------------------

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

// ---- the overlay ---------------------------------------------------------------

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
