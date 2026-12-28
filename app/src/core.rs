//! Platform-free core: paths/persistence, widget state and action handling.
//!
//! Extracted mechanically from the original `src/main.rs` `App` struct:
//! everything that does not touch Wayland/sctk lives here. Platform backends
//! (see `platform/`) own the OS window/event loop, present pixmaps, and
//! delegate pointer/action events into [`Core`].
//!
//! Data paths use the `dirs` crate:
//! - marks:    `data_dir()/nofap-tracker/data.json`
//!   (Linux: `~/.local/share/nofap-tracker/data.json` — same as before)
//! - settings: `config_dir()/nofap-tracker/settings.json`
//!   (with `--data-dir <dir>`, settings live at `<dir>/settings.json` instead)
//!
//! Settings decision: `clear_mode` + `insights_mode` only. The old
//! `output_index` field is *not* part of the cross-platform settings; the
//! Linux backend takes it from `--output-index` (default 0). An existing
//! settings.json containing `output_index` still loads (unknown fields are
//! ignored by serde).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tiny_skia::Pixmap;

use crate::model::{
    Action, HitRect, Marks, SimpleDate, best_streak, current_streak, get_state, marks_from_json,
    month_clean, next_state, set_state, state_rgb, today_local,
};
use crate::render::{AnimState, INS_MAX_SCROLL, Particle, ViewParams, draw_widget};
use crate::text::Fonts;

// ---------------- paths & persistence ----------------

#[derive(Clone, Debug)]
pub struct Paths {
    pub data_file: PathBuf,
    pub settings_file: PathBuf,
}

pub fn resolve_paths(data_dir_override: Option<PathBuf>) -> Paths {
    // NOTE: an explicit --data-dir override also relocates settings.json
    // next to data.json (settings_file = <override>/settings.json), so QA
    // runs with a synthetic data dir never touch the real settings file.
    let data_dir = data_dir_override.clone().unwrap_or_else(|| {
        dirs::data_dir()
            .unwrap_or_else(|| {
                dirs::home_dir()
                    .unwrap_or_else(|| PathBuf::from("/tmp"))
                    .join(".local/share")
            })
            .join("nofap-tracker")
    });
    let config_dir = dirs::config_dir()
        .unwrap_or_else(|| {
            dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join(".config")
        })
        .join("nofap-tracker");
    let settings_file = match &data_dir_override {
        Some(dir) => dir.join("settings.json"),
        None => config_dir.join("settings.json"),
    };
    Paths {
        data_file: data_dir.join("data.json"),
        settings_file,
    }
}

/// Upper bound for the configurable streak goal (plasmoid goal is
/// unbounded; this only guards against corrupt settings values).
pub const GOAL_DAYS_MAX: u32 = 3650;

fn default_goal_days() -> u32 {
    30
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SettingsData {
    #[serde(default)]
    pub clear_mode: bool,
    #[serde(default)]
    pub insights_mode: u8,
    /// Streak goal in days for the Milestones tab (default 30, clamped
    /// 1..=GOAL_DAYS_MAX on load). Mirrors the plasmoid's goalDays config.
    #[serde(default = "default_goal_days")]
    pub goal_days: u32,
}

impl Default for SettingsData {
    fn default() -> Self {
        Self {
            clear_mode: false,
            insights_mode: 0,
            goal_days: default_goal_days(),
        }
    }
}

pub fn atomic_write_json(path: &PathBuf, value: &serde_json::Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
    }
    // Unique tmp name (data.json.tmp.<pid>) so concurrent writers can't
    // clobber each other's staging file.
    let tmp_name = format!(
        "{}.tmp.{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("data.json"),
        std::process::id()
    );
    let tmp = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(&tmp_name),
        _ => PathBuf::from(&tmp_name),
    };
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    // Write + fsync the tmp file (errors propagated, not swallowed) before
    // rename, so a crash cannot leave a torn destination file.
    {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)
            .map_err(|e| format!("write {}: {e}", tmp.display()))?;
        f.write_all(text.as_bytes())
            .map_err(|e| format!("write {}: {e}", tmp.display()))?;
        f.sync_all()
            .map_err(|e| format!("fsync {}: {e}", tmp.display()))?;
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("rename to {}: {e}", path.display()));
    }
    Ok(())
}

