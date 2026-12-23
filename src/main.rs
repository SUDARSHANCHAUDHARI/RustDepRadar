use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;

use depradar::{collect, render_html, render_term, ABOUT};

/// DepRadar: dependency version drift.
#[derive(Parser)]
#[command(
    name = "depradar",
    version,
    about = "DepRadar \u{2014} dependency version drift"
)]
struct Args {
    /// Write dep-report.html (in the current folder) instead of the terminal report
    #[arg(long)]
    html: bool,
    /// Also list single-version libs (terminal)
    #[arg(long)]
    all: bool,
    /// Folder to scan
    #[arg(long, default_value_os_t = default_root())]
    root: PathBuf,
    /// Do not open the HTML report
    #[arg(long)]
    no_open: bool,
    /// Show author info and exit
    #[arg(long)]
    about: bool,
}

fn default_root() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join("SUDARSHAN_CODE").join("sudarshan_repos")
}

fn main() -> ExitCode {
    // Default SIGPIPE so `depradar | head` exits quietly instead of panicking.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let a = Args::parse();
    if a.about {
        println!("{ABOUT}");
        return ExitCode::SUCCESS;
    }
    if !a.root.is_dir() {
        eprintln!(
            "depradar: --root {} is not a readable directory",
            a.root.display()
        );
        return ExitCode::from(2);
    }
    let libs = collect(&a.root);
    if a.html {
        let dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        if let Err(e) = render_html(&libs, &dir, !a.no_open) {
            eprintln!("depradar: cannot write report: {e}");
            return ExitCode::FAILURE;
        }
    } else {
        print!("{}", render_term(&libs, a.all));
    }
    ExitCode::SUCCESS
}
