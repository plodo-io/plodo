//! `cargo xtask manifest`: writes and checks the signed update manifest `latest.json` (task T52).
//!
//! The file format and the signing rule are rune-update's (re-implemented here without Rune, which
//! xtask must not depend on). Sources, all in `crates/rune-update/src` of the Rune checkout:
//! - `packaging/manifest.rs`: `write_manifest_json_pretty` (field names and order) and
//!   `build_and_sign_manifest` (rules: non-empty fields, non-zero size, targets sorted by key).
//! - `trust.rs`: `target_signing_message` (the signed bytes), `verify_signature_strict`
//!   (signature = standard base64 of 64 bytes), `SIGNING_DOMAIN`.
//! - `bin/rune_update_sign.rs`: `decode_secret_seed_base64` (the key is a standard-base64 32-byte seed).
//! - `feed/static_json.rs`: `parse_schema_v1` (identity fields `app`, `artifact`, `channel`).
//!
//! What is signed: NOT the file as a whole but each target on its own. The message is the ten
//! NUL-terminated fields `rune-update-v1 | target | app | artifact | channel | sequence | version |
//! target_key | size | sha256:<hex>`. The signature sits in the target's own `signature` field.
//! `rollout_percent`, `required` and `notes` are therefore not covered by any signature.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use semver::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};

const USAGE: &str = "\
Usage:
  cargo xtask manifest write --version <v> --channel <stable|beta> --sequence <n> --base-url <url>
                             --payload <target>=<file> [--payload ...] --out <latest.json>
                             [--app <slug>] [--artifact <name>] [--notes <text>]
  cargo xtask manifest verify <latest.json> --pubkey <base64-public-key>

write   Hashes the payload files and writes a signed rune-update `schema: 1` manifest. The Ed25519
        private key (base64, 32-byte seed) is read from the environment variable
        PLODO_UPDATE_ED25519_KEY; without it the command refuses. It is never printed.
verify  Checks every target's signature against the public key (base64, 32 bytes) and prints version,
        channel and payloads. Exit 1 when a signature is wrong.

  --version <v>      semver; stable: no pre-release part, beta: a pre-release part (2.0.0-beta.1)
  --channel <c>      stable or beta
  --sequence <n>     monotonic release number (rune-update refuses a lower one)
  --base-url <url>   https folder the payloads are uploaded to; the file name is appended
  --payload <t>=<f>  target key and file: windows-x86_64, darwin-aarch64, darwin-x86_64, ... = path
  --app <slug>       identity, default plodo      --artifact <name>   identity, default desktop";

const KEY_ENV: &str = "PLODO_UPDATE_ED25519_KEY";
const SIGNING_DOMAIN: &str = "rune-update-v1";
const DEFAULT_APP: &str = "plodo";
const DEFAULT_ARTIFACT: &str = "desktop";
const MAX_MANIFEST_BYTES: usize = 256 * 1024;

/// One payload file as listed under `release.targets`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub key: String,
    pub url: String,
    pub size: u64,
    /// Lowercase hex SHA-256 of the file.
    pub sha256: String,
}

/// Everything that goes into the manifest, apart from the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub app: String,
    pub artifact: String,
    pub channel: String,
    pub sequence: u64,
    pub version: String,
    pub notes: Option<String>,
    pub targets: Vec<Target>,
}

/// What `verify` found in a manifest whose signatures all hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    pub version: String,
    pub channel: String,
    pub sequence: u64,
    pub targets: Vec<(String, u64, String)>,
}

fn hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[usize::from(b >> 4)] as char);
        out.push(HEX[usize::from(b & 0x0f)] as char);
    }
    out
}

/// Size and SHA-256 (lowercase hex) of a file.
pub fn hash_file(path: &Path) -> Result<(u64, String), String> {
    let mut file = File::open(path).map_err(|e| format!("opening '{}': {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("reading '{}': {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    Ok((total, hex(&hasher.finalize())))
}

/// The rule between a version and a channel: stable has no pre-release part, beta has one.
pub fn check_version_channel(version: &str, channel: &str) -> Result<(), String> {
    let v =
        Version::parse(version).map_err(|e| format!("version '{version}' is not semver: {e}"))?;
    match channel {
        "stable" if !v.pre.is_empty() => Err(format!(
            "stable version '{version}' must not carry a pre-release part"
        )),
        "beta" if v.pre.is_empty() => Err(format!(
            "beta version '{version}' must carry a pre-release part (e.g. 2.0.0-beta.1)"
        )),
        "stable" | "beta" => Ok(()),
        other => Err(format!("channel must be 'stable' or 'beta', got '{other}'")),
    }
}

fn check_field(label: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("manifest field '{label}' must not be empty"));
    }
    if value.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(format!(
            "manifest field '{label}' contains a control character"
        ));
    }
    Ok(())
}

