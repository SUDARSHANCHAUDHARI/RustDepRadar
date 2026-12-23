//! DepRadar core: inventory declared dependency versions across repos and flag drift,
//! the same library pinned to different versions in different repos. Offline.
//!
//! Sources:
//!   Gradle version catalogs (`gradle/libs.versions.toml`, the `[versions]` block)
//!   npm (`package.json` dependencies and devDependencies)

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use rayon::prelude::*;
use regex::Regex;
use serde::Serialize;

pub const W: &str = "\x1b[0m";
pub const B: &str = "\x1b[1m";
pub const DIM: &str = "\x1b[90m";
pub const Y: &str = "\x1b[33m";
pub const R: &str = "\x1b[31m";

pub const ABOUT: &str = "\n  DepRadar v1.0\n  Author:  Sudarshan Chaudhari\n  Company: SudarshanTechLabs\n  \u{a9} 2026 SudarshanTechLabs. All rights reserved.\n  sunny.sudarshan@gmail.com\n";

const PRUNE: [&str; 11] = [
    "node_modules",
    "build",
    ".gradle",
    "DerivedData",
    "graphify-out",
    "Pods",
    ".venv",
    "venv",
    "dist",
    ".next",
    "vendor",
];

/// library -> version -> repos that declare it.
pub type Libs = BTreeMap<String, BTreeMap<String, BTreeSet<String>>>;

/// Strip control chars (ANSI escapes) from scanned names before printing.
pub fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(*c as u32, 0x00..=0x1f | 0x7f..=0x9f))
        .collect()
}

/// JSON safe to embed inside `<script>`: no `</script>` breakout from scanned data.
pub fn json_for_script<T: Serialize>(obj: &T) -> String {
    serde_json::to_string(obj)
        .unwrap_or_else(|_| "[]".into())
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
}

fn rel_to(p: &Path, root: &Path) -> Option<String> {
    p.strip_prefix(root).ok().map(|r| {
        let s = r.display().to_string();
        if s.is_empty() {
            ".".to_string()
        } else {
            s
        }
    })
}

/// The repo a file belongs to: its nearest ancestor with a `.git`, relative to `root`.
pub fn repo_of(path: &Path, root: &Path) -> String {
    let mut p = path;
    while p != root {
        let Some(parent) = p.parent() else { break };
        if p.join(".git").exists() {
            return rel_to(p, root).unwrap_or_else(|| name_of(p));
        }
        p = parent;
    }
    let parent = path.parent().unwrap_or(path);
    rel_to(parent, root).unwrap_or_else(|| name_of(parent))
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn is_manifest(name: &str) -> bool {
    name == "libs.versions.toml" || name == "package.json"
}

fn skip_dir(name: &str) -> bool {
    PRUNE.contains(&name) || name == ".worktrees" || name == ".claude" || name.starts_with(".git")
}

/// Find every manifest under `root`, walking subfolders in parallel.
pub fn find_manifests(root: &Path) -> Vec<PathBuf> {
    let mut files = walk(root);
    files.sort();
    files
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        if ft.is_dir() {
            if !skip_dir(&name) {
                subdirs.push(entry.path());
            }
        } else if is_manifest(&name) && (ft.is_file() || entry.path().is_file()) {
            files.push(entry.path()); // a symlink to a file counts, a symlink to a dir does not
        }
    }
    let nested: Vec<PathBuf> = subdirs.par_iter().flat_map(|d| walk(d)).collect();
    files.extend(nested);
    files
}

fn read_text(fp: &Path) -> Option<String> {
    fs::read(fp)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

fn versions_block_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)\[versions\](.*?)(?:\n\[|\z)").expect("valid regex"))
}

