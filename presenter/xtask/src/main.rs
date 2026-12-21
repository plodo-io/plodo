//! Developer task runner for the plodo presenter workspace.
//!
//! Run as `cargo xtask <subcommand>` from anywhere inside the workspace.
//! One file per subcommand; this file only dispatches and prints the help.

mod assets;
mod ci;
mod manifest;
mod pins;

use std::env;
use std::process;

const USAGE: &str = "\
Usage: cargo xtask <SUBCOMMAND>

Subcommands:
  ci           fmt check, clippy -D warnings, tests, Rune check, cargo deny licenses.
  assets       Vendored assets: --check, --update-manifest, --render (manifest with checksums and licences).
  pins         Rune pin check: one rev in every manifest and lock file (no `rune` CLI needed).
  manifest     Signed update manifest: `manifest write` (needs PLODO_UPDATE_ED25519_KEY) and `manifest verify`.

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
        Some("manifest") => manifest::run(rest),
        Some("pins") => pins::run(rest),
        Some(other) => {
            eprintln!("xtask: unknown subcommand `{other}`\n\n{USAGE}");
            2
        }
    };
    process::exit(code);
}
