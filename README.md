# RustDepRadar

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)
![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux-lightgrey)

> Find libraries pinned to different versions across your repos, scanning all manifests in parallel.

**RustDepRadar** is a Rust port of my Python tool [DepRadar](https://github.com/SUDARSHANCHAUDHARI/DepRadar). It reads the declared dependency versions in every repo under a folder and flags drift: the same library pinned to different versions in different repos. It works offline and reads files in parallel.

## Overview

With many repos, the same library slowly ends up at three or four different versions. RustDepRadar collects every declared version, groups them by library, and shows the ones that disagree. It can print a terminal report or write a searchable HTML page.

## Features

- Reads Gradle version catalogs (`gradle/libs.versions.toml`, the `[versions]` block).
- Reads npm `package.json` (`dependencies` and `devDependencies`).
- Parallel folder walk and parallel parsing (rayon).
- Skips `node_modules`, `build`, `.gradle`, `Pods`, `dist`, `.next`, `vendor`, virtual envs and hidden git folders.
- Terminal drift report, worst offenders first.
- `--all` also lists libraries that have a single version.
- `--html` writes a filterable `dep-report.html` and opens it (use `--no-open` to skip).
- Control characters in scanned names are stripped before printing, and the HTML data is escaped against script breakout.

## Usage

```bash
cargo build --release

./target/release/depradar                  # terminal drift report
./target/release/depradar --root PATH      # scan another folder
./target/release/depradar --all            # include single-version libraries
./target/release/depradar --html           # write dep-report.html and open it
./target/release/depradar --html --no-open
./target/release/depradar --about
```

The default root is `~/SUDARSHAN_CODE/sudarshan_repos`, the same as the Python tool. The HTML report is written to the current folder and opened with `open` (macOS) or `xdg-open` (Linux).

To install it on your PATH instead: `cargo install --path .`, then run `depradar --version`.

Exit codes: `0` on success (drift is reported, not an error), `1` if the HTML report cannot be written, `2` for a bad argument or a `--root` that is not a readable directory.

## Requirements

- Rust 1.75 or newer

## Tech Stack

- Rust 2021
- clap for the command line
- rayon for parallel scanning
- regex, serde and serde_json for parsing

## License

MIT © 2026 Sudarshan Kishor Chaudhari (SudarshanTechLabs) — see [LICENSE](LICENSE).

---

## About

I'm Sudarshan Kishor Chaudhari, a Senior Quality Engineer, Test Automation specialist, and AI systems builder based in Bangkok, Thailand.

I have 13+ years of experience in software quality engineering, working across SaaS, fintech, gaming, web, mobile, cloud, and digital signage platforms. My background combines hands-on test automation with QA leadership, test strategy, CI/CD, release quality, production investigation, and cross-platform validation.

Alongside my professional QA career, I run [SudarshanTechLabs](https://sudarshantechlabs.com/), my independent engineering and product lab where I design, build, test, and ship software across Android, web, AI, cybersecurity, developer tooling, and cross-platform applications.

### What I work on

- ⚙️ **Quality Engineering & Test Automation** — Playwright, Selenium, Cypress, Appium, API testing, automation frameworks, end-to-end testing, CI/CD, release gates, GitHub Actions, risk-based testing, and production validation
- 🤖 **AI Systems & Automation** — AI agents, multi-agent orchestration, MCP servers, AI-assisted QA, prompt tooling, developer workflows, automation systems, and Claude Code plugins
- 📱 **Mobile & Cross-Platform Applications** — Android applications built with Kotlin and Jetpack Compose, Google Play releases, automated build and publishing pipelines, and cross-platform development spanning iOS, web, Windows, and macOS
- 🌐 **Web Applications & Platforms** — Full-stack applications using Next.js, TypeScript, Firebase, Cloudflare, REST APIs, and modern web infrastructure
- 🛠️ **Developer Tooling & CLI Engineering** — Rust, Python, TypeScript, CLI utilities, multi-repository tooling, build automation, release tooling, and engineering productivity systems
- 🛡️ **Cybersecurity & Observability** — Threat detection, log analysis, security auditing, vulnerability assessment, monitoring, and security-focused developer tools
- 📺 **Digital Signage & Device Platforms** — Content validation, playback testing, device compatibility, production investigation, monitoring, and QA across diverse hardware and operating-system environments

My work sits at the intersection of quality engineering, automation, AI, and software development. I approach products with a QA mindset from the beginning: understanding failure modes, designing for testability, automating repetitive work, and building release confidence into the engineering process.

Through SudarshanTechLabs, I also build products and tools from idea to production, covering architecture, development, testing, CI/CD, release automation, monitoring, and ongoing maintenance.

🌐 [sudarshantechlabs.com](https://sudarshantechlabs.com/) · 💼 [LinkedIn](https://linkedin.com/in/sudarshan-chaudhari) · 🐙 [GitHub](https://github.com/SUDARSHANCHAUDHARI) · ✉️ [sunny.sudarshan@gmail.com](mailto:sunny.sudarshan@gmail.com)