fn version_line_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"^\s*([A-Za-z0-9_\-]+)\s*=\s*"([^"]+)""#).expect("valid regex"))
}

/// Parse the `[versions]` block of a Gradle version catalog.
pub fn parse_toml_versions(fp: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(text) = read_text(fp) else {
        return out;
    };
    let Some(m) = versions_block_re().captures(&text) else {
        return out;
    };
    for line in m[1].lines() {
        if let Some(mm) = version_line_re().captures(line) {
            out.insert(format!("gradle:{}", &mm[1]), mm[2].to_string());
        }
    }
    out
}

/// Parse dependencies and devDependencies of a `package.json`.
pub fn parse_package_json(fp: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(text) = read_text(fp) else {
        return out;
    };
    let Ok(serde_json::Value::Object(data)) = serde_json::from_str::<serde_json::Value>(&text)
    else {
        return out;
    };
    for section in ["dependencies", "devDependencies"] {
        if let Some(serde_json::Value::Object(deps)) = data.get(section) {
            for (name, ver) in deps {
                if let serde_json::Value::String(v) = ver {
                    out.insert(
                        format!("npm:{name}"),
                        v.trim_start_matches(['^', '~']).to_string(),
                    );
                }
            }
        }
    }
    out
}

/// Scan `root`: find manifests in parallel, parse them in parallel, merge the results.
pub fn collect(root: &Path) -> Libs {
    let parsed: Vec<(String, BTreeMap<String, String>)> = find_manifests(root)
        .par_iter()
        .map(|fp| {
            let name = fp
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let found = if name == "libs.versions.toml" {
                parse_toml_versions(fp)
            } else {
                parse_package_json(fp)
            };
            (repo_of(fp, root), found)
        })
        .collect();
    let mut libs = Libs::new();
    for (repo, found) in parsed {
        for (lib, ver) in found {
            libs.entry(lib)
                .or_default()
                .entry(ver)
                .or_default()
                .insert(repo.clone());
        }
    }
    libs
}

/// Versions of one library, most-used first (ties by version string).
fn ranked(vers: &BTreeMap<String, BTreeSet<String>>) -> Vec<(&String, &BTreeSet<String>)> {
    let mut v: Vec<_> = vers.iter().collect();
    v.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(b.0)));
    v
}

/// The terminal drift report as a string.
pub fn render_term(libs: &Libs, show_all: bool) -> String {
    let drift: Vec<(&String, &BTreeMap<String, BTreeSet<String>>)> =
        libs.iter().filter(|(_, v)| v.len() > 1).collect();
    let single = libs.len() - drift.len();
    let mut out = String::new();
    out += &format!(
        "\n{B}  DepRadar \u{2014} {} libraries, {} with version drift{W}\n",
        libs.len(),
        drift.len()
    );
    out += &format!("  {DIM}{single} pinned to a single version across the portfolio{W}\n\n");
    let mut items = drift;
    items.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(b.0)));
    for (lib, vers) in items {
        let n = vers.len();
        let col = if n >= 4 { R } else { Y };
        out += &format!("  {col}{:<40}{W} {n} versions\n", clean(lib));
        for (ver, repos) in ranked(vers) {
            let shown: Vec<&str> = repos.iter().take(3).map(String::as_str).collect();
            let more = if repos.len() > 3 { "\u{2026}" } else { "" };
            out += &format!(
                "      {:<16} {DIM}{} repo(s): {}{more}{W}\n",
                clean(ver),
                repos.len(),
                clean(&shown.join(", "))
            );
        }
    }
    if show_all {
        out += &format!("\n{B}  SINGLE-VERSION LIBS{W}\n");
        for (lib, vers) in libs {
            if let (1, Some(ver)) = (vers.len(), vers.keys().next()) {
                out += &format!("  {:<40} {}\n", clean(lib), clean(ver));
            }
        }
    }
    out.push('\n');
    out
}

#[derive(Serialize)]
struct VersionRow {
    v: String,
    repos: Vec<String>,
}

#[derive(Serialize)]
struct LibRow {
    lib: String,
    count: usize,
    versions: Vec<VersionRow>,
}

