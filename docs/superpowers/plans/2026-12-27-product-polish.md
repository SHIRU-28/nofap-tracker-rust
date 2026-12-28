# Product Polish & Professional Upgrade — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Polish the existing NoFap Tracker (Rust app + KDE plasmoid) into a professional, production-quality open-source product — new emblem icon, MIT license, configurable streak goal in the Rust app, honest empty states, and established-project documentation — without breaking data compatibility or the ~0% idle-CPU design.

**Architecture:** Existing split stays: platform-free `Core` (state/settings/persistence) + tiny-skia `render.rs` (all three tabs, shared by Linux/Windows/macOS backends) + per-OS backends; the QML plasmoid mirrors the same views. Polish lands in the shared renderer and QML views together so both implementations stay in parity. New goal setting flows `settings.json` → `Core` → `ViewParams.goal_days` → milestones rendering (same rung formula as `MilestonesView.qml`).

**Tech Stack:** Rust (tiny-skia, ab_glyph, serde), QML plasmoid, cargo-packager/NSIS, GitHub Actions, Python/PIL only for icon asset generation.

**Spec:** User product-polish brief (2026-12-27): audit → design/copy/UX polish → performance/privacy invariants → docs → tests. Repo: https://github.com/SHIRU-28/nofap-tracker-rust (now public).

## Global Constraints

