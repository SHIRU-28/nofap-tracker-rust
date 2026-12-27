# NoFap Tracker

A NoFap journey-tracking calendar widget for KDE Plasma 6, redesigned with a
colorless **Liquid Glass** material (frosted translucent panels, specular
rims and light sweeps) in an Apple-inspired light theme.

## System widget (primary)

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

## Rust standalone app (previous iteration)

`src/` contains an experimental Rust/Wayland layer-shell version of the
same widget (smithay-client-toolkit + tiny-skia, ~5 MB PSS idle). It works
well as a floating overlay but — unlike the plasmoid — it is not a system
widget: it can't be added from the widget gallery or managed like one,
which is why the plasmoid above is the primary deliverable.

```sh
cargo build --release
./target/release/nofap-tracker-rust            # floating layer-shell widget
./target/release/nofap-tracker-rust --check-data
./target/release/nofap-tracker-rust --import-data marks.json
```

The Rust app and the plasmoid share the same marks data format
(`{"2024-0": {"1": "clean", "2": "relapse"}}`, 0-indexed months).

## Tests

```sh
cargo test   # Rust model: date math + QML-exact streak/insights logic
```

## License

GPL-2.0-or-later.
