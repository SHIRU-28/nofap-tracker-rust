//! Linux backend: Wayland layer-shell via smithay-client-toolkit.
//!
//! Adapted mechanically from the original `src/main.rs`: this module owns all
//! sctk boilerplate (Compositor/Output/LayerShell/Seat/Pointer/Shm) and the
//! shm pixmap present + frame callbacks, delegating widget state and events
//! into [`crate::core::Core`]. `output_index` is Linux-only and comes from
//! `--output-index` (default 0) rather than the shared settings file.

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

use crate::core::{Core, RunOptions};
use crate::render::{LOGICAL_H, LOGICAL_W};

struct LinuxApp {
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
    /// Reused render target (avoids a ~1 MB alloc/free every frame).
    pixmap: Option<Pixmap>,

    core: Core,
}

impl LinuxApp {
    fn draw(&mut self, qh: &QueueHandle<Self>) {
        let Some(layer) = self.layer.clone() else {
            return;
        };
        let scale = self.scale.max(1);
        let bw = (LOGICAL_W * scale as f32).round() as u32;
        let bh = (LOGICAL_H * scale as f32).round() as u32;
        let mut pix = match self.pixmap.take() {
            Some(p) if p.width() == bw && p.height() == bh => p,
            _ => match Pixmap::new(bw, bh) {
                Some(p) => p,
                None => {
                    eprintln!("error: pixmap allocation failed ({bw}x{bh})");
                    std::process::exit(1);
                }
            },
        };
        let outcome = self.core.render(&mut pix, scale as f32);
        if outcome.just_settled {
            // Return freed heap pages to the OS once animations settle.
            unsafe {
                libc::malloc_trim(0);
            }
        }

        let stride = bw as i32 * 4;
        let (buffer, canvas) = match self
            .pool
            .create_buffer(bw as i32, bh as i32, stride, wl_shm::Format::Argb8888)
        {
            Ok(v) => v,
            Err(e) => {
                eprintln!("error: create shm buffer failed: {e}");
                std::process::exit(1);
            }
        };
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
        if outcome.animating {
            surface.frame(qh, FrameCallbackData(surface.clone()));
        }
        if let Err(e) = buffer.attach_to(surface) {
            eprintln!("error: attach buffer failed: {e}");
            std::process::exit(1);
        }
        layer.commit();
    }
}

impl CompositorHandler for LinuxApp {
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

impl OutputHandler for LinuxApp {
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

impl LayerShellHandler for LinuxApp {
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

impl SeatHandler for LinuxApp {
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

impl PointerHandler for LinuxApp {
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
                    if self.core.on_pointer_move(event.position) {
                        self.draw(qh);
                    }
                }
                PointerEventKind::Leave { .. } => {
                    if self.core.on_pointer_leave() {
                        self.draw(qh);
                    }
                }
                PointerEventKind::Press { button, .. } => {
                    if button != 0x110 {
                        continue; // BTN_LEFT
                    }
                    match self.core.on_press(event.position) {
                        Some(a) => {
                            self.core.handle_action(a, event.position);
                            self.draw(qh);
                        }
                        None => self.draw(qh),
                    }
                }
                PointerEventKind::Release { button, .. } => {
                    if button == 0x110 {
                        self.core.on_release();
                        self.draw(qh);
                    }
                }
                PointerEventKind::Axis { vertical, .. } => {
                    if self
                        .core
                        .on_axis(vertical.absolute, vertical.discrete as i32)
                    {
                        self.draw(qh);
                    }
                }
            }
        }
    }
}

impl ShmHandler for LinuxApp {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_registry!(LinuxApp);

impl ProvidesRegistryState for LinuxApp {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

smithay_client_toolkit::delegate_dispatch2!(LinuxApp);

/// Entry point for the Linux backend. Blocks until the layer surface closes.
pub fn run(opts: &RunOptions) {
    let core = match Core::load(opts) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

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

    // Startup failures (e.g. a compositor without wlr-layer-shell, such
    // as GNOME/Mutter) must be a clean error + exit, not a panic.
    macro_rules! bind_or_exit {
        ($expr:expr, $what:expr) => {
            match $expr {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("error: {} is not available: {e}", $what);
                    std::process::exit(1);
                }
            }
        };
    }
    let compositor = bind_or_exit!(CompositorState::bind(&globals, &qh), "wl_compositor");
    let layer_shell = bind_or_exit!(
        LayerShell::bind(&globals, &qh),
        "wlr-layer-shell (requires a Wayland compositor with layer-shell support, e.g. KWin or wlroots; on other desktops use the KDE plasmoid)"
    );
    let shm = bind_or_exit!(Shm::bind(&globals, &qh), "wl_shm");

    let pool_bytes = (LOGICAL_W as usize) * (LOGICAL_H as usize) * 4 * 4;
    let pool = bind_or_exit!(SlotPool::new(pool_bytes, &shm), "shm pool");

    let mut app = LinuxApp {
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
        pixmap: None,
        core,
    };

    // Populate the output list, then create the layer surface on the chosen one.
    let _ = event_queue.roundtrip(&mut app);
    let outputs: Vec<_> = app.output_state.outputs().collect();
    let out_idx = opts.output_index.unwrap_or(0);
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
    let (anchor_flags, margin) = match opts.anchor.as_str() {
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
