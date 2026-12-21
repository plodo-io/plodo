//! Embeds a Windows application manifest (Common Controls v6) in every executable of this package: the app, its unit
//! tests and its integration tests. Without it they fail to load with `STATUS_ENTRYPOINT_NOT_FOUND`, because
//! `rune-update` imports `TaskDialogIndirect` from comctl32, which only version 6 exports by name.
//!
//! Also embeds the app icon (`windows/plodo.rc`, from `packaging/plodo.ico`). UNVERIFIED on a Windows machine: found by reading the first CI run's log (2026-12-20). If the release packaging
//! (`rune-update`'s `win_install` resources) embeds a manifest of its own, drop this for the app binary.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=windows/plodo.manifest");
    println!("cargo:rerun-if-changed=windows/plodo.rc");
    println!("cargo:rerun-if-changed=../../packaging/plodo.ico");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os == "windows" && target_env == "msvc" {
        let dir = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{dir}/windows/plodo.manifest");
    }
    // The icon of plodo.exe (Explorer, Start menu, taskbar, the uninstall list): the square logo.
    #[cfg(windows)]
    if target_os == "windows" {
        embed_resource::compile("windows/plodo.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("compiling the icon resource");
    }
}