/// What identifies one target in the signed message.
struct Tuple<'a> {
    app: &'a str,
    artifact: &'a str,
    channel: &'a str,
    sequence: u64,
    version: &'a str,
    target: &'a str,
    size: u64,
    sha256_hex: &'a str,
}

/// The bytes that are signed for one target (rune-update `target_signing_message`).
fn signing_message(t: &Tuple<'_>) -> Vec<u8> {
    let seq = t.sequence.to_string();
    let size = t.size.to_string();
    let digest = format!("sha256:{}", t.sha256_hex);
    let fields = [
        SIGNING_DOMAIN,
        "target",
        t.app,
        t.artifact,
        t.channel,
        &seq,
        t.version,
        t.target,
        &size,
        &digest,
    ];
    let mut out = Vec::new();
    for f in fields {
        out.extend_from_slice(f.as_bytes());
        out.push(0);
    }
    out
}

fn js(s: &str) -> String {
    serde_json::to_string(s).expect("a string always serialises")
}

/// Builds and signs the manifest text. Field order and layout follow rune-update's
/// `write_manifest_json_pretty` (2-space indent, targets sorted by key, trailing newline).
pub fn build_manifest(release: &Release, seed: &[u8; 32]) -> Result<String, String> {
    check_version_channel(&release.version, &release.channel)?;
    check_field("app", &release.app)?;
    check_field("artifact", &release.artifact)?;
    if release.targets.is_empty() {
        return Err("manifest must contain at least one target".into());
    }
    let key = SigningKey::from_bytes(seed);
    let mut sorted: BTreeMap<&str, &Target> = BTreeMap::new();
    for t in &release.targets {
        check_field("target_key", &t.key)?;
        check_field("target.url", &t.url)?;
        if t.size == 0 {
            return Err(format!("target '{}' must have non-zero size", t.key));
        }
        if sorted.insert(&t.key, t).is_some() {
            return Err(format!("duplicate target '{}'", t.key));
        }
    }
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"schema\": 1,\n");
    out.push_str(&format!("  \"app\": {},\n", js(&release.app)));
    out.push_str(&format!("  \"artifact\": {},\n", js(&release.artifact)));
    out.push_str(&format!("  \"channel\": {},\n", js(&release.channel)));
    out.push_str(&format!("  \"sequence\": {},\n", release.sequence));
    out.push_str("  \"release\": {\n");
    out.push_str(&format!("    \"version\": {},\n", js(&release.version)));
    out.push_str("    \"rollout_percent\": 100,\n");
    if let Some(notes) = &release.notes {
        out.push_str(&format!("    \"notes\": {},\n", js(notes)));
    }
    out.push_str("    \"targets\": {\n");
    let last = sorted.len() - 1;
    for (i, (k, t)) in sorted.iter().enumerate() {
        let msg = signing_message(&Tuple {
            app: &release.app,
            artifact: &release.artifact,
            channel: &release.channel,
            sequence: release.sequence,
            version: &release.version,
            target: k,
            size: t.size,
            sha256_hex: &t.sha256,
        });
        let sig = STANDARD.encode(key.sign(&msg).to_bytes());
        out.push_str(&format!("      {}: {{\n", js(k)));
        out.push_str(&format!("        \"url\": {},\n", js(&t.url)));
        out.push_str(&format!("        \"size\": {},\n", t.size));
        out.push_str(&format!("        \"sha256\": {},\n", js(&t.sha256)));
        out.push_str(&format!("        \"signature\": {}\n", js(&sig)));
        out.push_str(if i == last { "      }\n" } else { "      },\n" });
    }
    out.push_str("    }\n  }\n}\n");
    if out.len() > MAX_MANIFEST_BYTES {
        return Err(format!(
            "manifest is {} bytes, over the {MAX_MANIFEST_BYTES} byte limit",
            out.len()
        ));
    }
    Ok(out)
}

