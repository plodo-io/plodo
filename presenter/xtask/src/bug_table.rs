//! `cargo xtask bug-table`: which test covers which bug or mismatch decision
//! (PROGRESS.md section G).

use std::fs;
use std::path::Path;

/// Ids of the table in PROGRESS.md section G, in table order.
const IDS: [&str; 26] = [
    "B1", "B2", "B3", "B4", "B5", "B6", "B7", "B8", "B9", "B10", "B11", "B12", "B13", "B14", "B15",
    "B16", "B17", "B18", "B19", "B20", "B21", "M2", "M3", "M5", "M6", "M11",
];

/// Ids that have no test on purpose, with the reason.
const WAIVERS: [(&str, &str); 2] = [
    ("B17", "by construction; reviewed in T40"),
    ("M6", "not applicable to a native client"),
];

/// A source file: the crate it belongs to and its text.
pub struct Source {
    pub krate: String,
    pub text: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Row {
    Tests(Vec<(String, String)>),
    Waived(&'static str),
    Missing,
}

/// Every `fn` whose name starts with the lower-case id followed by `_`, as (crate, function).
pub fn find_tests(id: &str, sources: &[Source]) -> Vec<(String, String)> {
    let prefix = format!("{}_", id.to_lowercase());
    let mut found = Vec::new();
    for s in sources {
        for line in s.text.lines() {
            let mut rest = line;
            while let Some(pos) = rest.find("fn ") {
                let before_ok = rest[..pos]
                    .chars()
                    .last()
                    .is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
                rest = &rest[pos + 3..];
                if !before_ok {
                    continue;
                }
                let name: String = rest
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if name.starts_with(&prefix) {
                    found.push((s.krate.clone(), name));
                }
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

pub fn classify(id: &str, sources: &[Source]) -> Row {
    let tests = find_tests(id, sources);
    if !tests.is_empty() {
        Row::Tests(tests)
    } else if let Some((_, why)) = WAIVERS.iter().find(|(w, _)| *w == id) {
        Row::Waived(why)
    } else {
        Row::Missing
    }
}

fn collect(dir: &Path, krate: &str, out: &mut Vec<Source>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.path());
    for e in entries {
        let path = e.path();
        if path.is_dir() {
            collect(&path, krate, out);
        } else if path.extension().is_some_and(|x| x == "rs")
            && let Ok(text) = fs::read_to_string(&path)
        {
            out.push(Source {
                krate: krate.to_string(),
                text,
            });
        }
    }
}

pub fn run(_args: &[String]) -> i32 {
    let crates = crate::ci::workspace_root().join("crates");
    let mut sources = Vec::new();
    if let Ok(entries) = fs::read_dir(&crates) {
        let mut dirs: Vec<_> = entries.flatten().filter(|e| e.path().is_dir()).collect();
        dirs.sort_by_key(|e| e.path());
        for d in dirs {
            collect(&d.path(), &d.file_name().to_string_lossy(), &mut sources);
        }
    }
    let (mut with_tests, mut waived, mut missing) = (0, 0, 0);
    for id in IDS {
        match classify(id, &sources) {
            Row::Tests(t) => {
                with_tests += 1;
                let list: Vec<String> = t.iter().map(|(c, f)| format!("{f} ({c})")).collect();
                println!("{id:<4} {}", list.join(", "));
            }
            Row::Waived(why) => {
                waived += 1;
                println!("{id:<4} WAIVED: {why}");
            }
            Row::Missing => {
                missing += 1;
                println!("{id:<4} MISSING");
            }
        }
    }
    println!(
        "{} ids: {with_tests} with tests, {waived} waived, {missing} missing",
        IDS.len()
    );
    i32::from(missing > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(text: &str) -> Vec<Source> {
        vec![Source {
            krate: "plodo-core".into(),
            text: text.into(),
        }]
    }

    #[test]
    fn b1_does_not_match_b10() {
        let s = src("fn b10_connected() {}\nfn b1_unknown_vote_ignored() {}\n");
        assert_eq!(
            find_tests("B1", &s),
            vec![(
                "plodo-core".to_string(),
                "b1_unknown_vote_ignored".to_string()
            )]
        );
        assert_eq!(find_tests("B10", &s).len(), 1);
    }

    #[test]
    fn prefix_must_start_the_name() {
        assert!(find_tests("B1", &src("fn xb1_thing() {}")).is_empty());
    }

    #[test]
    fn waiver_applies_only_without_test() {
        assert_eq!(
            classify("B17", &src("")),
            Row::Waived("by construction; reviewed in T40")
        );
        assert!(matches!(
            classify("B17", &src("async fn b17_x() {}")),
            Row::Tests(_)
        ));
    }

    #[test]
    fn missing_id_is_reported() {
        assert_eq!(classify("B2", &src("fn b1_x() {}")), Row::Missing);
    }

    #[test]
    fn id_table_has_26_ids() {
        assert_eq!(IDS.len(), 26);
    }
}
