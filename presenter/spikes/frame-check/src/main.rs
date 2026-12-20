//! `frame-check --refresh <hz> [--warmup <s>] [--measure <s>] <file>...`
//!
//! One line per file, then for each app the highest sprite count below which no count fails.
//! Exit 0 when every file was read, whatever the verdicts; 1 when a file could not be read;
//! 2 on a usage error.

use frame_check::{Rule, Verdict, check, format_line, highest_clean_count, parse};
use std::collections::BTreeMap;
use std::process::ExitCode;

const USAGE: &str = "usage: frame-check --refresh <hz> [--warmup <s>] [--measure <s>] <file>...";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mut rule = Rule::new(60.0);
    let mut refresh_given = false;
    let mut files: Vec<String> = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--refresh" | "--warmup" | "--measure" => {
                let Some(n) = args
                    .next()
                    .and_then(|v| v.parse::<f64>().ok())
                    .filter(|n| n.is_finite() && *n > 0.0)
                else {
                    eprintln!("frame-check: {arg} needs a positive number\n{USAGE}");
                    return ExitCode::from(2);
                };
                match arg.as_str() {
                    "--refresh" => {
                        rule.refresh_hz = n;
                        refresh_given = true;
                    }
                    "--warmup" => rule.warmup_s = n,
                    _ => rule.measure_s = n,
                }
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            other if other.starts_with("--") => {
                eprintln!("frame-check: unknown option {other}\n{USAGE}");
                return ExitCode::from(2);
            }
            _ => files.push(arg),
        }
    }
    if files.is_empty() || !refresh_given {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }

    let mut unreadable = false;
    let mut by_app: BTreeMap<String, Vec<(u32, Verdict)>> = BTreeMap::new();
    for file in &files {
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) => {
                eprintln!("{file}: {e}");
                unreadable = true;
                continue;
            }
        };
        match parse(&text) {
            Ok(rec) => {
                let report = check(&rec, &rule);
                println!("{}", format_line(file, &rec.header, &report));
                by_app
                    .entry(rec.header.app.clone())
                    .or_default()
                    .push((rec.header.sprites, report.verdict));
            }
            Err(e) => {
                eprintln!("{file}: {e}");
                unreadable = true;
            }
        }
    }
    if by_app.values().any(|runs| runs.len() > 1) {
        for (app, runs) in &by_app {
            match highest_clean_count(runs) {
                Some(n) => {
                    println!("{app}: highest passing count with no lower count failing = {n}")
                }
                None => println!("{app}: no passing count (the lowest count does not pass)"),
            }
        }
    }
    if unreadable {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