fn str_field<'a>(v: &'a Value, name: &str) -> Result<&'a str, String> {
    v.get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("manifest field '{name}' is missing or not a string"))
}

fn u64_field(v: &Value, name: &str) -> Result<u64, String> {
    v.get(name)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("manifest field '{name}' is missing or not an unsigned integer"))
}

/// Decodes a standard-base64 32-byte public key.
pub fn parse_pubkey(b64: &str) -> Result<VerifyingKey, String> {
    let bytes = STANDARD
        .decode(b64.trim())
        .map_err(|_| "public key is not standard base64".to_string())?;
    let arr: [u8; 32] = bytes
        .try_into()
        .map_err(|v: Vec<u8>| format!("public key must be 32 bytes, got {}", v.len()))?;
    VerifyingKey::from_bytes(&arr).map_err(|e| format!("public key is not a valid point: {e}"))
}

/// Checks the structure and every target's signature (strict RFC 8032, as rune-update does).
pub fn verify_manifest(text: &str, key: &VerifyingKey) -> Result<Verified, String> {
    if text.len() > MAX_MANIFEST_BYTES {
        return Err("manifest is larger than 256 KiB".into());
    }
    let v: Value = serde_json::from_str(text).map_err(|e| format!("malformed JSON: {e}"))?;
    if v.get("schema").and_then(Value::as_u64) != Some(1) {
        return Err("unsupported manifest schema (expected 1)".into());
    }
    let app = str_field(&v, "app")?;
    let artifact = str_field(&v, "artifact")?;
    let channel = str_field(&v, "channel")?;
    let sequence = u64_field(&v, "sequence")?;
    let rel = v.get("release").ok_or("manifest missing release")?;
    let version = str_field(rel, "version")?;
    check_version_channel(version, channel)?;
    let targets = rel
        .get("targets")
        .and_then(Value::as_object)
        .ok_or("manifest missing release.targets")?;
    if targets.is_empty() {
        return Err("manifest has no targets".into());
    }
    let mut found = Vec::new();
    for (name, t) in targets {
        let size = u64_field(t, "size")?;
        let sha = str_field(t, "sha256")?.to_ascii_lowercase();
        let sig_b64 = str_field(t, "signature")
            .map_err(|_| format!("target '{name}' carries no signature"))?;
        let sig_bytes = STANDARD
            .decode(sig_b64.trim())
            .map_err(|_| format!("target '{name}': signature is not base64"))?;
        let sig_arr: [u8; 64] = sig_bytes.try_into().map_err(|v: Vec<u8>| {
            format!(
                "target '{name}': signature must be 64 bytes, got {}",
                v.len()
            )
        })?;
        let msg = signing_message(&Tuple {
            app,
            artifact,
            channel,
            sequence,
            version,
            target: name,
            size,
            sha256_hex: &sha,
        });
        key.verify_strict(&msg, &Signature::from_bytes(&sig_arr))
            .map_err(|_| format!("target '{name}': signature verification failed"))?;
        found.push((name.clone(), size, sha));
    }
    Ok(Verified {
        version: version.to_owned(),
        channel: channel.to_owned(),
        sequence,
        targets: found,
    })
}

fn decode_seed(raw: &str) -> Result<[u8; 32], String> {
    let bytes = STANDARD
        .decode(raw.trim())
        .map_err(|_| format!("{KEY_ENV} is not standard base64"))?;
    bytes
        .try_into()
        .map_err(|v: Vec<u8>| format!("{KEY_ENV} must decode to 32 bytes, got {}", v.len()))
}

struct WriteArgs {
    version: String,
    channel: String,
    sequence: u64,
    base_url: String,
    payloads: Vec<(String, PathBuf)>,
    out: PathBuf,
    app: String,
    artifact: String,
    notes: Option<String>,
}