const HTML_HEAD: &str = r##"<!DOCTYPE html><html lang="en"><head><meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0"><title>DepRadar</title><style>
*{box-sizing:border-box;margin:0;padding:0}body{background:#0d0d0d;color:#e0e0e0;font-family:-apple-system,BlinkMacSystemFont,sans-serif;font-size:13px}
.header{background:#161616;border-bottom:1px solid #252525;padding:18px 28px}.header h1{font-size:18px;color:#fff}
.header .sub{font-size:12px;color:#666;margin-top:3px}.controls{margin-top:12px}
input{background:#1a1a1a;border:1px solid #2a2a2a;color:#e0e0e0;border-radius:8px;padding:8px 12px;width:280px}
.main{padding:16px 28px;max-width:1000px}
.lib{background:#161616;border:1px solid #222;border-radius:10px;padding:12px 16px;margin-bottom:10px}
.lib-top{display:flex;align-items:center;gap:10px}
.lname{font-weight:600;color:#ddd}.badge{margin-left:auto;font-size:11px;font-weight:700;padding:2px 8px;border-radius:5px}
.b1{background:#1e3a2e;color:#4ade80}.b2{background:#78350f;color:#fcd34d}.b4{background:#7f1d1d;color:#fca5a5}
.ver{display:flex;gap:10px;padding:5px 0 0 4px;font-size:12px}.vn{color:#93c5fd;width:150px;flex-shrink:0}.vr{color:#777}
</style></head><body>
<div class="header"><h1>DepRadar</h1><div class="sub">"##;

const HTML_MID: &str = r##"</div>
<div class="controls"><input id="q" placeholder="Filter library…" oninput="render()"><label style="margin-left:12px;color:#888"><input type="checkbox" id="drift" checked onchange="render()"> drift only</label></div></div>
<div class="main" id="list"></div>
<script>
const DATA="##;

const HTML_TAIL: &str = r##";
function esc(s){const d=document.createElement('div');d.textContent=s;return d.innerHTML}
function render(){
const q=document.getElementById('q').value.toLowerCase();const driftOnly=document.getElementById('drift').checked;
let rows=DATA.filter(r=>r.lib.toLowerCase().includes(q)&&(!driftOnly||r.count>1));
document.getElementById('list').innerHTML=rows.map(r=>{
const bc=r.count>=4?'b4':r.count>1?'b2':'b1';
return `<div class="lib"><div class="lib-top"><span class="lname">${esc(r.lib)}</span><span class="badge ${bc}">${r.count} version${r.count>1?'s':''}</span></div>
${r.versions.map(v=>`<div class="ver"><span class="vn">${esc(v.v)}</span><span class="vr">${v.repos.length} repo(s): ${esc(v.repos.slice(0,4).join(', '))}${v.repos.length>4?'…':''}</span></div>`).join('')}</div>`;
}).join('')||'<div style="color:#444;text-align:center;padding:40px">No matches.</div>';
}
render();
</script>
<footer style="text-align:center;color:#555;font-size:11px;padding:20px 28px;border-top:1px solid #222;margin-top:12px">DepRadar v1.0 · Sudarshan Chaudhari · SudarshanTechLabs · © 2026 SudarshanTechLabs. All rights reserved. · <a href="mailto:sunny.sudarshan@gmail.com" style="color:#7c9cff">sunny.sudarshan@gmail.com</a></footer>
</body></html>"##;

/// Build the HTML report text.
pub fn html_report(libs: &Libs, generated: &str) -> String {
    let mut rows: Vec<LibRow> = libs
        .iter()
        .map(|(lib, vers)| LibRow {
            lib: lib.clone(),
            count: vers.len(),
            versions: ranked(vers)
                .into_iter()
                .map(|(v, r)| VersionRow {
                    v: v.clone(),
                    repos: r.iter().cloned().collect(),
                })
                .collect(),
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.count));
    format!(
        "{HTML_HEAD}{} libraries \u{b7} {generated}{HTML_MID}{}{HTML_TAIL}",
        libs.len(),
        json_for_script(&rows)
    )
}

/// Write `dep-report.html` into `out_dir`, print where, and optionally open it.
pub fn render_html(libs: &Libs, out_dir: &Path, open_after: bool) -> io::Result<PathBuf> {
    let generated = chrono::Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
    let out = out_dir.join("dep-report.html");
    fs::write(&out, html_report(libs, &generated))?;
    let kb = fs::metadata(&out)?.len() / 1024;
    println!("  wrote {}  ({kb}KB, {} libs)", out.display(), libs.len());
    if open_after {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let _ = Command::new(opener).arg(&out).status();
    }
    Ok(out)
}
