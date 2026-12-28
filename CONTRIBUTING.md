# Contributing to NoFap Tracker

Thanks for helping improve NoFap Tracker. This project has two
implementations of the same widget — the KDE Plasma plasmoid (`plasmoid/`,
QML) and the cross-platform Rust app (`app/`) — plus the original Rust
standalone in `src/` (kept untouched). The plasmoid is the visual source
of truth: when the two disagree on look or copy, the plasmoid wins, and
the Rust renderer is updated to match.

## Prerequisites

- A **stable Rust toolchain** (`rustup` recommended). The app crate builds
  with `+stable`; edition 2021 in `app/`, 2024 in the root crate.
- Linux build deps for the Wayland backend: `libwayland-dev`,
  `libxkbcommon-dev` (Debian/Ubuntu) or the equivalents for your distro.
- For packaging: `cargo-packager` (version pinned in CI), NSIS on Windows.

## Build & run

```sh
# Cross-platform app
cargo build --release --manifest-path app/Cargo.toml
./app/target/release/nofap-widget --check-data
./app/target/release/nofap-widget            # run the widget

# Original standalone (root crate)
cargo build --release
./target/release/nofap-tracker-rust --check-data
```

Useful flags: `--data-dir <dir>` (isolated QA data), `--tab insights|milestones`,
`--insights-mode 0|1`, `--goal-days <n>`, `--anchor <corner>` (Linux),
and `--render-png <path>` to render one settled frame offscreen (used for
README screenshots — animations are backdated so the frame is final).

## Tests

```sh
cargo test --manifest-path app/Cargo.toml   # app: model + settings tests
cargo test                                  # root standalone: date/streak logic
```

Please add tests for new logic (date math, streaks, insights statistics,
settings parsing/clamping). UI rendering is verified visually via
`--render-png` captures and the manual CI smoke workflow
(`.github/workflows/smoke-test.yml`, run it from the Actions tab).

## Install the plasmoid for development

```sh
kpackagetool6 --type Plasma/Applet --install plasmoid/
# or copy plasmoid/ to ~/.local/share/plasma/plasmoids/com.shiru.nofap
# then restart plasmashell to pick up QML changes
```

## Project rules (please keep)

1. **Data format is sacred:** marks are
   `{"YYYY-M": {"D": "clean"|"edge"|"relapse"}}` with 0-indexed months.
   Never migrate, rename, or silently drop records. Malformed data must
   degrade to "empty" with a warning, not a crash or data loss.
2. **Privacy:** no telemetry, no network calls, no accounts. Personal
   tracking data must never be committed or bundled in packages — the
   packaged app is the single `nofap-widget` binary. The only sample data
   in the repo is the synthetic `app/smoke-sample-data.json`.
3. **Performance:** rendering is CPU-only (tiny-skia) and redraw-on-demand.
   Idle CPU/GPU must stay ~0%. Don't add timers, polling loops, or
   GPU-heavy effects to imitate the glass look.
4. **Parity:** changes to views/copy/geometry go in both the Rust renderer
   (`app/src/render.rs`) and the QML plasmoid, unless the change is
   platform-specific by nature.
5. **No fake UI:** every visible control must do something real and persist
   correctly. Prefer removing a placeholder over shipping a dead one.
6. Keep comments concise and factual; document *why*, not *what*.

## Packaging

Installers are built by `.github/workflows/build.yml` (cargo-packager for
`.deb`/`.dmg`, the hand-written `app/packager/installer.nsi` for Windows).
Packager config is passed as a raw JSON string (see the workflow comment —
`--config <file>` is broken in cargo-packager 0.11.x). Packages declare an
empty resource list on purpose: binary + icon only.

## Releases

Maintainer-only: bump versions in both Cargo manifests, let CI build all
three installers from `master`, then create a GitHub release from those
artifacts with checksums. Never attach locally-built binaries whose
provenance can't be reproduced from the tagged commit.
