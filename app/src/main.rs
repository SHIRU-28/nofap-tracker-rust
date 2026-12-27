//! NoFap Tracker — cross-platform CPU-rendered widget (tiny-skia).
//!
//! Platform-free `Core` state/logic lives in `core.rs`; OS window/event
//! loops live in `platform/` (Linux layer-shell today; Windows/macOS in
//! Task 2). Rendering is CPU-only and redraw-on-demand: idle is ~0% CPU/GPU.
//!
//! CLI: --check-data, --import-data <path>, --data-dir <path>,
//!      --output-index N (Linux), --anchor <where> (Linux),
//!      --tab <name>, --insights-mode <0|1>

mod core;
mod model;
mod platform;
mod render;
mod text;

use std::path::PathBuf;

use core::{
    RunOptions, load_marks, print_data_summary, resolve_paths, save_marks,
};
use model::marks_from_json;

const USAGE: &str = "\
nofap-widget — NoFap tracking calendar widget (CPU-rendered)

USAGE:
  nofap-widget [OPTIONS]

OPTIONS:
      --check-data            Print loaded data summary and exit (no GUI)
      --import-data <path>    Import marks JSON (QML format) into the data file and exit
      --data-dir <path>       Use an alternate data directory
      --output-index <n>      Anchor to output n (registry order, Linux only, default 0)
      --anchor <where>        top-right (default) | bottom-right | top-left | bottom-left (Linux only)
      --tab <name>            Start on calendar | insights | milestones (QA)
      --insights-mode <0|1>   Start insights in month (0) or all-time (1) mode (QA)
  -h, --help                  Show this help
  -V, --version               Show version
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opts = RunOptions::default();
    let mut i = 0;
    let mut mode_check = false;
    let mut mode_import: Option<PathBuf> = None;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return;
            }
            "-V" | "--version" => {
                println!("nofap-widget {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--check-data" => mode_check = true,
            "--import-data" => {
                i += 1;
                mode_import = args.get(i).map(PathBuf::from);
            }
            "--data-dir" => {
                i += 1;
                opts.data_dir_override = args.get(i).map(PathBuf::from);
            }
            "--output-index" => {
                i += 1;
                opts.output_index = args.get(i).and_then(|s| s.parse().ok());
            }
            "--anchor" => {
                i += 1;
                if let Some(a) = args.get(i) {
                    opts.anchor = a.clone();
                }
            }
            "--tab" => {
                i += 1;
                opts.initial_tab = match args.get(i).map(|s| s.as_str()) {
                    Some("insights") => 1,
                    Some("milestones") => 2,
                    _ => 0,
                };
            }
            "--insights-mode" => {
                i += 1;
                opts.initial_insights_mode = args
                    .get(i)
                    .and_then(|s| s.parse::<u8>().ok())
                    .map(|m| m.min(1));
            }
            other => {
                eprintln!("unknown argument: {other}\n\n{USAGE}");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    let paths = resolve_paths(opts.data_dir_override.clone());

    if mode_check {
        let marks = load_marks(&paths);
        print_data_summary(&marks);
        println!("data_file={}", paths.data_file.display());
        return;
    }
    if let Some(src) = mode_import {
        let text = match std::fs::read_to_string(&src) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("error: cannot read {}: {e}", src.display());
                std::process::exit(1);
            }
        };
        let v: serde_json::Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("error: invalid JSON in {}: {e}", src.display());
                std::process::exit(1);
            }
        };
        let marks = marks_from_json(&v);
        if let Err(e) = save_marks(&paths, &marks) {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        println!(
            "imported {} -> {}",
            src.display(),
            paths.data_file.display()
        );
        print_data_summary(&marks);
        return;
    }

    #[cfg(target_os = "linux")]
    platform::linux::run(&opts);
    #[cfg(target_os = "windows")]
    platform::windows::run(&opts);
    #[cfg(target_os = "macos")]
    platform::macos::run(&opts);
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = &opts;
        eprintln!("error: no widget backend for this platform yet");
        std::process::exit(1);
    }
}
