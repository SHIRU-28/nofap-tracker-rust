//! NoFap Tracker — cross-platform CPU-rendered widget (tiny-skia).
//!
//! Platform-free `Core` state/logic lives in `core.rs`; OS window/event
//! loops live in `platform/` (Linux layer-shell, Windows layered window,
//! macOS winit+softbuffer). Rendering is CPU-only and redraw-on-demand:
//! idle is ~0% CPU/GPU.
//!
//! CLI: --check-data, --import-data <path>, --data-dir <path>,
//!      --output-index N (Linux), --anchor <where>,
//!      --tab <name>, --insights-mode <0|1>, --goal-days <n>

mod core;
mod model;
mod platform;
mod render;
mod text;

use std::path::PathBuf;

use core::{
    Core, RunOptions, load_marks, print_data_summary, resolve_paths, save_marks,
};
use model::marks_from_json_counted;

const USAGE: &str = "\
nofap-widget — NoFap tracking calendar widget (CPU-rendered)

USAGE:
  nofap-widget [OPTIONS]

OPTIONS:
      --check-data            Print loaded data summary and exit (no GUI)
      --import-data <path>    Import marks JSON (QML format) into the data file and exit
      --data-dir <path>       Use an alternate data directory
      --output-index <n>      Anchor to output n (registry order, Linux only, default 0)
      --anchor <where>        top-right (default) | bottom-right | top-left | bottom-left
      --tab <name>            Start on calendar | insights | milestones (QA)
      --insights-mode <0|1>   Start insights in month (0) or all-time (1) mode (QA)
      --goal-days <n>         Set streak goal in days (default 30) and save it
      --render-png <path>     Render one settled frame to PNG and exit (QA)
  -h, --help                  Show this help
  -V, --version               Show version
";

/// Take the next arg as an option value; missing values are usage errors
/// (exit 2), never a silent fall-through into launching the GUI.
fn take_value(args: &[String], i: &mut usize, flag: &str) -> String {
    *i += 1;
    match args.get(*i) {
        Some(v) if !v.starts_with("--") => v.clone(),
        _ => {
            eprintln!("error: missing value for {flag}\n\n{USAGE}");
            std::process::exit(2);
        }
    }
}

