//! Tests of the Apple signing scripts in `ci/`, run without any Apple credential: `setup-apple-signing.sh` with self-signed
//! certificates and a stand-in for `gh`, `sign-mac-download.sh` with an ad hoc signature and a stand-in for `xcrun`.

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use sha2::{Digest, Sha256};

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("plodo-applesign-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn script(name: &str) -> PathBuf {
    crate::ci::workspace_root().join("ci").join(name)
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn ran(command: &mut Command) -> String {
    let out = command.output().unwrap();
    assert!(out.status.success(), "{command:?}: {}", text(&out));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A program on a PATH of our own that writes what it was asked into `calls`.
fn stand_in(dir: &Path, name: &str, body: &str) -> String {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let path = bin.join(name);
    fs::write(&path, format!("#!/bin/bash\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    format!("{}:{}", bin.display(), std::env::var("PATH").unwrap())
}

fn certificate(dir: &Path, key: &str, out: &str, name: &str, team: &str) {
    ran(Command::new("/usr/bin/openssl")
        .current_dir(dir)
        .args(["req", "-new", "-x509", "-days", "2", "-outform", "der"])
        .args(["-key", key, "-out", out, "-subj"])
        .arg(format!("/CN={name}/OU={team}/O=Example")));
}

fn profile(dir: &Path, app_id: &str, cert: &str) {
    let base64 = ran(Command::new("base64").arg("-i").arg(dir.join(cert)));
    fs::write(
        dir.join("plodo.provisionprofile"),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>DeveloperCertificates</key><array><data>{}</data></array><key>Entitlements</key><dict><key>com.apple.application-identifier</key><string>TEAM123456.{app_id}</string><key>com.apple.developer.team-identifier</key><string>TEAM123456</string></dict></dict></plist>\n",
            base64.trim()
        ),
    )
    .unwrap();
}

#[test]
fn the_setup_script_checks_what_apple_issued_and_sets_the_secrets_without_showing_them() {
    let dir = tmp("setup");
    let files = dir.join("files");
    let calls = dir.join("calls");
    let path = stand_in(
        &dir,
        "gh",
        &format!(
            "body=; [ \"$1\" = secret ] && body=$(cat); echo \"$* <${{#body}}>\" >> '{}'",
            calls.display()
        ),
    );
    let run = |step: &str| {
        Command::new("bash")
            .arg(script("setup-apple-signing.sh"))
            .args([step])
            .arg(&files)
            .env("PATH", &path)
            .env("ASC_ISSUER_ID", "11111111-2222-3333-4444-555555555555")
            .env("MAC_STORE_APPLE_ID", "123456789")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap()
    };
    let called = || fs::read_to_string(&calls).unwrap_or_default();

    let out = run("prepare");
    assert!(out.status.success(), "{}", text(&out));
    for name in ["developer-id", "distribution", "installer"] {
        assert!(files.join(format!("{name}.certSigningRequest")).is_file());
        let mode = fs::metadata(files.join(format!("{name}.key")))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "{name}.key is private");
    }
    let key = fs::read_to_string(files.join("developer-id.key")).unwrap();
    assert!(run("prepare").status.success(), "a second run keeps");
    assert_eq!(
        fs::read_to_string(files.join("developer-id.key")).unwrap(),
        key
    );
    assert!(!run("finish").status.success(), "nothing downloaded yet");

    // What the portals hand out, under names of the owner's choosing.
    certificate(
        &files,
        "developer-id.key",
        "developerID_application.cer",
        "Developer ID Application: Example",
        "TEAM123456",
    );
    certificate(
        &files,
        "distribution.key",
        "distribution.cer",
        "Apple Distribution: Example",
        "TEAM123456",
    );
    certificate(
        &files,
        "installer.key",
        "mac_installer.cer",
        "3rd Party Mac Developer Installer: Example",
        "TEAM123456",
    );
    fs::write(
        files.join("AuthKey_ABC123DEFG.p8"),
        "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----\n",
    )
    .unwrap();

    profile(&files, "com.example.other", "distribution.cer");
    let out = run("finish");
    assert!(
        !out.status.success(),
        "a profile of another app: {}",
        text(&out)
    );
    profile(&files, "io.plodo.presenter", "developerID_application.cer");
    let out = run("finish");
    assert!(
        !out.status.success(),
        "a profile of another certificate: {}",
        text(&out)
    );
    assert_eq!(
        called(),
        "",
        "nothing is set before everything has been checked"
    );

    profile(&files, "io.plodo.presenter", "distribution.cer");
    let out = run("finish");
    assert!(out.status.success(), "{}", text(&out));
    let calls = called();
    for (environment, secret) in [
        ("macos-signing", "APPLE_CERT_P12_BASE64"),
        ("macos-signing", "APPLE_CERT_PASSWORD"),
        ("macos-signing", "APPLE_NOTARY_KEY_P8_BASE64"),
        ("macos-signing", "APPLE_NOTARY_KEY_ID"),
        ("macos-signing", "APPLE_NOTARY_ISSUER_ID"),
        ("mac-app-store", "MAC_APP_CERT_P12_BASE64"),
        ("mac-app-store", "MAC_INSTALLER_CERT_P12_BASE64"),
        ("mac-app-store", "MAC_CERT_PASSWORD"),
        ("mac-app-store", "MAC_PROVISIONING_PROFILE_BASE64"),
        ("mac-app-store", "ASC_API_KEY_P8_BASE64"),
        ("mac-app-store", "ASC_API_KEY_ID"),
        ("mac-app-store", "ASC_API_ISSUER_ID"),
    ] {
        let line = calls
            .lines()
            .find(|l| l.starts_with(&format!("secret set {secret} ")))
            .unwrap_or_else(|| panic!("{secret} is not set:\n{calls}"));
        assert!(line.contains(&format!("--env {environment}")), "{line}");
        assert!(!line.ends_with("<0>"), "empty: {line}");
    }
    assert!(
        !calls.contains("MAC_SIGNING") && !calls.contains("MAC_STORE_PUBLISH"),
        "turning on stays the owner's: {calls}"
    );
    let shown = text(&out);
    for secret in ["BEGIN PRIVATE KEY", "11111111-2222", "ABC123DEFG", "MII"] {
        assert!(
            !shown.contains(secret) && !calls.contains(secret),
            "{secret}: {shown}{calls}"
        );
    }

    // The key bundle is one macOS can read: into a keychain of its own, which is not put on the search list.
    let keychain = dir.join("t.keychain-db");
    ran(Command::new("security")
        .args(["create-keychain", "-p", "t"])
        .arg(&keychain));
    let pass = fs::read_to_string(files.join("p12-password")).unwrap();
    let import = Command::new("security")
        .arg("import")
        .arg(files.join("developer-id.p12"))
        .args(["-P", pass.trim(), "-f", "pkcs12", "-k"])
        .arg(&keychain)
        .output()
        .unwrap();
    let identities = ran(Command::new("security").arg("find-identity").arg(&keychain));
    ran(Command::new("security")
        .arg("delete-keychain")
        .arg(&keychain));
    assert!(import.status.success(), "{}", text(&import));
    assert!(
        identities.contains("Developer ID Application: Example"),
        "{identities}"
    );

    certificate(
        &files,
        "installer.key",
        "mac_installer.cer",
        "3rd Party Mac Developer Installer: Example",
        "OTHERTEAM0",
    );
    assert!(!run("finish").status.success(), "two teams");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_download_is_signed_notarized_and_the_receipt_says_what_the_files_are() {
    let dir = tmp("download");
    let bundle = dir.join("bundle");
    let app = dir.join("plodo.app");
    fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    fs::create_dir_all(&bundle).unwrap();
    fs::copy("/usr/bin/true", app.join("Contents/MacOS/plodo")).unwrap();
    fs::write(
        app.join("Contents/Info.plist"),
        "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>io.plodo.presenter</string><key>CFBundleExecutable</key><string>plodo</string></dict></plist>",
    )
    .unwrap();
    let zip = bundle.join("plodo-macos-aarch64.app.zip");
    let receipt = bundle.join("plodo.bundle.json");
    let dmg = bundle.join("plodo-macos-aarch64.dmg");
    let fresh = || {
        let _ = fs::remove_file(&zip);
        ran(Command::new("ditto")
            .args(["-c", "-k", "--keepParent"])
            .arg(&app)
            .arg(&zip));
        fs::write(
            &receipt,
            r#"{"schema":1,"signed":true,"notarized":false,"artifacts":[{"format":"app","path":"/elsewhere/plodo.app","bytes":1,"sha256":null},{"format":"app-zip","path":"/elsewhere/plodo-macos-aarch64.app.zip","bytes":1,"sha256":"00","blake3":"00"}]}"#,
        )
        .unwrap();
        fs::write(&dmg, "old").unwrap();
    };
    let calls = dir.join("calls");
    let status = dir.join("status");
    let path = stand_in(
        &dir,
        "xcrun",
        &format!(
            "echo \"$*\" >> '{}'; [ \"$1 $2\" != 'notarytool submit' ] || printf '{{\"id\":\"i\",\"status\":\"%s\"}}\\n' \"$(cat '{}')\"",
            calls.display(),
            status.display()
        ),
    );
    let icns = crate::ci::workspace_root().join("packaging/plodo.icns");
    let sign = || {
        Command::new("bash")
            .arg(script("sign-mac-download.sh"))
            .arg(&bundle)
            .arg(&icns)
            .env("PATH", &path)
            .env("APPLE_SIGN_IDENTITY", "-")
            .env("APPLE_NOTARY_KEY", "/nowhere/key.p8")
            .env("APPLE_NOTARY_KEY_ID", "K")
            .env("APPLE_NOTARY_ISSUER_ID", "I")
            .output()
            .unwrap()
    };

    fresh();
    fs::write(&status, "Invalid").unwrap();
    let out = sign();
    assert!(!out.status.success(), "Apple said no: {}", text(&out));
    assert!(
        fs::read_to_string(&calls)
            .unwrap()
            .contains("notarytool log i")
    );

    fresh();
    fs::write(&calls, "").unwrap();
    fs::write(&status, "Accepted").unwrap();
    let out = sign();
    assert!(out.status.success(), "{}", text(&out));
    let calls = fs::read_to_string(&calls).unwrap();
    assert_eq!(
        calls.matches("notarytool submit").count(),
        2,
        "the app and the image: {calls}"
    );
    assert_eq!(calls.matches("stapler staple").count(), 2, "{calls}");

    let unpacked = dir.join("unpacked");
    ran(Command::new("ditto")
        .args(["-x", "-k"])
        .arg(&zip)
        .arg(&unpacked));
    let signature = Command::new("codesign")
        .args(["-dv"])
        .arg(unpacked.join("plodo.app"))
        .output()
        .unwrap();
    assert!(
        text(&signature).contains("runtime"),
        "hardened runtime: {}",
        text(&signature)
    );
    let written: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&receipt).unwrap()).unwrap();
    let entry = &written["artifacts"][1];
    let bytes = fs::read(&zip).unwrap();
    let sha: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(entry["bytes"], bytes.len());
    assert_eq!(entry["sha256"], sha.as_str());
    assert!(entry["blake3"].is_null());
    assert_eq!(written["notarized"], true);
    assert!(fs::metadata(&dmg).unwrap().len() > 100, "a new disk image");
    fs::remove_dir_all(dir).unwrap();
}