fn parse_write(args: &[String]) -> Result<WriteArgs, String> {
    let (mut version, mut channel, mut sequence, mut base, mut out) =
        (None, None, None, None, None);
    let (mut app, mut artifact, mut notes) = (None, None, None);
    let mut payloads = Vec::new();
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut value = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag.as_str() {
            "--version" => version = Some(value()?),
            "--channel" => channel = Some(value()?),
            "--sequence" => {
                let v = value()?;
                sequence = Some(
                    v.parse::<u64>()
                        .map_err(|_| format!("--sequence '{v}' is not an unsigned integer"))?,
                );
            }
            "--base-url" => base = Some(value()?),
            "--out" | "-o" => out = Some(PathBuf::from(value()?)),
            "--app" => app = Some(value()?),
            "--artifact" => artifact = Some(value()?),
            "--notes" => notes = Some(value()?),
            "--payload" => {
                let v = value()?;
                let (k, f) = v
                    .split_once('=')
                    .ok_or_else(|| format!("--payload '{v}': expected <target>=<file>"))?;
                payloads.push((k.to_owned(), PathBuf::from(f)));
            }
            other => return Err(format!("unexpected argument '{other}'")),
        }
    }
    if payloads.is_empty() {
        return Err("at least one --payload <target>=<file> is required".into());
    }
    Ok(WriteArgs {
        version: version.ok_or("missing --version")?,
        channel: channel.ok_or("missing --channel")?,
        sequence: sequence.ok_or("missing --sequence")?,
        base_url: base.ok_or("missing --base-url")?,
        payloads,
        out: out.ok_or("missing --out")?,
        app: app.unwrap_or_else(|| DEFAULT_APP.to_owned()),
        artifact: artifact.unwrap_or_else(|| DEFAULT_ARTIFACT.to_owned()),
        notes,
    })
}

fn write_cmd(args: &[String], key_env: Option<String>) -> Result<PathBuf, String> {
    let a = parse_write(args)?;
    let raw = key_env.ok_or_else(|| format!("refusing: {KEY_ENV} is not set"))?;
    let seed = decode_seed(&raw)?;
    check_version_channel(&a.version, &a.channel)?;
    let base = a.base_url.trim_end_matches('/');
    if !base.starts_with("https://") {
        return Err(format!("--base-url must start with https://, got '{base}'"));
    }
    let mut targets = Vec::new();
    for (key, path) in &a.payloads {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("'{}' has no file name", path.display()))?;
        let (size, sha256) = hash_file(path)?;
        targets.push(Target {
            key: key.clone(),
            url: format!("{base}/{name}"),
            size,
            sha256,
        });
    }
    let release = Release {
        app: a.app,
        artifact: a.artifact,
        channel: a.channel,
        sequence: a.sequence,
        version: a.version,
        notes: a.notes,
        targets,
    };
    let text = build_manifest(&release, &seed)?;
    if let Some(dir) = a.out.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(|e| format!("creating '{}': {e}", dir.display()))?;
    }
    fs::write(&a.out, text).map_err(|e| format!("writing '{}': {e}", a.out.display()))?;
    Ok(a.out)
}

fn verify_cmd(args: &[String]) -> Result<Verified, String> {
    let mut file = None;
    let mut pubkey = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--pubkey" => pubkey = Some(it.next().ok_or("--pubkey needs a value")?.clone()),
            other if file.is_none() && !other.starts_with("--") => file = Some(other.to_owned()),
            other => return Err(format!("unexpected argument '{other}'")),
        }
    }
    let file = file.ok_or("missing <latest.json>")?;
    let key = parse_pubkey(&pubkey.ok_or("missing --pubkey")?)?;
    let text = fs::read_to_string(&file).map_err(|e| format!("reading '{file}': {e}"))?;
    verify_manifest(&text, &key)
}