- Preserve the marks data format exactly (`{"YYYY-M": {"D": "clean|edge|relapse"}}`, 0-indexed months); never migrate/discard user records.
- No telemetry, no network calls added; tracking data stays local.
- Maintain redraw-on-demand; idle CPU must stay ~0% (verify, don't assume).
- Keep tiny-skia CPU rendering; no GPU effects to imitate glass.
- Rust app and KDE plasmoid must stay consistent (same copy/geometry changes in both).
- No new dependencies except where already present (icon generation is a one-off PIL script, not shipped code).
- Do not invent features/benchmarks in docs; every claim must match the implementation.
- Personal data must never be bundled in packages or committed (synthetic `app/smoke-sample-data.json` only).
- License becomes MIT per owner request (was GPL-2.0-or-later); embedded DejaVu fonts keep their own license file.
- New emblem (`No Fap Carrot Prohibition Emblem.png`, 1254×1254 RGBA) replaces package/README icons; in-widget drawn icons (brush, check marks, flame, trophy) unchanged.

## Review Focus

1. Empty dataset (fresh install, `total == 0`): donut must not claim "0% CLEAN" — expect a neutral "No days tracked yet" state; radar/heat cards render empty without div-by-zero.
2. Goal values at bounds: `goal_days` 0/negative/1/3650/huge in `settings.json` or `--goal-days` must clamp to a sane range and never panic or divide by zero in milestones.
3. Malformed/missing `settings.json` or `data.json`: app still launches with defaults (existing behavior — regression-check).
4. Goal ≠ 30 (e.g. 7, 90): milestone rungs, progress %, headline, and goal card must use the goal consistently (QML rung formula), with 1–4 rung cards laid out correctly.
5. License switch completeness: `LICENSE`, both `Cargo.toml`s, README badge/section, and packager metadata must agree (MIT), with DejaVu font license untouched.

---

### Task 1: Emblem icon everywhere + MIT license

**Files:**
- Replace: `app/icons/icon.png` (512×512 from emblem), `app/icons/icon.ico`, `app/icons/icon.icns`
- Create: `docs/images/icon.png` (512), `docs/images/social-preview.png` (1200×630)
- Modify: `LICENSE` (GPL-2.0 → MIT text), `Cargo.toml` (root `license = "MIT"`), `app/Cargo.toml` (`license = "MIT"`)
- Modify (docs, Task 4): `README.md` header/badge/license section

**Interfaces:**
- Consumes: emblem PNG at `/home/SHIRU_28/Videos/No Fap Carrot Prohibition Emblem.png` (1254×1254, transparent corners).
- Produces: `app/icons/icon.{png,ico,icns}` consumed by cargo-packager (`app/packager.json` already lists them); `docs/images/social-preview.png` for manual upload to GitHub Settings → Social preview (no API exists for this).

- [ ] Generate 512×512 PNG (emblem is already square; preserve alpha), multi-size `.ico` (16/24/32/48/64/128/256), `.icns` (via PIL or ImageMagick; verify with `file`)
- [ ] Compose `social-preview.png`: dark gradient 1200×630, emblem left, "NoFap Tracker" + tagline right (DejaVuSans-Bold from `app/assets/fonts/`)
- [ ] Replace `LICENSE` with MIT text (Copyright 2026 SHIRU-28); set `license = "MIT"` in both Cargo manifests; confirm `assets/fonts/LICENSE-DejaVu.txt` untouched
- [ ] Verify: `file app/icons/*`; `cargo +stable metadata` parses; grep shows no stale `GPL-2.0-or-later` outside the historical plan docs

### Task 2: Configurable streak goal in the Rust app (parity with plasmoid)

**Files:**
- Modify: `app/src/core.rs` (`SettingsData.goal_days`, load clamp, `Core::load` CLI override + persist, `ViewParams` construction)
- Modify: `app/src/render.rs` (`ViewParams.goal_days`; `draw_milestones` pct/headline/sub/rungs/goal-card use goal)
- Modify: `app/src/main.rs` (`--goal-days <n>` flag + USAGE)
- Test: `app/src/core.rs` (`#[cfg(test)]` settings defaults/roundtrip/clamp)

**Interfaces:**
- Consumes: `MilestonesView.qml` semantics — `goal = max(1, config || 30)`; rungs `[round(g*7/30), round(g*14/30), round(g*21/30), g]` deduped; sub-copy thresholds `>= goal`, `>= round(goal*2/3)`, `> 0`, `0`.
- Produces: `SettingsData { goal_days: u32 }` persisted in `settings.json` (default 30, clamped 1..=3650); `RunOptions.goal_days: Option<u32>`; `ViewParams.goal_days: u32`.

- [ ] Write failing tests: default `goal_days == 30`; JSON without the field → 30; `0` → clamps to 1; `999999` → clamps to 3650; roundtrip preserves value
- [ ] Run: `cargo +stable test --manifest-path app/Cargo.toml` → new tests FAIL (field missing)
- [ ] Implement `goal_days` in `SettingsData` (`#[serde(default = "default_goal")]`, clamp in `load_settings`), `--goal-days` parse in `main.rs`, apply+save in `Core::load`, thread through `ViewParams`
- [ ] Rework `draw_milestones`: `pct = streak/goal`, headline `"{goal}+ Day Streak"` at goal, QML sub thresholds, rung list from the QML formula (card width adapts to 1–4 rungs), goal card `Reach a {goal} day streak` / `{min(streak,goal)} / {goal}`
- [ ] Run tests → PASS; manual: `--check-data` unaffected; render `--goal-days 7` and `--goal-days 90` PNGs and eyeball rungs/labels

### Task 3: Honest empty states (Insights donut) in Rust + QML

**Files:**
- Modify: `app/src/render.rs` (`draw_insights` donut center when `s.total == 0`)
- Modify: `plasmoid/contents/ui/InsightsView.qml` (donut center `Column`: hide Counter, conditional caption when `ins.stats.total == 0`)
- Test: render `--data-dir <empty-dir>` PNG (visual) + existing test suite

**Interfaces:**
- Consumes: `compute_insights` already returns `total == 0` for empty marks (`app/src/model.rs`).
- Produces: donut center with `total == 0` shows "No days tracked yet" (no misleading 0%/100% claim) in both implementations.

- [ ] Rust: branch on `s.total == 0` — draw neutral track only; center text "No days tracked yet" (two lines, ~15px) instead of `0%`/`CLEAN`
- [ ] QML: same state via `visible: ins.stats.total > 0` on the Counter and a conditional caption Tx
- [ ] Render empty-data PNG via `--render-png` and verify visually; render sample-data PNG to confirm non-empty unchanged
- [ ] Copy updated `InsightsView.qml` to the installed plasmoid dir (no plasmashell restart — applies on next restart)

### Task 4: Documentation upgrade (README + CONTRIBUTING)

**Files:**
- Modify: `README.md` (emblem header image via `docs/images/icon.png`, MIT badge/section, Architecture, FAQ, Troubleshooting, goal-setting docs for both implementations, copy/terminology consistent with Task 2/3)
- Create: `CONTRIBUTING.md` (build/test/run, project layout, data-format rules, "no personal data in commits/packages")

**Interfaces:**
- Consumes: Tasks 1–3 outcomes (icon paths, MIT, `--goal-days`, empty-state behavior) — document only what exists.
- Produces: README that renders correctly on GitHub (relative image paths resolve on `master`).

- [ ] README: swap header icon to emblem, update license badge text/link + License section to MIT (note DejaVu font exception), fix install section (already release-linked)
- [ ] Add sections: *Features* (accurate list), *Architecture* (Core/render/backends/plasmoid split, data flow), *Usage* (marking cycle, clear mode, goal setting both apps, import/export), *FAQ/Troubleshooting* (Wayland requirement, macOS Gatekeeper, SmartScreen, midnight rollover, `--check-data`), *Contributing* pointer
- [ ] Create `CONTRIBUTING.md`: prerequisites, `cargo test` commands (both crates), rendering QA (`--render-png`), packaging commands, data-format invariant
- [ ] Verify every documented command exists in `--help`/source; check all relative links/images resolve in-repo

### Task 5: Full verification & screenshots

**Files:**
- Test: whole repo (no new files; regenerated screenshots overwrite `docs/images/widget-*.png` only if rendering changed)

**Interfaces:**
- Consumes: Tasks 1–4. Produces: evidence for the final report (test output, cross-checks, screenshots, idle-CPU sample).

- [ ] `cargo +stable test --manifest-path app/Cargo.toml` and `cargo +stable test` (root) → all PASS
- [ ] `cargo +stable build --release --manifest-path app/Cargo.toml`; `--check-data` against synthetic data; `--render-png` Calendar/Insights/Milestones + empty-Insights captures; eyeball each
- [ ] Cross-checks: `--target x86_64-pc-windows-gnu` and `--target x86_64-apple-darwin` (expect success; warnings pre-existing only)
- [ ] Idle CPU: launch release build, sample `/proc/<pid>/stat` over 10s → ~0.00%; ensure no process left running
- [ ] `diff -rq plasmoid/contents/ui ~/.local/share/plasma/plasmoids/com.shiru.nofap/contents/ui/` shows only the intended `InsightsView.qml` deploy difference already copied

### Task 6: Push & hand off for review

**Files:** none (git/GitHub operations only)

- [ ] Commit per task (icon/license, goal, empty-state, docs); push `cross-platform-widget` and fast-forward `master`
- [ ] Wait for master CI build (all three jobs succeed) — do **not** cut a new release; present screenshots/changes for owner review first
- [ ] Report: what changed per prompt section, test evidence, screenshot paths, and the manual social-preview upload step (web UI only)
