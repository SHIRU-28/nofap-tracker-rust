//! NoFap Tracker — Rust rebuild of the KDE Plasma QML widget as a lean
//! standalone Wayland layer-shell widget (smithay-client-toolkit + tiny-skia).
//!
//! Data lives in $XDG_DATA_HOME/nofap-tracker/data.json in the exact same
//! marks format as the QML plasmoid; settings.json sits in $XDG_CONFIG_HOME.
//! CLI: --check-data, --import-data <path>, --output-index N,
//!      --anchor top-right|bottom-right|top-left|bottom-left, --data-dir <path>

mod model;
mod render;
mod text;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use smithay_client_toolkit::reexports::client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData},
    delegate_registry,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
    },
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use tiny_skia::Pixmap;

use model::{
    Action, Marks, SimpleDate, best_streak, current_streak, get_state, marks_from_json,
    month_clean, next_state, set_state, state_rgb, today_local,
};
use render::{AnimState, LOGICAL_H, LOGICAL_W, Particle, ViewParams};
use text::Fonts;

// ---------------- paths & persistence ----------------

#[derive(Clone)]
struct Paths {
    data_file: PathBuf,
    settings_file: PathBuf,
}

fn xdg_dir(env: &str, fallback_suffix: &str) -> PathBuf {
    if let Ok(v) = std::env::var(env) {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(fallback_suffix)
}

fn resolve_paths(data_dir_override: Option<PathBuf>) -> Paths {
    let data_dir = data_dir_override
        .unwrap_or_else(|| xdg_dir("XDG_DATA_HOME", ".local/share").join("nofap-tracker"));
    let config_dir = xdg_dir("XDG_CONFIG_HOME", ".config").join("nofap-tracker");
    Paths {
        data_file: data_dir.join("data.json"),
        settings_file: config_dir.join("settings.json"),
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct SettingsData {
    #[serde(default)]
    clear_mode: bool,
    #[serde(default)]
    insights_mode: u8,
    /// Which output (by registry order) the widget anchors to. On the
    /// original machine the laptop panel (where the QML widget lived) is
    /// registry output 0; verified empirically by screenshot.
    #[serde(default = "default_output_index")]
    output_index: usize,
}

fn default_output_index() -> usize {
    0
}

impl Default for SettingsData {
    fn default() -> Self {
        Self {
            clear_mode: false,
            insights_mode: 0,
            output_index: default_output_index(),
        }
    }
}

fn atomic_write_json(path: &PathBuf, value: &serde_json::Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    // fsync the tmp file before rename so a crash cannot leave a torn file.
    if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&tmp) {
        let _ = f.sync_all();
    }
    std::fs::rename(&tmp, path).map_err(|e| format!("rename to {}: {e}", path.display()))?;
    Ok(())
}

fn save_marks(paths: &Paths, marks: &Marks) -> Result<(), String> {
    let v = serde_json::to_value(marks).map_err(|e| e.to_string())?;
    atomic_write_json(&paths.data_file, &v)
}

fn save_settings(paths: &Paths, s: &SettingsData) -> Result<(), String> {
    let v = serde_json::to_value(s).map_err(|e| e.to_string())?;
    atomic_write_json(&paths.settings_file, &v)
}

fn load_marks(paths: &Paths) -> Marks {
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

fn load_settings(paths: &Paths) -> SettingsData {
    match std::fs::read_to_string(&paths.settings_file) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => SettingsData::default(),
    }
}

fn print_data_summary(marks: &Marks) {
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

// ---------------- the app ----------------

struct App {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    shm: Shm,

    layer: Option<LayerSurface>,
    exit: bool,
    first_configure: bool,
    pool: SlotPool,
    scale: i32,
    pointer: Option<wl_pointer::WlPointer>,

    fonts: Fonts,
    paths: Paths,
    settings: SettingsData,
    marks: Marks,

    today: SimpleDate,
    display_y: i32,
    display_m0: u32,
    tab: usize,
    anim: AnimState,
    hits: Vec<model::HitRect>,
    hover: Option<(f64, f64)>,
    hover_in: bool,
    pressed: Option<(f64, f64)>,
    particles: Vec<Particle>,
    wheel_accum: f64,
    last_wheel: Instant,
    /// Reused render target (avoids a ~1 MB alloc/free every frame).
    pixmap: Option<Pixmap>,
    was_animating: bool,
}

impl App {
    fn displayed_stats(&self, now: Instant) -> (i32, i32, i32) {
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

    fn snapshot_stats(&mut self, now: Instant) {
        self.anim.stat_from = self.displayed_stats(now);
        self.anim.stat_start = now;
    }

    fn change_month(&mut self, delta: i32, now: Instant) {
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

    fn handle_action(&mut self, action: Action, qh: &QueueHandle<Self>, pos: (f64, f64)) {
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
        self.draw(qh);
    }

    fn draw(&mut self, qh: &QueueHandle<Self>) {
        let Some(layer) = self.layer.clone() else {
            return;
        };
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
        if self.was_animating && !animating {
            // Return freed heap pages to the OS once animations settle.
            unsafe {
                libc::malloc_trim(0);
            }
        }
        self.was_animating = animating;
        let scale = self.scale.max(1);
        let bw = (LOGICAL_W * scale as f32).round() as u32;
        let bh = (LOGICAL_H * scale as f32).round() as u32;
        let mut pix = match self.pixmap.take() {
            Some(p) if p.width() == bw && p.height() == bh => p,
            _ => Pixmap::new(bw, bh).expect("pixmap allocation failed"),
        };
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
            anim: &self.anim,
            hover: self.hover,
            pressed: self.pressed,
            particles: &self.particles,
            now,
            displayed,
        };
        let hits = render::draw_widget(&mut pix, &mut self.fonts, scale as f32, &params);
        self.hits = hits;

        let stride = bw as i32 * 4;
        let (buffer, canvas) = self
            .pool
            .create_buffer(bw as i32, bh as i32, stride, wl_shm::Format::Argb8888)
            .expect("create shm buffer");
        // tiny-skia stores premultiplied RGBA bytes; wl_shm Argb8888 on LE
        // expects B,G,R,A in memory — swap R and B.
        for (src, dst) in pix.data().chunks_exact(4).zip(canvas.chunks_exact_mut(4)) {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = src[3];
        }
        self.pixmap = Some(pix);
        let surface = layer.wl_surface();
        surface.damage_buffer(0, 0, bw as i32, bh as i32);
        if animating {
            surface.frame(qh, FrameCallbackData(surface.clone()));
        }
        buffer.attach_to(surface).expect("attach buffer");
        layer.commit();
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        new_factor: i32,
    ) {
        self.scale = new_factor;
        if !self.first_configure {
            self.draw(qh);
        }
    }
    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
    }
    fn frame(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        self.draw(qh);
    }
    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _c: &Connection, _q: &QueueHandle<Self>, _o: wl_output::WlOutput) {}
    fn update_output(&mut self, _c: &Connection, _q: &QueueHandle<Self>, _o: wl_output::WlOutput) {}
    fn output_destroyed(
        &mut self,
        _c: &Connection,
        _q: &QueueHandle<Self>,
        _o: wl_output::WlOutput,
    ) {
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _c: &Connection, _q: &QueueHandle<Self>, _l: &LayerSurface) {
        self.exit = true;
    }
    fn configure(
        &mut self,
        _c: &Connection,
        qh: &QueueHandle<Self>,
        _l: &LayerSurface,
        _configure: smithay_client_toolkit::shell::wlr_layer::LayerSurfaceConfigure,
        _serial: u32,
    ) {
        if self.first_configure {
            self.first_configure = false;
        }
        self.draw(qh);
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _c: &Connection, _q: &QueueHandle<Self>, _s: wl_seat::WlSeat) {}
    fn new_capability(
        &mut self,
        _c: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer && self.pointer.is_none() {
            match self.seat_state.get_pointer(qh, &seat) {
                Ok(p) => self.pointer = Some(p),
                Err(e) => eprintln!("warning: get_pointer failed: {e}"),
            }
        }
    }
    fn remove_capability(
        &mut self,
        _c: &Connection,
        _q: &QueueHandle<Self>,
        _seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer {
            if let Some(p) = self.pointer.take() {
                p.release();
            }
        }
    }
    fn remove_seat(&mut self, _c: &Connection, _q: &QueueHandle<Self>, _s: wl_seat::WlSeat) {}
}

impl PointerHandler for App {
    fn pointer_frame(
        &mut self,
        _c: &Connection,
        qh: &QueueHandle<Self>,
        _p: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        let Some(layer) = self.layer.clone() else {
            return;
        };
        for event in events {
            if &event.surface != layer.wl_surface() {
                continue;
            }
            match event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    self.hover = Some(event.position);
                    let inside = self
                        .hits
                        .iter()
                        .any(|h| h.contains(event.position.0, event.position.1));
                    if inside != self.hover_in {
                        self.hover_in = inside;
                        self.draw(qh);
                    }
                }
                PointerEventKind::Leave { .. } => {
                    self.hover = None;
                    if self.hover_in {
                        self.hover_in = false;
                        self.draw(qh);
                    }
                }
                PointerEventKind::Press { button, .. } => {
                    if button != 0x110 {
                        continue; // BTN_LEFT
                    }
                    self.pressed = Some(event.position);
                    self.hover = Some(event.position);
                    let action = self
                        .hits
                        .iter()
                        .rev()
                        .find(|h| h.contains(event.position.0, event.position.1))
                        .map(|h| h.action.clone());
                    match action {
                        Some(a) => self.handle_action(a, qh, event.position),
                        None => self.draw(qh),
                    }
                }
                PointerEventKind::Release { button, .. } => {
                    if button == 0x110 {
                        self.pressed = None;
                        self.draw(qh);
                    }
                }
                PointerEventKind::Axis { vertical, .. } => {
                    if self.tab != 0 {
                        continue;
                    }
                    let dv = if vertical.absolute != 0.0 {
                        vertical.absolute
                    } else {
                        vertical.discrete as f64 * 10.0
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
                        self.draw(qh);
                    }
                }
            }
        }
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_registry!(App);

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

smithay_client_toolkit::delegate_dispatch2!(App);

// ---------------- main ----------------

const USAGE: &str = "\
nofap-tracker-rust — NoFap tracking calendar widget (Rust/Wayland layer-shell)

USAGE:
  nofap-tracker-rust [OPTIONS]

OPTIONS:
      --check-data            Print loaded data summary and exit (no GUI)
      --import-data <path>    Import marks JSON (QML format) into the data file and exit
      --data-dir <path>       Use an alternate data directory
      --output-index <n>      Anchor to output n (registry order, default from settings)
      --anchor <where>        top-right (default) | bottom-right | top-left | bottom-left
      --tab <name>            Start on calendar | insights | milestones (QA)
      --insights-mode <0|1>   Start insights in month (0) or all-time (1) mode (QA)
  -h, --help                  Show this help
  -V, --version               Show version
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut data_dir: Option<PathBuf> = None;
    let mut output_index: Option<usize> = None;
    let mut anchor = "top-right";
    let mut i = 0;
    let mut mode_check = false;
    let mut mode_import: Option<PathBuf> = None;
    let mut initial_tab: Option<usize> = None;
    let mut initial_insights_mode: Option<u8> = None;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return;
            }
            "-V" | "--version" => {
                println!("nofap-tracker-rust {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--check-data" => mode_check = true,
            "--import-data" => {
                i += 1;
                mode_import = args.get(i).map(PathBuf::from);
            }
            "--data-dir" => {
                i += 1;
                data_dir = args.get(i).map(PathBuf::from);
            }
            "--output-index" => {
                i += 1;
                output_index = args.get(i).and_then(|s| s.parse().ok());
            }
            "--anchor" => {
                i += 1;
                if let Some(a) = args.get(i) {
                    anchor = a.as_str();
                }
            }
            "--tab" => {
                i += 1;
                initial_tab = match args.get(i).map(|s| s.as_str()) {
                    Some("insights") => Some(1),
                    Some("milestones") => Some(2),
                    _ => Some(0),
                };
            }
            "--insights-mode" => {
                i += 1;
                initial_insights_mode = args
                    .get(i)
                    .and_then(|s| s.parse::<u8>().ok())
                    .map(|m| m.min(1));
            }
            other => {
                eprintln!("unknown argument: {other}\n\n{USAGE}");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    let paths = resolve_paths(data_dir);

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
        let marks = marks_from_json(&v);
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

    let fonts = match Fonts::load() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    let mut settings = load_settings(&paths);
    if let Some(m) = initial_insights_mode {
        settings.insights_mode = m;
    }
    let marks = load_marks(&paths);
    let today = today_local();
    let now = Instant::now();

    let conn = match Connection::connect_to_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: cannot connect to Wayland compositor: {e}");
            std::process::exit(1);
        }
    };
    let (globals, mut event_queue) = match registry_queue_init(&conn) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: registry init failed: {e}");
            std::process::exit(1);
        }
    };
    let qh = event_queue.handle();

    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor is not available");
    let layer_shell = LayerShell::bind(&globals, &qh).expect("wlr-layer-shell is not available");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm is not available");

    let pool_bytes = (LOGICAL_W as usize) * (LOGICAL_H as usize) * 4 * 4;
    let pool = SlotPool::new(pool_bytes, &shm).expect("failed to create shm pool");

    let mut app = App {
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        shm,
        layer: None,
        exit: false,
        first_configure: true,
        pool,
        scale: 1,
        pointer: None,
        fonts,
        paths: paths.clone(),
        settings: settings.clone(),
        marks,
        today,
        display_y: today.y,
        display_m0: today.m0,
        tab: initial_tab.unwrap_or(0),
        anim: AnimState::new(now),
        hits: Vec::new(),
        hover: None,
        hover_in: false,
        pressed: None,
        particles: Vec::new(),
        wheel_accum: 0.0,
        last_wheel: now,
        pixmap: None,
        was_animating: true, // first idle frame trims the startup heap
    };
    app.anim.tab_from = app.tab as f32;

    // Populate the output list, then create the layer surface on the chosen one.
    let _ = event_queue.roundtrip(&mut app);
    let outputs: Vec<_> = app.output_state.outputs().collect();
    let out_idx = output_index.unwrap_or(settings.output_index);
    let picked = outputs.get(out_idx).or_else(|| outputs.first());
    if picked.is_none() {
        eprintln!("error: no Wayland outputs reported");
        std::process::exit(1);
    }

    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(
        &qh,
        surface,
        Layer::Top,
        Some("nofap-tracker-rust"),
        picked,
    );
    let (anchor_flags, margin) = match anchor {
        "bottom-right" => (Anchor::BOTTOM | Anchor::RIGHT, (0, 10, 10, 0)),
        "top-left" => (Anchor::TOP | Anchor::LEFT, (10, 0, 0, 10)),
        "bottom-left" => (Anchor::BOTTOM | Anchor::LEFT, (0, 0, 10, 10)),
        _ => (Anchor::TOP | Anchor::RIGHT, (10, 10, 0, 0)),
    };
    layer.set_anchor(anchor_flags);
    layer.set_margin(margin.0, margin.1, margin.2, margin.3);
    layer.set_exclusive_zone(0);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.set_size(LOGICAL_W as u32, LOGICAL_H as u32);
    app.layer = Some(layer.clone());
    layer.commit();

    loop {
        match event_queue.blocking_dispatch(&mut app) {
            Ok(_) => {}
            Err(e) => {
                eprintln!("error: wayland dispatch failed: {e}");
                break;
            }
        }
        if app.exit {
            break;
        }
    }
}
