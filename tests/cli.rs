use std::fs;
use std::process::{Command, Stdio};

use tempfile::tempdir;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_depradar"))
}

#[test]
fn missing_root_is_an_error() {
    let out = bin()
        .args(["--root", "/definitely/not/here"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("not a readable directory"));
}

#[test]
fn version_flag_prints_version() {
    let out = bin().arg("--version").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn reports_drift_end_to_end() {
    let d = tempdir().unwrap();
    for (repo, ver) in [("r1", "^18.0.0"), ("r2", "~17.0.2")] {
        fs::create_dir_all(d.path().join(repo).join(".git")).unwrap();
        fs::write(
            d.path().join(repo).join("package.json"),
            format!(r#"{{"dependencies":{{"react":"{ver}"}}}}"#),
        )
        .unwrap();
    }
    fs::write(d.path().join("r2/broken.json"), "{").unwrap();
    let out = bin().arg("--root").arg(d.path()).output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("npm:react") && text.contains("17.0.2") && text.contains("18.0.0"));
}

#[test]
fn malformed_manifest_does_not_fail_the_scan() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("package.json"), "{not json").unwrap();
    let out = bin().arg("--root").arg(d.path()).output().unwrap();
    assert!(out.status.success());
}

#[test]
fn closed_stdout_does_not_panic() {
    let d = tempdir().unwrap();
    for i in 0..200 {
        fs::create_dir_all(d.path().join(format!("r{i}/.git"))).unwrap();
        fs::write(
            d.path().join(format!("r{i}/package.json")),
            format!(
                r#"{{"dependencies":{{"lib{}":"1.0.{i}","other":"{i}.0.0"}}}}"#,
                i % 7
            ),
        )
        .unwrap();
    }
    let mut child = bin()
        .arg("--root")
        .arg(d.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let out = child.wait_with_output().unwrap();
    assert!(!String::from_utf8_lossy(&out.stderr).contains("panicked"));
}

#[test]
fn default_root_is_the_current_folder() {
    let d = tempdir().unwrap();
    for (repo, version) in [("a", "17.0.2"), ("b", "18.0.0")] {
        fs::create_dir_all(d.path().join(repo).join(".git")).unwrap();
        fs::write(
            d.path().join(repo).join("package.json"),
            format!(r#"{{"dependencies":{{"react":"{version}"}}}}"#),
        )
        .unwrap();
    }
    let out = bin().current_dir(d.path()).output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("npm:react") && text.contains("17.0.2") && text.contains("18.0.0"));
}