pub fn save_marks(paths: &Paths, marks: &Marks) -> Result<(), String> {
    let v = serde_json::to_value(marks).map_err(|e| e.to_string())?;
    atomic_write_json(&paths.data_file, &v)
}

pub fn save_settings(paths: &Paths, s: &SettingsData) -> Result<(), String> {
    let v = serde_json::to_value(s).map_err(|e| e.to_string())?;
    atomic_write_json(&paths.settings_file, &v)
}

pub fn load_marks(paths: &Paths) -> Marks {
    match std::fs::read_to_string(&paths.data_file) {
        Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(v) => marks_from_json(&v),
            Err(e) => {
                eprintln!(
                    "warning: ignoring corrupt {} ({e})",
                    paths.data_file.display()
                );
                BTreeMap::new()
            }
        },
        Err(_) => BTreeMap::new(),
    }
}

pub fn load_settings(paths: &Paths) -> SettingsData {
    let mut settings = match std::fs::read_to_string(&paths.settings_file) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => SettingsData::default(),
    };
    settings.insights_mode = settings.insights_mode.min(1);
    settings.goal_days = settings.goal_days.clamp(1, GOAL_DAYS_MAX);
    settings
}

pub fn print_data_summary(marks: &Marks) {
    let mut clean = 0;
    let mut edge = 0;
    let mut relapse = 0;
    for month in marks.values() {
        for v in month.values() {
            match v.as_str() {
                "clean" => clean += 1,
                "edge" => edge += 1,
                "relapse" => relapse += 1,
                _ => {}
            }
        }
    }
    let today = today_local();
    println!("months={} logged={}", marks.len(), clean + edge + relapse);
    println!("clean={clean} edge={edge} relapse={relapse}");
    println!("current_streak={}", current_streak(marks, today));
    println!("best_streak={}", best_streak(marks));
    println!("month_clean={}", month_clean(marks, today.y, today.m0));
    println!("today={}-{}-{}", today.y, today.m0 + 1, today.d);
}

/// Platform-neutral run options parsed from the CLI in `main.rs`.
#[derive(Clone, Debug)]
pub struct RunOptions {
    pub data_dir_override: Option<PathBuf>,
    /// Linux only: registry output index (default 0). Ignored elsewhere.
    pub output_index: Option<usize>,
    /// Linux only: `top-right` (default) | `bottom-right` | `top-left` | `bottom-left`.
    pub anchor: String,
    pub initial_tab: usize,
    pub initial_insights_mode: Option<u8>,
    /// `--goal-days N`: set (and persist) the streak goal.
    pub goal_days: Option<u32>,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            data_dir_override: None,
            output_index: None,
            anchor: "top-right".to_string(),
            initial_tab: 0,
            initial_insights_mode: None,
            goal_days: None,
        }
    }
}

// ---------------- the core ----------------

/// Outcome of one [`Core::render`] call.
#[derive(Clone, Copy, Debug, Default)]
pub struct DrawOutcome {
    /// True while an animation/particle needs another frame soon.
    pub animating: bool,
    /// True on the frame animations settle (backend may `malloc_trim`).
    pub just_settled: bool,
}

pub struct Core {
    fonts: Fonts,
    pub paths: Paths,
    pub settings: SettingsData,
    pub marks: Marks,
    pub today: SimpleDate,
    pub display_y: i32,
    pub display_m0: u32,
    pub tab: usize,
    pub anim: AnimState,
    pub hits: Vec<HitRect>,
    pub hover: Option<(f64, f64)>,
    pub hover_in: bool,
    pub pressed: Option<(f64, f64)>,
    pub particles: Vec<Particle>,
    /// Insights-tab scroll offset (logical px, 0 = top, clamped).
    pub insights_scroll: f32,
    wheel_accum: f64,
    last_wheel: Instant,
    was_animating: bool,
}

