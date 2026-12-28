<p align="center">
  <img src="app/icons/icon.png" width="128" alt="NoFap Tracker app icon — white paintbrush drawing a checkmark on dark glass" />
</p>

<h1 align="center">NoFap Tracker</h1>

<p align="center">
  <strong>Free, open-source NoFap streak tracker &amp; calendar widget for
  Linux, Windows and macOS.</strong><br/>
  Liquid-glass calendar, insights and milestones — written in Rust,
  CPU-only, ~0% idle CPU/GPU.
</p>

<p align="center">
  <a href="https://github.com/SHIRU-28/nofap-tracker-rust/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/SHIRU-28/nofap-tracker-rust" /></a>
  <a href="https://github.com/SHIRU-28/nofap-tracker-rust/releases"><img alt="Total downloads" src="https://img.shields.io/github/downloads/SHIRU-28/nofap-tracker-rust/total" /></a>
  <a href="https://github.com/SHIRU-28/nofap-tracker-rust/actions/workflows/build.yml"><img alt="Build status" src="https://img.shields.io/github/actions/workflow/status/SHIRU-28/nofap-tracker-rust/build.yml?branch=master" /></a>
  <img alt="Platforms: Linux, Windows, macOS" src="https://img.shields.io/badge/platform-Linux%20%7C%20Windows%20%7C%20macOS-blue" />
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/github/license/SHIRU-28/nofap-tracker-rust" /></a>
</p>

---

A NoFap journey-tracking calendar widget with a colorless **Liquid Glass**
material (frosted translucent panels, specular rims and light sweeps) in an
Apple-inspired light theme — a free habit/streak tracker for building
discipline and breaking bad habits, one day at a time. It comes in two
forms sharing the same views (Calendar / Insights / Milestones) and the
same marks data format:

- a **KDE Plasma plasmoid** (`plasmoid/`) for Linux desktops, and
- a **cross-platform Rust widget app** (`app/`, binary `nofap-widget`) for
  Linux, Windows and macOS — CPU software-rendered (tiny-skia) and
  redraw-on-demand, so idle CPU/GPU use is ~0% (no GPU glass effects).

## Screenshots

| Calendar | Insights | Milestones |
|:---:|:---:|:---:|
| <img src="docs/images/widget-calendar.png" width="300" alt="NoFap Tracker calendar view — December with green clean days, amber edge days and red relapse days, current/best streak cards and a This week strip" /> | <img src="docs/images/widget-insights.png" width="300" alt="Insights view — clean percentage donut chart and weekly balance radar by weekday" /> | <img src="docs/images/widget-milestones.png" width="300" alt="Milestones view — streak goal ring and hexagon with 7, 14, 21 and 30 day milestone cards" /> |

Widget renders (2×, sample data). The identical build runs on Linux,
Windows and macOS — here it is live on macOS, the transparent glass
letting the wallpaper through:

<p align="center">
  <img src="docs/images/macos-calendar.png" width="400" alt="NoFap Tracker running on macOS — transparent liquid-glass widget floating over a red desktop wallpaper" />
</p>

## 📖 How to Use — The Cycle Method

This tracker uses a **cycle method**: you alternate clean days with a
planned release day, then slowly grow the clean streak.

**Day colors:**

- 🟢 **Green** — clean day
- 🟠 **Orange** — didn't fap, but did it halfway or peeked at sexual stuff
  (the *"edge"* state)
- 🔴 **Red** — fapped (a planned release day is marked red, too)

**The cycle:** `N clean days → 1 release day → repeat`

### Start here

1. **1 clean day / 1 release day** — repeat for a minimum of 1 month, or
   until you feel confident adding another clean day.
2. **2 clean days / 1 release day** — minimum 1 month, or until you feel
   confident adding another clean day.
3. **3 clean days / 1 release day** — minimum 1 month, or until you feel
   confident adding another clean day.

Keep adding a clean day each time you feel confident. There's no fixed end.

### Rules

1. A clean day means *clean* — no fapping, no edging, no peeking. Slip =
   the day doesn't count.
2. A release day is **one** release, not a binge. The point is to
   discharge the urge, not go wild.
3. Don't level up mid-cycle. Finish the cycle, then decide.
4. Only add a clean day when you're *confident*, not white-knuckling it.
5. A missed release day is fine — staying clean is a bonus.

### Why this works

This method builds control. You're not trying to win one big fight
against the urge — you're practicing against it in small, repeatable
rounds, like learning any other skill. Over time, the clean days get
easier and the urge gets smaller, because you've trained yourself to
handle it instead of just resisting it.

### Tips

Track every day (release days too), expect setbacks and just restart the
cycle, re-evaluate monthly — if you're only *surviving* clean days, don't
level up yet.

> ⚠️ Personal self-control method, not medical advice. If compulsive
> behavior is seriously affecting your life, talk to a professional.

## Download &amp; Install

### Cross-platform app (`app/`) — Linux · Windows · macOS