fn invalid_value(flag: &str, value: &str, expected: &str) -> ! {
    eprintln!("error: invalid value '{value}' for {flag} (expected {expected})\n\n{USAGE}");
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opts = RunOptions::default();
    let mut i = 0;
    let mut mode_check = false;
    let mut mode_import: Option<PathBuf> = None;
    let mut mode_render_png: Option<PathBuf> = None;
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
                let v = take_value(&args, &mut i, "--import-data");
                mode_import = Some(PathBuf::from(v));
            }
            "--data-dir" => {
                let v = take_value(&args, &mut i, "--data-dir");
                opts.data_dir_override = Some(PathBuf::from(v));
            }
            "--output-index" => {
                let v = take_value(&args, &mut i, "--output-index");
                opts.output_index = Some(match v.parse() {
                    Ok(n) => n,
                    Err(_) => invalid_value("--output-index", &v, "a non-negative integer"),
                });
            }
            "--anchor" => {
                let v = take_value(&args, &mut i, "--anchor");
                match v.as_str() {
                    "top-right" | "bottom-right" | "top-left" | "bottom-left" => {
                        opts.anchor = v;
                    }
                    _ => invalid_value(
                        "--anchor",
                        &v,
                        "top-right | bottom-right | top-left | bottom-left",
                    ),
                }
            }
            "--tab" => {
                let v = take_value(&args, &mut i, "--tab");
                opts.initial_tab = match v.as_str() {
                    "calendar" => 0,
                    "insights" => 1,
                    "milestones" => 2,
                    _ => invalid_value("--tab", &v, "calendar | insights | milestones"),
                };
            }
            "--insights-mode" => {
                let v = take_value(&args, &mut i, "--insights-mode");
                opts.initial_insights_mode = Some(match v.parse::<u8>() {
                    Ok(m @ 0..=1) => m,
                    _ => invalid_value("--insights-mode", &v, "0 or 1"),
                });
            }
            "--render-png" => {
                let v = take_value(&args, &mut i, "--render-png");
                mode_render_png = Some(PathBuf::from(v));
            }
            "--goal-days" => {
                let v = take_value(&args, &mut i, "--goal-days");
                opts.goal_days = Some(match v.parse::<u32>() {
                    Ok(n) if n >= 1 => n,
                    _ => invalid_value("--goal-days", &v, "a positive integer"),
                });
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
        let (marks, dropped) = marks_from_json_counted(&v);
        if dropped > 0 {
            eprintln!(
                "warning: dropped {dropped} invalid entr{} from {} (the previous data file is kept as .bak)",
                if dropped == 1 { "y" } else { "ies" },
                src.display()
            );
        }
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

    if let Some(path) = mode_render_png {
        render_png(&opts, &path);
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

/// QA: render one settled frame (animations completed) at 2x over a
/// vertical-gradient backdrop and write it as PNG. Used for README
/// screenshots so the gallery shows clean, window-free renders.
fn render_png(opts: &RunOptions, path: &PathBuf) {
    use std::time::{Duration, Instant};

    let mut core = match Core::load(opts) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    // Backdate every animation start so the frame is fully settled.
    let past = Instant::now().checked_sub(Duration::from_secs(3)).unwrap_or_else(Instant::now);
    core.anim.tab_start = past;
    core.anim.month_start = past;
    core.anim.view_start = past;
    core.anim.stat_start = past;

    let scale = 2.0f32;
    let (w, h) = (
        (render::LOGICAL_W * scale).round() as u32,
        (render::LOGICAL_H * scale).round() as u32,
    );
    let mut fg = tiny_skia::Pixmap::new(w, h).expect("pixmap allocation failed");
    core.render(&mut fg, scale);

    // Backdrop: vertical gradient (deep slate-blue -> near-black blue).
    let top = (56u16, 88u16, 124u16);
    let bot = (13u16, 22u16, 34u16);
    let mut bg = tiny_skia::Pixmap::new(w, h).expect("pixmap allocation failed");
    let bgd = bg.data_mut();
    for y in 0..h as usize {
        let t = y as f32 / (h as f32 - 1.0).max(1.0);
        let c = [
            (top.0 as f32 + (bot.0 as f32 - top.0 as f32) * t).round() as u8,
            (top.1 as f32 + (bot.1 as f32 - top.1 as f32) * t).round() as u8,
            (top.2 as f32 + (bot.2 as f32 - top.2 as f32) * t).round() as u8,
            255u8,
        ];
        for x in 0..w as usize {
            bgd[(y * w as usize + x) * 4..(y * w as usize + x) * 4 + 4].copy_from_slice(&c);
        }
    }
    // Source-over composite (both pixmaps are premultiplied RGBA).
    let (src, dst) = (fg.data(), bg.data_mut());
    for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
        let sa = s[3] as f32 / 255.0;
        if sa <= 0.0 {
            continue;
        }
        if sa >= 1.0 {
            d.copy_from_slice(s);
        } else {
            let inv = 1.0 - sa;
            for i in 0..3 {
                d[i] = (s[i] as f32 + d[i] as f32 * inv).min(255.0) as u8;
            }
            d[3] = 255;
        }
    }
    match bg.encode_png() {
        Ok(bytes) => {
            if let Err(e) = std::fs::write(path, bytes) {
                eprintln!("error: cannot write {}: {e}", path.display());
                std::process::exit(1);
            }
            println!("wrote {}", path.display());
        }
        Err(e) => {
            eprintln!("error: PNG encode failed: {e}");
            std::process::exit(1);
        }
    }
}