pub fn run(args: &[String]) -> i32 {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return 0;
    }
    let rest = &args[1..];
    match args[0].as_str() {
        "write" => match write_cmd(rest, std::env::var(KEY_ENV).ok()) {
            Ok(path) => {
                println!("{}", path.display());
                0
            }
            Err(msg) => {
                eprintln!("xtask manifest write: {msg}");
                1
            }
        },
        "verify" => match verify_cmd(rest) {
            Ok(v) => {
                println!(
                    "signatures ok: version {} channel {} sequence {}",
                    v.version, v.channel, v.sequence
                );
                for (name, size, sha) in &v.targets {
                    println!("  {name}  {size} bytes  sha256:{sha}");
                }
                0
            }
            Err(msg) => {
                eprintln!("xtask manifest verify: {msg}");
                1
            }
        },
        other => {
            eprintln!("xtask manifest: unknown command '{other}'\n{USAGE}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed(n: u8) -> [u8; 32] {
        let mut s = [0u8; 32];
        for (i, b) in s.iter_mut().enumerate() {
            *b = n.wrapping_mul(31).wrapping_add(i as u8);
        }
        s
    }

    fn pubkey(seed: &[u8; 32]) -> VerifyingKey {
        SigningKey::from_bytes(seed).verifying_key()
    }

    fn release(version: &str, channel: &str) -> Release {
        Release {
            app: "plodo".into(),
            artifact: "desktop".into(),
            channel: channel.into(),
            sequence: 7,
            version: version.into(),
            notes: None,
            targets: vec![
                Target {
                    key: "windows-x86_64".into(),
                    url: "https://example.test/dl/plodo-2.0.0-win-x64.zip".into(),
                    size: 1234,
                    sha256: "ab".repeat(32),
                },
                Target {
                    key: "darwin-aarch64".into(),
                    url: "https://example.test/dl/plodo-2.0.0-arm64-mac.zip".into(),
                    size: 99,
                    sha256: "cd".repeat(32),
                },
            ],
        }
    }

    fn stable() -> (String, VerifyingKey) {
        let s = seed(1);
        (
            build_manifest(&release("2.0.0", "stable"), &s).unwrap(),
            pubkey(&s),
        )
    }

    #[test]
    fn manifest_round_trip() {
        let (text, key) = stable();
        let v = verify_manifest(&text, &key).unwrap();
        assert_eq!(v.version, "2.0.0");
        assert_eq!(v.channel, "stable");
        assert_eq!(v.sequence, 7);
        assert_eq!(v.targets.len(), 2);
        assert_eq!(v.targets[0].0, "darwin-aarch64"); // sorted by key
    }

    #[test]
    fn manifest_flipped_byte_in_manifest_is_refused() {
        let (text, key) = stable();
        // the version, the size and the hash are each covered by the signature
        for (from, to) in [
            ("\"2.0.0\"", "\"2.0.1\""),
            ("1234", "1235"),
            ("abab", "abac"),
        ] {
            let bad = text.replacen(from, to, 1);
            assert_ne!(bad, text);
            assert!(
                verify_manifest(&bad, &key).is_err(),
                "{from} -> {to} was accepted"
            );
        }
    }

    #[test]
    fn manifest_flipped_byte_in_signature_is_refused() {
        let (text, key) = stable();
        let at = text.find("\"signature\": \"").unwrap() + "\"signature\": \"".len();
        let mut bytes = text.into_bytes();
        bytes[at] = if bytes[at] == b'A' { b'B' } else { b'A' };
        let bad = String::from_utf8(bytes).unwrap();
        assert!(verify_manifest(&bad, &key).is_err());
    }

    #[test]
    fn manifest_wrong_public_key_is_refused() {
        let (text, _) = stable();
        let other = pubkey(&seed(2));
        let err = verify_manifest(&text, &other).unwrap_err();
        assert!(err.contains("signature verification failed"), "{err}");
    }

    #[test]
    fn manifest_payload_hash_is_hash_of_file() {
        let dir = std::env::temp_dir().join(format!("plodo-manifest-hash-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("payload.zip");
        fs::write(&file, b"abc").unwrap();
        let (size, sha) = hash_file(&file).unwrap();
        assert_eq!(size, 3);
        // SHA-256("abc"), FIPS 180-2 test vector
        assert_eq!(
            sha,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn manifest_write_command_signs_and_verifies() {
        let dir = std::env::temp_dir().join(format!("plodo-manifest-cmd-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("plodo-2.0.0-beta.1-win-x64.zip");
        fs::write(&file, b"payload bytes").unwrap();
        let out = dir.join("out/latest.json");
        let s = seed(3);
        let payload = format!("windows-x86_64={}", file.display());
        let out_arg = out.display().to_string();
        let args: Vec<String> = [
            "--version",
            "2.0.0-beta.1",
            "--channel",
            "beta",
            "--sequence",
            "3",
            "--base-url",
            "https://example.test/releases/",
            "--payload",
            &payload,
            "--out",
            &out_arg,
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        // without the key it refuses
        assert!(write_cmd(&args, None).unwrap_err().contains("refusing"));
        write_cmd(&args, Some(STANDARD.encode(s))).unwrap();
        let text = fs::read_to_string(&out).unwrap();
        let v = verify_manifest(&text, &pubkey(&s)).unwrap();
        assert_eq!(v.channel, "beta");
        let (size, sha) = hash_file(&file).unwrap();
        assert_eq!(v.targets, vec![("windows-x86_64".to_string(), size, sha)]);
        assert!(text.contains("https://example.test/releases/plodo-2.0.0-beta.1-win-x64.zip"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn manifest_field_names_and_order_match_rune() {
        // Layout of rune-update's `write_manifest_json_pretty`
        // (crates/rune-update/src/packaging/manifest.rs), `notes` and `required` left out.
        let (text, _) = stable();
        let expected = format!(
            "{{\n  \"schema\": 1,\n  \"app\": \"plodo\",\n  \"artifact\": \"desktop\",\n  \"channel\": \"stable\",\n  \"sequence\": 7,\n  \"release\": {{\n    \"version\": \"2.0.0\",\n    \"rollout_percent\": 100,\n    \"targets\": {{\n      \"darwin-aarch64\": {{\n        \"url\": \"https://example.test/dl/plodo-2.0.0-arm64-mac.zip\",\n        \"size\": 99,\n        \"sha256\": \"{}\",\n        \"signature\": \"SIG\"\n      }},\n      \"windows-x86_64\": {{\n        \"url\": \"https://example.test/dl/plodo-2.0.0-win-x64.zip\",\n        \"size\": 1234,\n        \"sha256\": \"{}\",\n        \"signature\": \"SIG\"\n      }}\n    }}\n  }}\n}}\n",
            "cd".repeat(32),
            "ab".repeat(32)
        );
        let mut got = String::new();
        for line in text.lines() {
            if let Some(i) = line.find("\"signature\": \"") {
                got.push_str(&line[..i]);
                got.push_str("\"signature\": \"SIG\"");
                if line.ends_with(',') {
                    got.push(',');
                }
            } else {
                got.push_str(line);
            }
            got.push('\n');
        }
        assert_eq!(got, expected);
    }

    #[test]
    fn manifest_signing_message_has_ten_nul_terminated_fields() {
        let sha = "00".repeat(32);
        let m = signing_message(&Tuple {
            app: "a",
            artifact: "b",
            channel: "stable",
            sequence: 5,
            version: "1.0.0",
            target: "t",
            size: 9,
            sha256_hex: &sha,
        });
        let want =
            format!("rune-update-v1\0target\0a\0b\0stable\x005\x001.0.0\0t\x009\0sha256:{sha}\0");
        assert_eq!(m, want.into_bytes());
        assert_eq!(m.iter().filter(|b| **b == 0).count(), 10);
    }

    #[test]
    fn manifest_version_must_be_semver() {
        assert!(check_version_channel("2.0", "stable").is_err());
        assert!(check_version_channel("v2.0.0", "stable").is_err());
        assert!(check_version_channel("banana", "beta").is_err());
        assert!(build_manifest(&release("2.0", "stable"), &seed(1)).is_err());
    }

    #[test]
    fn manifest_beta_needs_prerelease_stable_forbids_it() {
        assert!(check_version_channel("2.0.0-beta.1", "beta").is_ok());
        assert!(check_version_channel("2.0.0", "stable").is_ok());
        assert!(check_version_channel("2.0.0", "beta").is_err());
        assert!(check_version_channel("2.0.0-beta.1", "stable").is_err());
        assert!(check_version_channel("2.0.0", "dev").is_err());
        assert!(build_manifest(&release("2.0.0", "beta"), &seed(1)).is_err());
        assert!(build_manifest(&release("2.0.0-beta.2", "stable"), &seed(1)).is_err());
    }

    #[test]
    fn manifest_refuses_empty_or_duplicate_targets() {
        let mut r = release("2.0.0", "stable");
        r.targets.clear();
        assert!(build_manifest(&r, &seed(1)).is_err());
        let mut r = release("2.0.0", "stable");
        r.targets[1].key = r.targets[0].key.clone();
        assert!(build_manifest(&r, &seed(1)).is_err());
    }
}
