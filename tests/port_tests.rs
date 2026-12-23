//! Ports of the Python test_dep_radar.py tests, plus checks for the scanner itself.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use depradar::{
    clean, collect, html_report, json_for_script, parse_package_json, parse_toml_versions,
    render_html, render_term, repo_of, Libs,
};
use tempfile::tempdir;

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

// ---- ported from the Python tests ----

#[test]
fn json_for_script_has_no_script_breakout() {
    let evil = "</script><script>alert(1)</script>";
    let rows = vec![BTreeMap::from([("lib", evil), ("v", "a&b>c")])];
    let out = json_for_script(&rows);
    assert!(!out.contains('<') && !out.contains('>') && !out.contains('&'));
    let back: Vec<BTreeMap<String, String>> = serde_json::from_str(&out).unwrap();
    assert_eq!(back[0]["lib"], evil);
    assert_eq!(back[0]["v"], "a&b>c");
}

#[test]
fn clean_strips_ansi_and_newlines() {
    assert_eq!(clean("a\x1b[2Jb\nc\u{9b}d"), "a[2Jbcd");
}

#[test]
fn non_object_json_is_ignored() {
    let d = tempdir().unwrap();
    write(d.path(), "package.json", "[1, 2]");
    assert!(parse_package_json(&d.path().join("package.json")).is_empty());
}

#[test]
fn package_json_reads_deps() {
    let d = tempdir().unwrap();
    write(
        d.path(),
        "package.json",
        r#"{"dependencies": {"x": "^1.2.3"}, "devDependencies": {"y": "~2.0.0"}}"#,
    );
    let got = parse_package_json(&d.path().join("package.json"));
    assert_eq!(
        got,
        BTreeMap::from([
            ("npm:x".to_string(), "1.2.3".to_string()),
            ("npm:y".to_string(), "2.0.0".to_string())
        ])
    );
}

#[test]
fn hostile_name_stays_inside_script_and_no_open() {
    let evil = "npm:</script><img src=x onerror=alert(1)>";
    let mut libs = Libs::new();
    libs.entry(evil.to_string())
        .or_default()
        .entry("1.0".into())
        .or_default()
        .insert("r1".into());
    libs.entry(evil.to_string())
        .or_default()
        .entry("2.0".into())
        .or_default()
        .insert("r2".into());
    let d = tempdir().unwrap();
    let out = render_html(&libs, d.path(), false).unwrap();
    let html = fs::read_to_string(out).unwrap();
    assert_eq!(html.matches("</script>").count(), 1);
    assert!(!html.contains("<img"));
}

// ---- scanner behaviour ----

#[test]
fn toml_reads_only_the_versions_block() {
    let d = tempdir().unwrap();
    write(
        d.path(),
        "gradle/libs.versions.toml",
        "[versions]\nkotlin = \"1.9.22\"\nagp=\"8.3.0\"\n\n[libraries]\nfoo = \"nope\"\n",
    );
    let got = parse_toml_versions(&d.path().join("gradle/libs.versions.toml"));
    assert_eq!(got.len(), 2);
    assert_eq!(got["gradle:kotlin"], "1.9.22");
    assert_eq!(got["gradle:agp"], "8.3.0");
}

#[test]
fn bad_or_missing_files_give_empty_results() {
    let d = tempdir().unwrap();
    write(d.path(), "package.json", "{not json");
    assert!(parse_package_json(&d.path().join("package.json")).is_empty());
    assert!(parse_package_json(&d.path().join("absent.json")).is_empty());
    assert!(parse_toml_versions(&d.path().join("absent.toml")).is_empty());
}

#[test]
fn repo_of_uses_nearest_git_root() {
    let d = tempdir().unwrap();
    fs::create_dir_all(d.path().join("web/.git")).unwrap();
    write(d.path(), "web/packages/ui/package.json", "{}");
    write(d.path(), "loose/package.json", "{}");
    assert_eq!(
        repo_of(&d.path().join("web/packages/ui/package.json"), d.path()),
        "web"
    );
    assert_eq!(
        repo_of(&d.path().join("loose/package.json"), d.path()),
        "loose"
    );
}

#[test]
fn collect_finds_drift_and_prunes_vendored_folders() {
    let d = tempdir().unwrap();
    for (repo, react) in [("a", "^18.2.0"), ("b", "17.0.2")] {
        fs::create_dir_all(d.path().join(repo).join(".git")).unwrap();
        write(
            d.path(),
            &format!("{repo}/package.json"),
            &format!(r#"{{"dependencies":{{"react":"{react}"}}}}"#),
        );
    }
    write(
        d.path(),
        "a/node_modules/x/package.json",
        r#"{"dependencies":{"react":"0.0.1"}}"#,
    );
    write(
        d.path(),
        "a/.github/package.json",
        r#"{"dependencies":{"react":"0.0.2"}}"#,
    );
    let libs = collect(d.path());
    let react = &libs["npm:react"];
    assert_eq!(react.len(), 2);
    assert!(react["18.2.0"].contains("a") && react["17.0.2"].contains("b"));
}

#[test]
fn terminal_report_lists_drift_and_optionally_singles() {
    let mut libs = Libs::new();
    for (v, r) in [("1.0", "r1"), ("2.0", "r2")] {
        libs.entry("npm:drifty".into())
            .or_default()
            .entry(v.into())
            .or_default()
            .insert(r.into());
    }
    libs.entry("npm:steady".into())
        .or_default()
        .entry("3.0".into())
        .or_default()
        .insert("r1".into());
    let short = render_term(&libs, false);
    assert!(short.contains("2 libraries, 1 with version drift"));
    assert!(short.contains("npm:drifty") && !short.contains("npm:steady"));
    assert!(render_term(&libs, true).contains("npm:steady"));
}

#[test]
fn html_report_has_data_and_count() {
    let mut libs = Libs::new();
    libs.entry("npm:x".into())
        .or_default()
        .entry("1.0".into())
        .or_default()
        .insert("r1".into());
    let html = html_report(&libs, "2026-01-01 00:00 UTC");
    assert!(html.contains("1 libraries \u{b7} 2026-01-01 00:00 UTC"));
    assert!(html.contains(r#""lib":"npm:x""#));
}