impl Core {
    /// Build from already-loaded state (used by backends/tests).
    pub fn new(
        fonts: Fonts,
        paths: Paths,
        settings: SettingsData,
        marks: Marks,
        initial_tab: usize,
    ) -> Self {
        let today = today_local();
        let now = Instant::now();
        let mut core = Self {
            fonts,
            paths,
            settings,
            marks,
            today,
            display_y: today.y,
            display_m0: today.m0,
            tab: initial_tab,
            anim: AnimState::new(now),
            hits: Vec::new(),
            hover: None,
            hover_in: false,
            pressed: None,
            particles: Vec::new(),
            insights_scroll: 0.0,
            wheel_accum: 0.0,
            last_wheel: now,
            was_animating: true, // first idle frame trims the startup heap
        };
        core.anim.tab_from = core.tab as f32;
        core
    }

    /// Load fonts/paths/settings/marks from disk and build the core.
    pub fn load(opts: &RunOptions) -> Result<Self, String> {
        let fonts = Fonts::load()?;
        let paths = resolve_paths(opts.data_dir_override.clone());
        let mut settings = load_settings(&paths);
        if let Some(m) = opts.initial_insights_mode {
            settings.insights_mode = m;
        }
        if let Some(g) = opts.goal_days {
            settings.goal_days = g.clamp(1, GOAL_DAYS_MAX);
            if let Err(e) = save_settings(&paths, &settings) {
                eprintln!("warning: {e}");
            }
        }
        let marks = load_marks(&paths);
        Ok(Self::new(fonts, paths, settings, marks, opts.initial_tab))
    }

    pub fn displayed_stats(&self, now: Instant) -> (i32, i32, i32) {
        let targets = (
            current_streak(&self.marks, self.today) as i32,
            best_streak(&self.marks) as i32,
            month_clean(&self.marks, self.display_y, self.display_m0) as i32,
        );
        let p = self.anim.stat_progress(now);
        let from = self.anim.stat_from;
        let lerp = |f: i32, t: i32| (f as f32 + (t - f) as f32 * p).round() as i32;
        (
            lerp(from.0, targets.0),
            lerp(from.1, targets.1),
            lerp(from.2, targets.2),
        )
    }

    pub fn snapshot_stats(&mut self, now: Instant) {
        self.anim.stat_from = self.displayed_stats(now);
        self.anim.stat_start = now;
    }

    pub fn change_month(&mut self, delta: i32, now: Instant) {
        self.snapshot_stats(now);
        let mut m = self.display_m0 as i32 + delta;
        let mut y = self.display_y;
        if m < 0 {
            m = 11;
            y -= 1;
        } else if m > 11 {
            m = 0;
            y += 1;
        }
        self.anim.month_dir = delta as f32;
        self.display_y = y;
        self.display_m0 = m as u32;
        self.anim.month_start = now;
    }

