# NoFap Tracker — Rust

A lean Rust rebuild of the KDE Plasma QML "NoFap Tracker" widget, as a
standalone Wayland **layer-shell** widget (smithay-client-toolkit + tiny-skia,
software-rendered). No Qt.

**Idle memory: ~5 MB PSS / 8 MB RSS** (vs ~52–60 MB private heap for the QML
plasmoid inside `plasmashell`).

## Views

- **Calendar** — month grid; click a day to cycle
  empty → clean ✓ → edge − → relapse ✗ → empty. Clear-mode (⌫) erases on
  click. Month navigation, Today button, "This week" strip, and
  current/best/month streak cards. Mouse-wheel over the widget changes month.
- **Insights** — clean % donut + counts, weekly balance bars, relapse-risk
  radar, streak-momentum sparkline, consistency heat map, best-run and
  vulnerability cards. Two modes: *This month* / *All time*.
- **Milestones** — 30-day goal ring + hexagon, 7/14/21/30-day rung cards,
  goal progress bar.

Statistics replicate the original QML logic exactly (`recalc()` semantics:
an empty yesterday stops the current streak, relapse/edge break it, best
streak scans the full logged month range, etc.) and are covered by unit tests.

## Build & run

Requires a Rust toolchain (rustup) and a Wayland compositor with
`wlr-layer-shell` support (KWin, wlroots-based compositors, …), plus a
DejaVu or Noto Sans font installed on the system.

```sh
cargo build --release
./target/release/nofap-tracker-rust
```

Install + autostart on login:

```sh
cp target/release/nofap-tracker-rust ~/.local/bin/
cat > ~/.config/autostart/nofap-tracker.desktop <<'EOF'
[Desktop Entry]
Type=Application
Name=NoFap Tracker (Rust)
Exec=/home/SHIRU_28/.local/bin/nofap-tracker-rust
Icon=view-calendar
Terminal=false
X-KDE-autostart-phase=2
EOF
```

## Data

- `$XDG_DATA_HOME/nofap-tracker/data.json` — marks, in the exact same format
  as the QML plasmoid: `{"2024-0": {"13": "relapse", …}}` (0-indexed months).
  Written atomically (tmp file + fsync + rename) on every change.
- `$XDG_CONFIG_HOME/nofap-tracker/settings.json` — clear mode, insights mode,
  output index.

Migrate data from the QML widget (extracted from
`~/.config/kde.org/plasmashell.conf`, `[NoFapTracker] marksJson`):

```sh
nofap-tracker-rust --import-data marks.json   # imports + prints a summary
nofap-tracker-rust --check-data               # verify counts/streaks, no GUI
```

## CLI

```
--check-data            Print loaded data summary and exit (no GUI)
--import-data <path>    Import marks JSON (QML format) and exit
--data-dir <path>       Use an alternate data directory
--output-index <n>      Anchor to output n (registry order; from settings)
--anchor <where>        top-right (default) | bottom-right | top-left | bottom-left
--tab <name>            Start on calendar | insights | milestones (QA)
--insights-mode <0|1>   Start insights in month or all-time mode (QA)
```

## Tests

```sh
cargo test
```

## License

GPL-2.0-or-later.
