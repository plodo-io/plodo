//! `cargo xtask compat-yaml`: writes `latest.yml` and `latest-mac.yml` in the shape electron-builder
//! wrote (plan section 11.4). Readers: the website's API (`AppController`) and the old Electron
//! installs (electron-updater). Key order, entry order and quoting are the contract.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha512};

const USAGE: &str = "\
Usage: cargo xtask compat-yaml --version <v> --release-date <date> --dir <folder> --out <folder>

Writes latest.yml and latest-mac.yml (electron-builder shape) for the old app and the website.

  --version <v>        release version, e.g. 2.0.0 or 2.0.0-beta.1
  --release-date <d>   RFC 3339 UTC, e.g. 2027-01-31T12:00:00Z (fractional seconds allowed)
  --dir <folder>       folder with the five artefacts: plodo-<v>-setup.exe, plodo-<v>-x64-mac.zip,
                       plodo-<v>-arm64-mac.zip, plodo-<v>-arm64.dmg, plodo-<v>-x64.dmg
  --out <folder>       where the two YAML files are written (created if missing)";

/// One release file as listed in a YAML file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artefact {
    pub name: String,
    pub size: u64,
    /// SHA-512 of the file, base64 with padding.
    pub sha512: String,
}

/// File names of the five artefacts, in the order they appear in the YAML files:
/// `[setup, x64 zip, arm64 zip, arm64 dmg, x64 dmg]`.
pub fn artefact_names(version: &str) -> [String; 5] {
    [
        format!("plodo-{version}-setup.exe"),
        format!("plodo-{version}-x64-mac.zip"),
        format!("plodo-{version}-arm64-mac.zip"),
        format!("plodo-{version}-arm64.dmg"),
        format!("plodo-{version}-x64.dmg"),
    ]
}

/// `latest.yml`: lists the setup exe; top-level `path` and `sha512` are the setup exe's.
pub fn latest_yml(version: &str, release_date: &str, setup: &Artefact) -> String {
    render(version, release_date, std::slice::from_ref(setup))
}

/// `latest-mac.yml`: x64 zip, arm64 zip, arm64 dmg, x64 dmg, in this order. The old updater takes the
/// first zip (must be x64), the website the first dmg (must be arm64).
pub fn latest_mac_yml(
    version: &str,
    release_date: &str,
    x64_zip: &Artefact,
    arm64_zip: &Artefact,
    arm64_dmg: &Artefact,
    x64_dmg: &Artefact,
) -> String {
    render(
        version,
        release_date,
        &[
            x64_zip.clone(),
            arm64_zip.clone(),
            arm64_dmg.clone(),
            x64_dmg.clone(),
        ],
    )
}

/// The first entry is the one whose name and checksum go to the top-level `path` and `sha512`.
fn render(version: &str, release_date: &str, files: &[Artefact]) -> String {
    let mut out = format!("version: {version}\nfiles:\n");
    for f in files {
        out.push_str(&format!(
            "  - url: {}\n    sha512: {}\n    size: {}\n",
            f.name, f.sha512, f.size
        ));
    }
    let first = &files[0];
    out.push_str(&format!(
        "path: {}\nsha512: {}\nreleaseDate: '{release_date}'\n",
        first.name, first.sha512
    ));
    out
}

/// Size and base64 SHA-512 of a file, read in chunks.
pub fn describe_file(path: &Path, name: &str) -> Result<Artefact, String> {
    let mut file = File::open(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let mut hasher = Sha512::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut size = 0u64;
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        size += n as u64;
    }
    Ok(Artefact {
        name: name.to_string(),
        size,
        sha512: STANDARD.encode(hasher.finalize()),
    })
}

