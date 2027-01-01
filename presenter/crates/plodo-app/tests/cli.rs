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

/// Runs the binary with one of the updater's questions and gives its output. It must end by itself: an app that starts
/// instead is killed, and fails the test.
fn asked(arg: &str) -> std::process::Output {
    let dir = work_dir("plodo-cli-asked");
    let mut child = Command::new(env!("CARGO_BIN_EXE_plodo"))
        .env("RUNE_PREFS_DIR", dir.join("prefs"))
        .arg(arg)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("the binary runs");
    let began = std::time::Instant::now();
    while child.try_wait().expect("the child is ours").is_none() {
        if began.elapsed() > std::time::Duration::from_secs(8) {
            let _ = child.kill();
            panic!("{arg} did not end: the app started");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    child.wait_with_output().expect("its output")
}

#[test]
fn the_updater_s_questions_are_answered_without_starting_the_app() {
    let version = asked("--version");
    assert!(version.status.success());
    let banner = String::from_utf8_lossy(&version.stdout);
    let expected = format!("plodo {} (", env!("CARGO_PKG_VERSION"));
    assert!(banner.trim().starts_with(&expected), "{banner}");
    // Rune answers the staging flag on macOS only; Linux and Windows are asked for the version.
    #[cfg(target_os = "macos")]
    assert!(asked("--stage-warm").status.success());
}
