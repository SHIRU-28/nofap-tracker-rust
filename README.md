# NoFap Tracker

A NoFap journey-tracking calendar widget with a colorless **Liquid Glass**
material (frosted translucent panels, specular rims and light sweeps) in an
Apple-inspired light theme. It comes in two forms sharing the same views
(Calendar / Insights / Milestones) and the same marks data format:

- a **KDE Plasma plasmoid** (`plasmoid/`) for Linux desktops, and
- a **cross-platform Rust widget app** (`app/`, binary `nofap-widget`) for
  Linux, Windows and macOS — CPU software-rendered (tiny-skia) and
  redraw-on-demand, so idle CPU/GPU use is ~0%.

## Install

### Cross-platform app (`app/`)

Prebuilt installers are attached to GitHub Actions runs of the
`Build and package` workflow (`.github/workflows/build.yml`); there is no
public release yet.

- **Linux** — `.deb`: `sudo dpkg -i nofap-tracker_*_amd64.deb` (or install
  with your package manager). (No AppImage is shipped by CI — it can be
  built from source, see below; the `.deb` covers Linux installs.)
  On Linux the widget is a Wayland layer-shell overlay pinned to a screen
  corner.
- **Windows** — run the NSIS installer (`nofap-widget-setup.exe`, built
  from the hand-written script in `app/packager/installer.nsi`) and
  follow the wizard. The widget window is undecorated, transparent and
  always-on-top.
- **macOS** — open the `.dmg` and drag **NoFap Tracker.app** to
  `Applications`. The app is not notarized/signed, so Gatekeeper may block
  the first launch: right-click the app → *Open* → *Open anyway* (or run
  `xattr -dr com.apple.quarantine "/Applications/NoFap Tracker.app"`).

### KDE plasmoid (Linux, primary desktop widget)

A proper Plasma plasmoid — it installs into the widget gallery, can be
moved/resized on the desktop, added to panels, and configured
(right-click → *Configure…* → streak goal in days).

```sh
kpackagetool6 --type Plasma/Applet --install plasmoid/
# then right-click the desktop → Add Widgets… → "NoFap Tracker"
# (or copy plasmoid/ to ~/.local/share/plasma/plasmoids/com.shiru.nofap)
```

Views:

- **Calendar** — month grid; click a day to cycle
  empty → clean ✓ → edge − → relapse ✗ → empty. Clear-mode erases on click.
  Month navigation, Today button, "This week" strip, streak stat cards.
- **Insights** — clean % donut + counts, weekly balance bars, relapse-risk
  radar, streak-momentum sparkline, consistency heat map, best-run and
  vulnerability cards. *This month* / *All time* modes.
- **Milestones** — streak-goal ring + hexagon, milestone rung cards,
  goal progress bar. Goal is configurable (default 30 days).

Animations: spring dock pill, month slide with staggered day pops,
rolling counters, chart reveal animations, particle bursts on marking a
day, hexagon rotational settle-in.

**Data:** the plasmoid stores marks in QSettings category `NoFapTracker`
(`~/.config/kde.org/plasmashell.conf`), the exact same storage as the
original QML widget — upgrading keeps all existing marks with no migration.

## Build from source

Cross-platform app (needs a Rust stable toolchain):

```sh
cargo build --release --manifest-path app/Cargo.toml
./app/target/release/nofap-widget            # run the widget
./app/target/release/nofap-widget --check-data
./app/target/release/nofap-widget --import-data marks.json
```

Packaging (installers are built with
[cargo-packager](https://crates.io/crates/cargo-packager) using
`app/packager.json` — binary only, no data files bundled):

```sh
cargo install cargo-packager@0.11.8 --locked
cargo build --release --manifest-path app/Cargo.toml
cd app && cargo packager --formats deb         --config "$(cat packager.json)"   # Linux (.deb; no CI AppImage)
cd app && cargo packager --formats dmg         --config "$(cat packager.json)"   # macOS
# Windows: hand-written NSIS script (cargo-packager's NSIS/AppImage output
# is broken upstream — CI ships a manual NSIS build and the Linux .deb only;
# packager.json therefore lists only deb+dmg):
& "C:\Program Files (x86)\NSIS\makensis.exe" packager\installer.nsi          # Windows
# installers land in app/ (e.g. nofap-widget_1.0.0_amd64.deb)
```

(The config is passed as a raw JSON string because cargo-packager 0.11.x
errors with "Not a directory" when `--config` points at a file.)

Original Rust/Wayland standalone in `src/` (previous iteration, kept
untouched):

```sh
cargo build --release
./target/release/nofap-tracker-rust            # floating layer-shell widget
./target/release/nofap-tracker-rust --check-data
./target/release/nofap-tracker-rust --import-data marks.json
```

The Rust apps and the plasmoid share the same marks data format
(`{"2024-0": {"1": "clean", "2": "relapse"}}`, 0-indexed months).

## Data locations

The cross-platform app (`app/`) uses the `dirs` crate:

| OS      | Marks (`data.json`)                                          | Settings (`settings.json`)                          |
|---------|--------------------------------------------------------------|-----------------------------------------------------|
| Linux   | `~/.local/share/nofap-tracker/data.json`                      | `~/.config/nofap-tracker/settings.json`              |
| Windows | `%LOCALAPPDATA%\nofap-tracker\data.json`                      | `%APPDATA%\nofap-tracker\settings.json`              |
| macOS   | `~/Library/Application Support/nofap-tracker/data.json`       | `~/Library/Preferences/nofap-tracker/settings.json`  |

The KDE plasmoid instead uses QSettings (`~/.config/kde.org/plasmashell.conf`,
category `NoFapTracker`), as described above.

Notes on the cross-platform app's settings:

- **Interoperability:** the app stores only `clear_mode` and
  `insights_mode` in `settings.json`. The legacy `output_index` field read
  by the original Wayland standalone is dropped here — on Linux you pick
  the output with the launcher flag instead (`--output-index N`, plus
  `--anchor`), so an old `settings.json` containing `output_index` still
  loads harmlessly. With `--data-dir <dir>`, `settings.json` is read from
  `<dir>/settings.json` (next to `data.json`) rather than the config dir.
- **Midnight rollover:** the widget is redraw-on-demand (idle = no CPU), so
  the displayed date does not flip at midnight by itself — it refreshes on
  the next interaction or redraw (click, hover, tab switch).

## Privacy

**Installers and builds contain no personal data.** The packaged app is the
single `nofap-widget` binary — no data files, settings or resources are
bundled (`app/packager.json` declares an empty resource list, and runtime
`data.json` / `settings.json` files are git-ignored). Your marks and
settings are created at runtime in the per-OS data locations above and
never leave your machine unless you export them yourself.

## Tests

```sh
cargo test --manifest-path app/Cargo.toml   # cross-platform app (model tests)
cargo test                                  # root standalone (date math + streak/insights logic)
```

## License

GPL-2.0-or-later.