Grab the installer for your OS from the
[**latest release**](https://github.com/SHIRU-28/nofap-tracker-rust/releases/latest):

- **Linux (`.deb`)** —
  [nofap-tracker_1.1.1_linux_amd64.deb](https://github.com/SHIRU-28/nofap-tracker-rust/releases/download/v1.1.1/nofap-tracker_1.1.1_linux_amd64.deb):
  `sudo dpkg -i nofap-tracker_1.1.1_linux_amd64.deb` (or install with your
  package manager). (No AppImage ships yet — it can be built from source,
  see below; the `.deb` covers Linux installs.) On Linux the widget is a
  Wayland layer-shell overlay pinned to a screen corner; use
  `--anchor top-right|bottom-right|top-left|bottom-left` to move it.
- **Windows** —
  [nofap-tracker_1.1.1_windows_setup.exe](https://github.com/SHIRU-28/nofap-tracker-rust/releases/download/v1.1.1/nofap-tracker_1.1.1_windows_setup.exe):
  run the NSIS installer and follow the wizard. The widget window is
  undecorated, transparent, always-on-top, and does not appear in the
  taskbar. (Unsigned build — SmartScreen may warn on first run; choose
  *More info → Run anyway*.)
- **macOS** —
  [nofap-tracker_1.1.1_macos_apple-silicon.dmg](https://github.com/SHIRU-28/nofap-tracker-rust/releases/download/v1.1.1/nofap-tracker_1.1.1_macos_apple-silicon.dmg):
  open the `.dmg` and drag **NoFap Tracker.app** to `Applications`. Apple
  Silicon build; on Intel Macs build from source (below). The app is not
  notarized/signed, so Gatekeeper may block the first launch: right-click
  the app → *Open* → *Open anyway* (or run
  `xattr -dr com.apple.quarantine "/Applications/NoFap Tracker.app"`).
  It runs as an accessory app — no Dock icon, no menu-bar clutter.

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
./app/target/release/nofap-widget --render-png shot.png   # QA: settled frame → PNG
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
# installers land in app/ (e.g. nofap-widget_1.1.1_amd64.deb)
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

- **Interoperability:** the app stores `clear_mode`, `insights_mode` and
  `goal_days` (streak goal, default 30) in `settings.json` — set it with
  `--goal-days <n>` or edit the file directly (values clamp to 1..=365, matching the plasmoid's config cap).
  The legacy `output_index` field read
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

## Architecture

```
plasmoid/            KDE Plasma 6 widget (QML) — the visual source of truth
app/                 Cross-platform Rust app (binary: nofap-widget)
  src/core.rs        Platform-free state: settings/data paths, persistence,
                     hit-testing, actions, midnight rollover
  src/render.rs      All drawing (tiny-skia, logical 380×620 + scale):
                     glass panels, Calendar / Insights / Milestones, dock
  src/model.rs       Marks, dates, streaks, insights statistics
  src/text.rs        ab_glyph text rendering with system-font discovery
  src/platform/      Per-OS backends, all redraw-on-demand:
                       linux.rs    Wayland layer-shell (smithay-client-toolkit)
                       windows.rs  Win32 layered window (per-pixel alpha)
                       winit_soft.rs  macOS winit + softbuffer (accessory app)
src/                 Original Rust/Wayland standalone (kept untouched)
```

Data flows one way: a backend delivers pointer/wheel events to `Core`,
`Core` updates marks/settings (atomic JSON writes), and the next frame is
rendered only when something changed or a bounded animation is running —
which is why idle CPU/GPU sits at ~0%.

## Usage

- **Mark a day:** click it to cycle empty → clean ✓ → edge − → relapse ✗ →
  empty. The paintbrush button toggles *clear mode* (clicks erase instead).
  Statistics are computed from logged days only — nothing is inferred for
  unmarked days.
- **Move between months:** chevron buttons, mouse wheel, or *Today* to jump
  back to the current month.
- **Insights:** *This month* averages only the displayed month; *All time*
  uses every logged day. Percentages are always shares of logged days, so
  a fresh install shows "No days tracked yet" instead of a misleading 0%.
- **Milestones goal:** plasmoid — right-click → *Configure…* → streak
  goal. Rust app — `--goal-days <n>` (persisted), or edit `goal_days` in
  `settings.json`. Milestone rungs scale with the goal (for 30: 7/14/21/30).
- **Import/export:** copy `data.json` anywhere to back up; restore with
  `--import-data <path>` (accepts the plasmoid's QML marks format).
  `--check-data` prints a summary without opening a window.

## FAQ & Troubleshooting

- **The widget doesn't show on Linux.** It needs a Wayland compositor with
  `wlr-layer-shell` support (KWin, wlroots-based compositors…). On X11 use
  the KDE plasmoid instead. Check `--output-index` on multi-monitor setups.
- **macOS blocks the app.** It isn't notarized: right-click → *Open* →
  *Open anyway*, or `xattr -dr com.apple.quarantine "/Applications/NoFap Tracker.app"`.
  The build is Apple Silicon; Intel Macs should build from source.
- **Windows SmartScreen warns.** The installer is unsigned; choose
  *More info → Run anyway*.
- **The date didn't flip at midnight.** The widget redraws on demand (idle
  = no CPU), so it refreshes on the next interaction — click or hover and
  the new day shows.
- **Can I move the widget?** Linux: `--anchor <corner>`. Windows/macOS: it
  pins to the configured corner at launch (top-right by default; macOS and
  Windows accept the same `--anchor` values as Linux).
- **Where is my data?** See *Data locations* above. It never leaves your
  machine; there is no account, sync, or telemetry.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for build/test instructions and the
project layout.

## License

MIT — see [LICENSE](LICENSE). The embedded DejaVu fonts
(`app/assets/fonts/`) remain under their own license
(`app/assets/fonts/LICENSE-DejaVu.txt`).
