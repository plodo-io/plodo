//! The built binary's headless tooling flags: `--snap` writes a picture of a scene and `--tree` its accessibility tree.

use std::path::PathBuf;
use std::process::Command;

/// A work folder of this test run's own (the process id keeps parallel runs and worktrees apart).
fn work_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("work dir");
    dir
}

#[test]
fn snap_and_tree_write_a_picture_of_the_asked_size_and_the_scene_s_controls() {
    let dir = work_dir("plodo-cli-snap");
    let (png, tree) = (dir.join("setup-3.png"), dir.join("setup-3.json"));
    let out = Command::new(env!("CARGO_BIN_EXE_plodo"))
        .env("RUNE_PREFS_DIR", dir.join("prefs"))
        // The software Direct3D adapter of a Windows CI runner can lay nothing out; the CPU painter is what the tool is for.
        .env("RUNE_CPU_FIRST", "only")
        .arg("--snap")
        .arg(&png)
        .arg("--tree")
        .arg(&tree)
        .args(["--scene", "setup-3", "--scale", "1", "--size", "382x674"])
        .output()
        .expect("the binary runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    // A real PNG of the size that was asked for.
    let decoder = png::Decoder::new(std::io::BufReader::new(
        std::fs::File::open(&png).expect("the picture was written"),
    ));
    let info = decoder.read_info().expect("a PNG");
    assert_eq!((info.info().width, info.info().height), (382, 674));

    // The tree lists the controls of the scene: the key of the Start button is how the flows find it.
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&tree).expect("the tree was written"))
            .expect("tree is JSON");
    assert!(
        json.to_string().contains("\"setup-start\""),
        "the Start button is in the tree"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
