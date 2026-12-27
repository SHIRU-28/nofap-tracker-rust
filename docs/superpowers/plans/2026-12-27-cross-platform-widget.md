# Cross-platform widget app (Rust, CPU-rendered) — plan v2

## Goal
Same NoFap Tracker widget (Calendar / Insights / Milestones, crystal Liquid
Glass) for Windows, macOS, and Linux in ONE Rust codebase, with proper OS
installers, ready for user review before any GitHub release. Hard requirement
(user, 2026-12-27): **minimal GPU usage** — CPU software rendering only,
redraw-on-demand (idle = ~0% CPU/GPU). The KDE plasmoid (`plasmoid/`) and the
original Wayland standalone (`src/`) stay untouched.

## Superseded ruling
v1 (egui) cancelled before any commit: egui is GPU-rendered, opposite of the
GPU requirement. Replaced by tiny-skia CPU rendering (already proven in src/).

## Architecture
- New crate `app/` detached from root workspace (`[workspace]` in app/Cargo.toml).
- Shared core copied from src/: `model.rs` (logic+tests, verbatim), `render.rs`
  (tiny-skia drawing, restyled to current crystal plasmoid), `text.rs` (ab_glyph).
- `app/src/core.rs`: App state + actions extracted from src/main.rs (platform-free).
- Backends (`app/src/platform/`):
  - Linux: sctk layer-shell (existing handler code from src/main.rs) — pinned
    top-right, event-driven redraw (already ~0% idle).
  - Windows + macOS: winit + softbuffer (one shared backend, cfg'd deps only on
    those targets): undecorated, transparent, always-on-top, fixed-size window;
    present only when dirty/animating; ControlFlow::Wait at idle.
- Data: dirs crate. data_dir()/nofap-tracker/data.json (Linux = same
  ~/.local/share/nofap-tracker/data.json as src/ app), config_dir()/nofap-tracker/
  settings.json. Marks JSON format identical.
- Restyle render.rs to match plasmoid@cc52d8b: panel dim 0.40, dock dim 0.36,
  specular rim + top sheen, saturated cells (fill a=.45/.52 hover, border a=.68,
  white bold numbers), week dots inactive dark chips, hexagon face white a=.35
  with gradient rim, brush icon drawn with paths for clear-mode button
  (replacing the ⌫ glyph in draw_calendar's round_button call).

## Tasks
### Task 1 — Core reuse + Linux backend + crystal restyle
Create app/ crate (tiny-skia, ab_glyph, serde, serde_json, dirs, sctk on Linux;
winit+softbuffer cfg windows/macos stubs compile-gated). Copy model/render/text.
Extract core.rs from src/main.rs App logic. Linux platform backend wired.
Restyle render.rs per above. Acceptance: cargo test passes (model tests),
cargo build --release, app runs on this KDE/Wayland desktop, screenshots of
all 3 tabs saved, idle CPU ~0% after 10s (ps %CPU). Commit only.

### Task 2 — Windows/macOS backend
winit+softbuffer backend: window attrs (transparent, undecorated, always-on-top,
fixed 400x640-ish logical size matching render constants, skip taskbar where
API allows), mouse events -> core actions (click cycles, brush toggle, month
nav, dock tabs, insights mode), wheel scroll for Insights, redraw-on-demand
(present only when dirty or animation running). Local check:
`cargo check --target x86_64-pc-windows-gnu` and `--target x86_64-apple-darwin`
(add targets via rustup; x86_64 only). Acceptance: both target checks pass
(macos link is CI's job), Linux build unchanged.

### Task 3 — Packaging + CI
Icons (png/ico/icns via PIL+ImageMagick) in app/icons/. cargo-packager config:
deb+appimage (Linux), nsis (Windows), dmg (macOS). Workflow
.github/workflows/build.yml: matrix ubuntu/windows/macos: cargo test in app/,
cargo build --release, package, upload-artifact. Root README: per-OS install
instructions + architecture/GPU notes. Acceptance: Linux deb+appimage build
locally with cargo-packager; workflow valid.

### Task 4 — Verification (controller)
Push branch, watch GitHub Actions run for all 3 OSes (build+test+package),
fix failures. Local screenshots + vision-reviewer + final code review.
No GitHub Release, repo stays private (user reviews first).