/// Semver-like `X.Y.Z` with an optional `-pre.release` tail. Always parses as a YAML string
/// (`2.0` or `1` would parse as numbers when unquoted, so they are refused).
fn valid_version(v: &str) -> bool {
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (v, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    let core_ok = parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    let pre_ok = pre.is_none_or(|p| {
        !p.is_empty()
            && p.split('.')
                .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    });
    core_ok && pre_ok
}

/// `YYYY-MM-DDTHH:MM:SS[.fff]Z`, checked by hand.
fn valid_release_date(d: &str) -> bool {
    let b = d.as_bytes();
    if b.len() < 20 || b[b.len() - 1] != b'Z' {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    let num = |r: std::ops::Range<usize>| d[r].parse::<u32>().unwrap_or(u32::MAX);
    if !(digits(0..4)
        && b[4] == b'-'
        && digits(5..7)
        && b[7] == b'-'
        && digits(8..10)
        && b[10] == b'T'
        && digits(11..13)
        && b[13] == b':'
        && digits(14..16)
        && b[16] == b':'
        && digits(17..19))
    {
        return false;
    }
    let frac = &d[19..d.len() - 1];
    let frac_ok = frac.is_empty()
        || (frac.len() >= 2
            && frac.starts_with('.')
            && frac[1..].bytes().all(|c| c.is_ascii_digit()));
    frac_ok
        && (1..=12).contains(&num(5..7))
        && (1..=31).contains(&num(8..10))
        && num(11..13) <= 23
        && num(14..16) <= 59
        && num(17..19) <= 60
}

struct Args {
    version: String,
    release_date: String,
    dir: PathBuf,
    out: PathBuf,
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let (mut version, mut date, mut dir, mut out) = (None, None, None, None);
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let slot = match flag.as_str() {
            "--version" => &mut version,
            "--release-date" => &mut date,
            "--dir" => &mut dir,
            "--out" => &mut out,
            other => return Err(format!("unknown argument `{other}`")),
        };
        let value = it
            .next()
            .ok_or_else(|| format!("{flag} needs a value"))?
            .clone();
        if slot.replace(value).is_some() {
            return Err(format!("{flag} given twice"));
        }
    }
    let need = |v: Option<String>, flag: &str| v.ok_or_else(|| format!("missing {flag}"));
    let version = need(version, "--version")?;
    let release_date = need(date, "--release-date")?;
    let dir = need(dir, "--dir")?;
    let out = need(out, "--out")?;
    if !valid_version(&version) {
        return Err(format!(
            "malformed --version `{version}` (want X.Y.Z or X.Y.Z-pre.1)"
        ));
    }
    if !valid_release_date(&release_date) {
        return Err(format!(
            "malformed --release-date `{release_date}` (want 2027-01-31T12:00:00Z)"
        ));
    }
    Ok(Args {
        version,
        release_date,
        dir: dir.into(),
        out: out.into(),
    })
}

fn generate(a: &Args) -> Result<[PathBuf; 2], String> {
    let names = artefact_names(&a.version);
    for n in &names {
        if !a.dir.join(n).is_file() {
            return Err(format!("missing artefact {}", a.dir.join(n).display()));
        }
    }
    let mut items = Vec::new();
    for n in &names {
        items.push(describe_file(&a.dir.join(n), n)?);
    }
    let win = latest_yml(&a.version, &a.release_date, &items[0]);
    let mac = latest_mac_yml(
        &a.version,
        &a.release_date,
        &items[1],
        &items[2],
        &items[3],
        &items[4],
    );
    fs::create_dir_all(&a.out).map_err(|e| format!("cannot create {}: {e}", a.out.display()))?;
    let paths = [a.out.join("latest.yml"), a.out.join("latest-mac.yml")];
    for (p, text) in paths.iter().zip([win, mac]) {
        fs::write(p, text).map_err(|e| format!("cannot write {}: {e}", p.display()))?;
    }
    Ok(paths)
}

pub fn run(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return 0;
    }
    match parse_args(args).and_then(|a| generate(&a)) {
        Ok(paths) => {
            for p in paths {
                println!("{}", p.display());
            }
            0
        }
        Err(msg) => {
            eprintln!("xtask compat-yaml: {msg}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_norway::Value;

    fn art(name: &str, size: u64, sha: &str) -> Artefact {
        Artefact {
            name: name.into(),
            size,
            sha512: sha.into(),
        }
    }

    fn mac_text(version: &str) -> String {
        latest_mac_yml(
            version,
            "2027-01-31T12:00:00Z",
            &art(&format!("plodo-{version}-x64-mac.zip"), 11, "XZ=="),
            &art(&format!("plodo-{version}-arm64-mac.zip"), 12, "AZ=="),
            &art(&format!("plodo-{version}-arm64.dmg"), 13, "AD=="),
            &art(&format!("plodo-{version}-x64.dmg"), 14, "XD=="),
        )
    }

    fn win_text(version: &str) -> String {
        latest_yml(
            version,
            "2027-01-31T12:00:00Z",
            &art(&format!("plodo-{version}-setup.exe"), 10, "WS=="),
        )
    }

    fn files(v: &Value) -> Vec<&Value> {
        v["files"].as_sequence().unwrap().iter().collect()
    }

    fn url(f: &Value) -> &str {
        f["url"].as_str().unwrap()
    }

    #[test]
    fn compat_yaml_exact_text() {
        let expected_win = "\
version: 2.0.0
files:
  - url: plodo-2.0.0-setup.exe
    sha512: WS==
    size: 10
path: plodo-2.0.0-setup.exe
sha512: WS==
releaseDate: '2027-01-31T12:00:00Z'
";
        let expected_mac = "\
version: 2.0.0
files:
  - url: plodo-2.0.0-x64-mac.zip
    sha512: XZ==
    size: 11
  - url: plodo-2.0.0-arm64-mac.zip
    sha512: AZ==
    size: 12
  - url: plodo-2.0.0-arm64.dmg
    sha512: AD==
    size: 13
  - url: plodo-2.0.0-x64.dmg
    sha512: XD==
    size: 14
path: plodo-2.0.0-x64-mac.zip
sha512: XZ==
releaseDate: '2027-01-31T12:00:00Z'
";
        assert_eq!(win_text("2.0.0"), expected_win);
        assert_eq!(mac_text("2.0.0"), expected_mac);
    }

    #[test]
    fn compat_yaml_website_reader() {
        for version in ["2.0.0", "2.0.0-beta.1", "10.20.30", "1.0.0-rc-1"] {
            let win: Value = serde_norway::from_str(&win_text(version)).unwrap();
            let mac: Value = serde_norway::from_str(&mac_text(version)).unwrap();
            // `win["version"].ToString()` in AppController: must be a string with the same text.
            assert_eq!(win["version"].as_str(), Some(version));
            assert_eq!(
                win["path"].as_str(),
                Some(format!("plodo-{version}-setup.exe").as_str())
            );
            for doc in [&win, &mac] {
                let date = doc["releaseDate"].as_str().unwrap();
                assert_eq!(date, "2027-01-31T12:00:00Z");
                assert!(valid_release_date(date));
            }
            let dmg = files(&mac)
                .into_iter()
                .map(url)
                .find(|u| u.ends_with("dmg"))
                .unwrap();
            assert_eq!(dmg, format!("plodo-{version}-arm64.dmg"));
        }
    }

    #[test]
    fn compat_yaml_version_scalar_needs_no_quotes_for_accepted_versions() {
        // What the parser does with an unquoted scalar: X.Y.Z and X.Y.Z-pre are strings, but
        // `2.0` is a float and `2` an integer, so those two forms are refused by the validator.
        let parse = |t: &str| serde_norway::from_str::<Value>(&format!("version: {t}\n")).unwrap();
        assert!(parse("2.0.0")["version"].is_string());
        assert!(parse("2.0.0-beta.1")["version"].is_string());
        assert!(parse("2.0")["version"].is_number());
        assert!(parse("2")["version"].is_number());
        for bad in ["2.0", "2", "v2.0.0", "2.0.0-", "2..0", "2.0.0 x", ""] {
            assert!(!valid_version(bad), "{bad}");
        }
        for good in ["2.0.0", "2.0.0-beta.1", "0.0.1"] {
            assert!(valid_version(good), "{good}");
        }
    }

    #[test]
    fn compat_yaml_old_updater_reader() {
        let win: Value = serde_norway::from_str(&win_text("2.0.0")).unwrap();
        let mac: Value = serde_norway::from_str(&mac_text("2.0.0")).unwrap();
        for (doc, ext, expect) in [
            (&win, "exe", "plodo-2.0.0-setup.exe"),
            (&mac, ".zip", "plodo-2.0.0-x64-mac.zip"),
        ] {
            let first = files(doc)
                .into_iter()
                .find(|f| url(f).ends_with(ext))
                .unwrap();
            assert_eq!(url(first), expect);
            assert_eq!(doc["path"].as_str().unwrap(), url(first));
            assert_eq!(doc["sha512"], first["sha512"]);
        }
        assert_eq!(files(&mac).len(), 4);
        assert_eq!(files(&win).len(), 1);
    }

    /// Fresh folder under /srv/dev/tmp, removed on drop.
    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            let base = std::env::var_os("TMPDIR")
                .map_or_else(|| PathBuf::from("/srv/dev/tmp"), PathBuf::from);
            let p = base.join(format!("plodo-t13-{tag}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn compat_yaml_checksum_of_known_content() {
        let t = TempDir::new("sum");
        let p = t.0.join("abc.bin");
        fs::write(&p, b"abc").unwrap();
        let a = describe_file(&p, "abc.bin").unwrap();
        // Independent: printf abc | sha512sum | xxd -r -p | base64
        assert_eq!(
            a.sha512,
            "3a81oZNherrMQXNJriBBMRLm+k6JqX6iCp7u5ktV05ohkpkqJ0/BqDa6PCOj/uu9RU1EI2Q86A4qmslPpUyknw=="
        );
        assert_eq!(a.size, 3);
        // Larger than the read buffer: size must still be exact.
        fs::write(&p, vec![7u8; (1 << 20) + 5]).unwrap();
        assert_eq!(describe_file(&p, "abc.bin").unwrap().size, (1 << 20) + 5);
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    fn make_dir(t: &TempDir, version: &str) -> PathBuf {
        let dir = t.0.join("in");
        fs::create_dir_all(&dir).unwrap();
        for (i, n) in artefact_names(version).iter().enumerate() {
            fs::write(dir.join(n), format!("content {i}")).unwrap();
        }
        dir
    }

    #[test]
    fn compat_yaml_command_end_to_end() {
        let t = TempDir::new("e2e");
        let dir = make_dir(&t, "2.0.0");
        let out = t.0.join("out");
        let args = s(&[
            "--version",
            "2.0.0",
            "--release-date",
            "2027-01-31T12:00:00.250Z",
            "--dir",
            dir.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ]);
        assert_eq!(run(&args), 0);
        let win: Value =
            serde_norway::from_str(&fs::read_to_string(out.join("latest.yml")).unwrap()).unwrap();
        let mac: Value =
            serde_norway::from_str(&fs::read_to_string(out.join("latest-mac.yml")).unwrap())
                .unwrap();
        assert_eq!(win["path"].as_str(), Some("plodo-2.0.0-setup.exe"));
        assert_eq!(win["size"], Value::Null);
        assert_eq!(files(&win)[0]["size"].as_u64(), Some(9));
        assert_eq!(mac["path"].as_str(), Some("plodo-2.0.0-x64-mac.zip"));
        assert_eq!(
            mac["releaseDate"].as_str(),
            Some("2027-01-31T12:00:00.250Z")
        );
        let x64_zip = describe_file(&dir.join("plodo-2.0.0-x64-mac.zip"), "x").unwrap();
        assert_eq!(mac["sha512"].as_str(), Some(x64_zip.sha512.as_str()));
    }

    #[test]
    fn compat_yaml_command_failures() {
        let t = TempDir::new("fail");
        let dir = make_dir(&t, "2.0.0");
        let d = dir.to_str().unwrap();
        let o = t.0.join("out");
        let o = o.to_str().unwrap();
        let ok = [
            "--version",
            "2.0.0",
            "--release-date",
            "2027-01-31T12:00:00Z",
            "--dir",
            d,
            "--out",
            o,
        ];
        // each failure: a version of the ok list changed
        let with = |k: &str, v: &str| -> Vec<String> {
            let mut a = s(&ok);
            let i = a.iter().position(|x| x == k).unwrap();
            a[i + 1] = v.into();
            a
        };
        assert_eq!(run(&with("--dir", "/srv/dev/tmp/no-such-folder-t13")), 1);
        for bad in [
            "2027-01-31",
            "2027-01-31T12:00:00",
            "2027-01-31T12:00:00+01:00",
            "2027-13-31T12:00:00Z",
            "2027-01-31T12:00:00.Z",
            "x",
        ] {
            assert_eq!(run(&with("--release-date", bad)), 1, "{bad}");
        }
        assert_eq!(run(&with("--version", "2.0")), 1);
        assert_eq!(run(&with("--version", "3.0.0")), 1); // artefacts of 3.0.0 missing
        assert_eq!(run(&s(&ok[..6])), 1); // --out missing
        assert_eq!(run(&s(&["--version"])), 1);
        assert_eq!(run(&s(&["--bogus", "x"])), 1);
        assert_eq!(run(&[]), 1);
        assert_eq!(run(&s(&["--help"])), 0);
        fs::remove_file(dir.join("plodo-2.0.0-x64.dmg")).unwrap();
        assert_eq!(run(&s(&ok)), 1);
        assert!(!Path::new(o).join("latest.yml").exists());
    }
}
