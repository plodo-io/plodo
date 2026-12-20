//! Developer task runner for the plodo presenter workspace.
//!
//! Run as `cargo xtask <subcommand>` from anywhere inside the workspace.
//! One file per subcommand; this file only dispatches and prints the help.

mod assets;
mod bug_table;
mod ci;
mod compat_yaml;
mod drift;
mod manifest;
mod pins;
mod record_sse;

use std::env;
use std::process;

const USAGE: &str = "\
Usage: cargo xtask <SUBCOMMAND>

Subcommands:
  ci           fmt check, clippy -D warnings, tests, Rune check, cargo deny licenses.
  bug-table    Tests per bug id of PROGRESS.md section G; exit 1 if an id has none.
  assets       Vendored assets: --check, --update-manifest, --render (manifest with checksums and licences).
  compat-yaml  Write latest.yml and latest-mac.yml (electron-builder shape) from a folder of artefacts.
  drift        API drift guard: offline check, or --fresh <file>.
  record-sse   Record the raw bytes of a session stream: --out <file> [--api <url>] [--stream <url>] (QA by default).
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
        Some("bug-table") => bug_table::run(rest),
        Some("assets") => assets::run(rest),
        Some("compat-yaml") => compat_yaml::run(rest),
        Some("drift") => drift::run(rest),
        Some("record-sse") => record_sse::run(rest),
        Some("manifest") => manifest::run(rest),
        Some("pins") => pins::run(rest),
        Some(other) => {
            eprintln!("xtask: unknown subcommand `{other}`\n\n{USAGE}");
            2
        }
    };
    process::exit(code);
}
