//! Developer task runner for the plodo presenter workspace.
//!
//! Run as `cargo xtask <subcommand>` from anywhere inside the workspace.
//! One file per subcommand; this file only dispatches and prints the help.

#[cfg(all(test, target_os = "macos"))]
mod applesign;
mod assets;
mod ci;
mod macapp;
#[cfg(test)]
mod mockup;
mod msix;
mod notices;
mod pins;
#[cfg(all(test, unix))]
mod workflow;

use std::env;
use std::process;

const USAGE: &str = "\
Usage: cargo xtask <SUBCOMMAND>

Subcommands:
  ci           fmt check, clippy -D warnings, tests, Rune check, cargo deny licenses.
  assets       Vendored assets: --check, --update-manifest, --render (manifest with checksums and licences).
  notices      THIRD_PARTY_LICENSES.txt, the licence texts the app ships: write it, or --check it.
  pins         Rune pin check: one rev in every manifest and lock file (no `rune` CLI needed).
  msix         The folder for the Microsoft Store package: --version X.Y.Z --app DIR --out DIR.
  macapp       The Mac App Store app bundle: --version X.Y.Z --arm64 APP [--x86_64 APP] --out APP.

Options:
  -h, --help   Print this help.";

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or(&[]);
    let code = match args.first().map(String::as_str) {
        None | Some("-h") | Some("--help") | Some("help") => {
            println!("{USAGE}");
            0
        }
        Some("ci") => ci::run(rest),
        Some("assets") => assets::run(rest),
        Some("notices") => notices::run(rest),
        Some("pins") => pins::run(rest),
        Some("msix") => msix::run(rest),
        Some("macapp") => macapp::run(rest),
        Some(other) => {
            eprintln!("xtask: unknown subcommand `{other}`\n\n{USAGE}");
            2
        }
    };
    process::exit(code);
}