    /// Apply a hit-tested action. `pos` is the pointer position in logical
    /// coordinates (used as the particle-burst origin for day clicks).
    /// Does not draw — the backend redraws after calling this.
    pub fn handle_action(&mut self, action: Action, pos: (f64, f64)) {
        let now = Instant::now();
        match action {
            Action::PrevMonth => self.change_month(-1, now),
            Action::NextMonth => self.change_month(1, now),
            Action::Today => {
                self.snapshot_stats(now);
                let cur_idx = self.display_y * 12 + self.display_m0 as i32;
                let today_idx = self.today.month_index();
                self.anim.month_dir = if today_idx >= cur_idx { 1.0 } else { -1.0 };
                self.display_y = self.today.y;
                self.display_m0 = self.today.m0;
                self.anim.month_start = now;
            }
            Action::ToggleClear => {
                self.settings.clear_mode = !self.settings.clear_mode;
                if let Err(e) = save_settings(&self.paths, &self.settings) {
                    eprintln!("warning: {e}");
                }
            }
            Action::Tab(i) => {
                if i != self.tab {
                    self.snapshot_stats(now);
                    self.anim.tab_from = self.anim.tab_fraction(now, self.tab);
                    self.anim.tab_start = now;
                    self.tab = i;
                    self.anim.view_start = now;
                }
            }
            Action::InsightsMode(m) => {
                if m != self.settings.insights_mode {
                    self.settings.insights_mode = m;
                    if let Err(e) = save_settings(&self.paths, &self.settings) {
                        eprintln!("warning: {e}");
                    }
                    self.anim.view_start = now;
                }
            }
            Action::Day { y, m0, d } => {
                self.snapshot_stats(now);
                let cur = get_state(&self.marks, y, m0, d);
                let nx = if self.settings.clear_mode {
                    ""
                } else {
                    next_state(cur)
                };
                set_state(&mut self.marks, y, m0, d, nx);
                if let Err(e) = save_marks(&self.paths, &self.marks) {
                    eprintln!("warning: {e}");
                }
                if !nx.is_empty() {
                    // particle burst (deterministic pseudo-random spread)
                    let n = if nx == "clean" { 12 } else { 8 };
                    let seed = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|dur| dur.as_nanos() as u64)
                        .unwrap_or(0x9e3779b97f4a7c15)
                        ^ ((y as u64) << 16)
                        ^ ((m0 as u64) << 8)
                        ^ d as u64;
                    let mut s = seed | 1;
                    let mut rnd = move || {
                        s ^= s << 13;
                        s ^= s >> 7;
                        s ^= s << 17;
                        (s % 10000) as f32 / 10000.0
                    };
                    for i in 0..n {
                        let a = 2.0 * std::f32::consts::PI * i as f32 / n as f32 + rnd() * 0.6;
                        let dist = 26.0 + rnd() * 32.0;
                        self.particles.push(Particle {
                            x0: pos.0 as f32,
                            y0: pos.1 as f32,
                            x1: pos.0 as f32 + a.cos() * dist,
                            y1: pos.1 as f32 + a.sin() * dist,
                            born: now,
                            rgb: state_rgb(nx),
                        });
                    }
                }
            }
        }
    }

    /// Topmost hit action at logical `pos`, if any.
    pub fn action_at(&self, pos: (f64, f64)) -> Option<Action> {
        self.hits
            .iter()
            .rev()
            .find(|h| h.contains(pos.0, pos.1))
            .map(|h| h.action.clone())
    }

    /// Pointer motion/enter. Returns true if the hover-highlight state changed
    /// and the backend should redraw.
    pub fn on_pointer_move(&mut self, pos: (f64, f64)) -> bool {
        self.hover = Some(pos);
        let inside = self
            .hits
            .iter()
            .any(|h| h.contains(pos.0, pos.1));
        if inside != self.hover_in {
            self.hover_in = inside;
            true
        } else {
            false
        }
    }

    /// Pointer leave. Returns true if the backend should redraw.
    pub fn on_pointer_leave(&mut self) -> bool {
        self.hover = None;
        if self.hover_in {
            self.hover_in = false;
            true
        } else {
            false
        }
    }

    /// Left-button press: records press/hover and returns the hit action.
    pub fn on_press(&mut self, pos: (f64, f64)) -> Option<Action> {
        self.pressed = Some(pos);
        self.hover = Some(pos);
        self.action_at(pos)
    }

    /// Left-button release.
    pub fn on_release(&mut self) {
        self.pressed = None;
    }

    /// Scroll axis: calendar tab changes month (throttled); insights tab
    /// scrolls the insights column (continuous, clamped).
    /// `absolute` is the pixel delta, `discrete` the wheel-step count.
    /// Returns true if the month changed and the backend should redraw.
    pub fn on_axis(&mut self, absolute: f64, discrete: i32) -> bool {
        if self.tab == 1 {
            // Insights tab: wheel scrolls the column (plasmoid Flickable).
            // Positive delta scrolls forward/down, same sign convention
            // as the calendar month wheel below. Applied continuously
            // (no 300ms month throttle) and clamped to the content.
            let dv = if absolute != 0.0 {
                absolute
            } else {
                discrete as f64 * 10.0
            };
            let new = (self.insights_scroll + dv as f32).clamp(0.0, INS_MAX_SCROLL);
            if (new - self.insights_scroll).abs() > 0.01 {
                self.insights_scroll = new;
                return true;
            }
            return false;
        }
        if self.tab != 0 {
            return false;
        }
        let dv = if absolute != 0.0 {
            absolute
        } else {
            discrete as f64 * 10.0
        };
        self.wheel_accum += dv;
        let now = Instant::now();
        if self.wheel_accum.abs() > 1.0
            && now.duration_since(self.last_wheel) > Duration::from_millis(300)
        {
            let dir = if self.wheel_accum > 0.0 { 1 } else { -1 };
            self.wheel_accum = 0.0;
            self.last_wheel = now;
            self.change_month(dir, now);
            true
        } else {
            false
        }
    }

    /// Render one frame into `pix` (cleared to transparent first), updating
    /// hit rects, midnight rollover, particles and animation state.
    pub fn render(&mut self, pix: &mut Pixmap, scale: f32) -> DrawOutcome {
        // midnight rollover (checked whenever we draw)
        let real_today = today_local();
        if real_today != self.today {
            let was_viewing = self.display_y == self.today.y && self.display_m0 == self.today.m0;
            self.today = real_today;
            if was_viewing {
                self.display_y = real_today.y;
                self.display_m0 = real_today.m0;
            }
        }
        let now = Instant::now();
        self.particles
            .retain(|pt| now.duration_since(pt.born) < Duration::from_millis(700));
        let animating = self.anim.is_animating(now, &self.particles);
        let just_settled = self.was_animating && !animating;
        self.was_animating = animating;
        pix.fill(tiny_skia::Color::TRANSPARENT);
        let displayed = self.displayed_stats(now);
        let params = ViewParams {
            marks: &self.marks,
            today: self.today,
            display_y: self.display_y,
            display_m0: self.display_m0,
            tab: self.tab,
            clear_mode: self.settings.clear_mode,
            insights_mode: self.settings.insights_mode,
            goal_days: self.settings.goal_days,
            anim: &self.anim,
            hover: self.hover,
            pressed: self.pressed,
            particles: &self.particles,
            now,
            displayed,
            scroll: self.insights_scroll,
        };
        self.hits = draw_widget(pix, &mut self.fonts, scale, &params);
        DrawOutcome {
            animating,
            just_settled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings_from(json: &str) -> SettingsData {
        // Mirror load_settings' clamping without touching the filesystem.
        let mut s: SettingsData = serde_json::from_str(json).unwrap_or_default();
        s.insights_mode = s.insights_mode.min(1);
        s.goal_days = s.goal_days.clamp(1, 3650);
        s
    }

    #[test]
    fn goal_days_defaults_to_30() {
        assert_eq!(SettingsData::default().goal_days, 30);
        assert_eq!(settings_from("{}").goal_days, 30);
        assert_eq!(settings_from("{\"clear_mode\":true}").goal_days, 30);
    }

    #[test]
    fn goal_days_clamps_to_sane_range() {
        assert_eq!(settings_from("{\"goal_days\":0}").goal_days, 1);
        assert_eq!(settings_from("{\"goal_days\":7}").goal_days, 7);
        assert_eq!(settings_from("{\"goal_days\":999999}").goal_days, 3650);
    }

    #[test]
    fn goal_days_roundtrips() {
        let s = SettingsData {
            goal_days: 90,
            ..Default::default()
        };
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(settings_from(&text).goal_days, 90);
    }
}
