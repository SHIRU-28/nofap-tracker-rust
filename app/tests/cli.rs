//! CLI argument validation: options that require a value must fail with
//! usage text and a nonzero exit code instead of silently launching the
//! widget (which would touch the real data directory).

use std::process::Command;

fn run(args: &[&str]) -> (i32, String) {
    // Strip display env so a regression that falls through to the GUI
    // fails fast (backend connection error) instead of hanging the suite.
    let out = Command::new(env!("CARGO_BIN_EXE_nofap-widget"))
        .args(args)
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .output()
        .expect("spawn binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

#[test]
fn missing_import_value_is_an_error() {
    let (code, err) = run(&["--import-data"]);
    assert_eq!(code, 2, "exit code (stderr: {err})");
    assert!(err.contains("missing value"), "stderr was: {err}");
}

#[test]
fn missing_render_png_value_is_an_error() {
    let (code, err) = run(&["--render-png"]);
    assert_eq!(code, 2, "exit code (stderr: {err})");
    assert!(err.contains("missing value"), "stderr was: {err}");
}

#[test]
fn invalid_goal_days_is_an_error() {
    let (code, err) = run(&["--goal-days", "banana"]);
    assert_eq!(code, 2, "exit code (stderr: {err})");
    assert!(err.contains("--goal-days"), "stderr was: {err}");
}

#[test]
fn invalid_anchor_value_is_an_error() {
    let (code, _err) = run(&["--anchor"]);
    assert_eq!(code, 2);
}
