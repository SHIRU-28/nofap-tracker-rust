//! macOS backend: winit + softbuffer implementation.
//! (Windows uses the native layered-window backend in `windows.rs`.)
//!
//! CPU-only software rendering (tiny-skia pixmap presented via softbuffer),
//! redraw-on-demand exactly like the Linux layer-shell backend: the event
//! loop idles in `ControlFlow::Wait`, and a frame is rendered/presented
//! only when state is dirty (pointer/action/resize) or a bounded animation
//! is running (`DrawOutcome.animating` → `ControlFlow::WaitUntil(16ms)` + redraw
//! requests until it settles). No timers, no perpetual redraws.
//!
//! Window: 380x620 logical (matches `render::LOGICAL_W/H`), transparent,
//! undecorated, non-resizable, always-on-top. Position is best-effort
//! top-right of the primary monitor (per `RunOptions.anchor`); the OS may
//! adjust undecorated windows (documented in the Task 2 report).
//!
//! Pixel conversion: softbuffer 0.4 exposes a `[u32]` buffer
//! (`0xAARRGGBB` per its examples; there is no Format enum in 0.4.x).
//! tiny-skia stores premultiplied RGBA, so we unpremultiply first, then
//! pack `(a<<24)|(r<<16)|(g<<8)|b`. macOS CoreGraphics honours the alpha
//! byte, so the crystal transparency shows through.

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use raw_window_handle::HasDisplayHandle;
use softbuffer::{Context, Surface};
use tiny_skia::Pixmap;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState};
use winit::window::{CursorIcon, Window, WindowId, WindowLevel};

use crate::core::{Core, DrawOutcome, RunOptions};
use crate::render::{LOGICAL_H, LOGICAL_W};

struct WinitApp<D: HasDisplayHandle> {
    core: Core,
    anchor: String,
    context: Context<D>,

    window: Option<Rc<Window>>,
    surface: Option<Surface<D, Rc<Window>>>,
    pixmap: Option<Pixmap>,
    surface_size: (u32, u32),
    dirty: bool,
    animating: bool,
    cursor_physical: (f64, f64),
    modifiers: ModifiersState,
}

impl<D: HasDisplayHandle> WinitApp<D> {
    fn new(core: Core, anchor: String, context: Context<D>) -> Self {
        Self {
            core,
            anchor,
            context,
            window: None,
            surface: None,
            pixmap: None,
            surface_size: (0, 0),
            dirty: true,
            animating: false,
            cursor_physical: (0.0, 0.0),
            modifiers: ModifiersState::empty(),
        }
    }

    fn logical_pos(&self) -> (f64, f64) {
        let Some(window) = &self.window else {
            return self.cursor_physical;
        };
        let inner = window.inner_size();
        if inner.width == 0 || inner.height == 0 {
            return self.cursor_physical;
        }
        (
            self.cursor_physical.0 * LOGICAL_W as f64 / inner.width as f64,
            self.cursor_physical.1 * LOGICAL_H as f64 / inner.height as f64,
        )
    }

    fn request_redraw(&mut self) {
        self.dirty = true;
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Render + present one frame. Called from RedrawRequested only when
    /// dirty or animating. Keeps the reused pixmap across frames.
    fn present(&mut self, event_loop: &ActiveEventLoop) {
        let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else {
            return;
        };
        let size = window.inner_size();
        let (bw, bh) = (size.width.max(1), size.height.max(1));
        if (bw, bh) != self.surface_size {
            if let Err(e) = surface.resize(
                NonZeroU32::new(bw).expect("bw >= 1"),
                NonZeroU32::new(bh).expect("bh >= 1"),
            ) {
                eprintln!("warning: softbuffer resize failed: {e}");
                self.animating = false;
                self.dirty = false;
                event_loop.set_control_flow(ControlFlow::Wait);
                return;
            }
            self.surface_size = (bw, bh);
        }
        let mut pix = match self.pixmap.take() {
            Some(p) if p.width() == bw && p.height() == bh => p,
            _ => match Pixmap::new(bw, bh) {
                Some(p) => p,
                None => {
                    self.animating = false;
                    self.dirty = false;
                    event_loop.set_control_flow(ControlFlow::Wait);
                    return;
                }
            },
        };
        let scale = bw as f32 / LOGICAL_W;
        let outcome: DrawOutcome = self.core.render(&mut pix, scale);
        let animating = outcome.animating;

        let Ok(mut buffer) = surface.buffer_mut() else {
            eprintln!("warning: softbuffer buffer_mut failed");
            self.animating = false;
            self.dirty = false;
            self.pixmap = Some(pix);
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        };
        for (src, out) in pix.data().chunks_exact(4).zip(buffer.iter_mut()) {
            let a = src[3] as u32;
            let packed = if a == 0 {
                0
            } else {
                let un = |pm: u8| -> u32 { ((pm as u32 * 255) / a).min(255) };
                (a << 24) | (un(src[0]) << 16) | (un(src[1]) << 8) | un(src[2])
            };
            *out = packed;
        }
        if let Err(e) = buffer.present() {
            eprintln!("warning: softbuffer present failed: {e}");
            self.animating = false;
            self.dirty = false;
            self.pixmap = Some(pix);
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        self.pixmap = Some(pix);

        self.dirty = false;
        self.animating = animating;
        if animating {
            // Bounded animation in progress: pace frames at ~60fps via
            // WaitUntil (about_to_wait requests the redraw on wake)
            // until Core reports it settled (<= ~1.45s by design).
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_millis(16),
            ));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

impl<D: HasDisplayHandle> ApplicationHandler for WinitApp<D> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        event_loop.set_control_flow(ControlFlow::Wait);

        let mut attrs = Window::default_attributes()
            .with_title("NoFap Tracker")
            .with_inner_size(LogicalSize::new(LOGICAL_W, LOGICAL_H))
            .with_transparent(true)
            .with_decorations(false)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop);

        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::WindowAttributesExtMacOS;
            // No skip-taskbar concept on macOS (no taskbar; Dock presence
            // is an app-level activation policy winit does not expose).
            attrs = attrs.with_has_shadow(false);
        }

        // Best-effort initial placement: corner of the primary monitor
        // (10 logical px margin, matching the Linux layer-shell margins).
        if let Some(monitor) = event_loop.primary_monitor() {
            let mpos: PhysicalPosition<i32> = monitor.position();
            let msize: PhysicalSize<u32> = monitor.size();
            let sf = monitor.scale_factor().max(0.25);
            let win_w = (LOGICAL_W as f64 * sf).round() as i32;
            let win_h = (LOGICAL_H as f64 * sf).round() as i32;
            let margin = (10.0 * sf).round() as i32;
            // macOS menu bar sits over the top of the screen (taller on
            // notched models); monitor.size() is the full frame, so a
            // plain 10px top margin tucks the card under the menu bar.
            // Inset top anchors below it instead.
            let menu_inset = (30.0 * sf).round() as i32;
            let (x, y) = match self.anchor.as_str() {
                "bottom-right" => (
                    mpos.x + msize.width as i32 - win_w - margin,
                    mpos.y + msize.height as i32 - win_h - margin,
                ),
                "top-left" => (mpos.x + margin, mpos.y + margin + menu_inset),
                "bottom-left" => (
                    mpos.x + margin,
                    mpos.y + msize.height as i32 - win_h - margin,
                ),
                _ => (
                    mpos.x + msize.width as i32 - win_w - margin,
                    mpos.y + margin + menu_inset,
                ),
            };
            attrs = attrs.with_position(PhysicalPosition::new(x, y));
        }

        let window = match event_loop.create_window(attrs) {
            Ok(w) => w,
            Err(e) => {
                eprintln!("error: failed to create window: {e}");
                event_loop.exit();
                return;
            }
        };
        // winit::Window is not Clone in 0.30; share it via Rc (softbuffer
        // example pattern) so both the surface and event handling own it.
        let window = Rc::new(window);
        let surface = match Surface::new(&self.context, window.clone()) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("error: failed to create softbuffer surface: {e}");
                event_loop.exit();
                return;
            }
        };
        self.surface = Some(surface);
        self.window = Some(window);
        self.request_redraw();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = &self.window else { return };
        if window_id != window.id() {
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_physical = (position.x, position.y);
                if self.core.on_pointer_move(self.logical_pos()) {
                    // Pointing hand over interactive elements (QML
                    // MouseAreas all use PointingHandCursor).
                    window.set_cursor(if self.core.hover_in {
                        CursorIcon::Pointer
                    } else {
                        CursorIcon::Default
                    });
                    self.request_redraw();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                if self.core.on_pointer_leave() {
                    window.set_cursor(CursorIcon::Default);
                    self.request_redraw();
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if button != MouseButton::Left {
                    return;
                }
                let pos = self.logical_pos();
                match state {
                    ElementState::Pressed => {
                        // Mirror linux.rs: action (incl. persistence inside
                        // Core) then redraw; no hit -> still redraw for the
                        // pressed visual.
                        match self.core.on_press(pos) {
                            Some(action) => self.core.handle_action(action, pos),
                            None => {}
                        }
                        self.request_redraw();
                    }
                    ElementState::Released => {
                        self.core.on_release();
                        self.request_redraw();
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // Positive delta (wheel up / line up) maps to +1 like the
                // Linux Axis handler (accum > 0 -> change_month(+1)).
                let changed = match delta {
                    MouseScrollDelta::LineDelta(_, y) => self.core.on_axis(0.0, y.round() as i32),
                    // PixelDelta is in physical (device) px — convert to
                    // logical so trackpad scroll speed matches 1x displays
                    // on Retina instead of scrolling twice as fast.
                    MouseScrollDelta::PixelDelta(p) => {
                        self.core.on_axis(p.y / window.scale_factor().max(0.25), 0)
                    }
                };
                if changed {
                    self.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                if self.dirty || self.animating {
                    self.present(event_loop);
                }
            }
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers = m.state();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                // Cmd+Q quits on macOS (this backend only compiles there).
                #[cfg(target_os = "macos")]
                if event.state == ElementState::Pressed
                    && event.logical_key == Key::Character("q".into())
                    && self.modifiers.super_key()
                {
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if self.animating {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }
}

/// Entry point for the Windows/macOS backend. Blocks until the window is
/// closed; returns normally (process exit 0) on CloseRequested.
pub fn run(opts: &RunOptions) {
    let core = match Core::load(opts) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    // Accessory activation policy (macOS): a floating widget must not
    // appear as a regular app — no Dock icon, no menu-bar app name
    // (matches the Linux layer-shell / Windows toolwindow presence).
    let mut builder = EventLoop::builder();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder.with_activation_policy(ActivationPolicy::Accessory);
        builder.with_default_menu(false);
    }
    let event_loop = match builder.build() {
        Ok(el) => el,
        Err(e) => {
            eprintln!("error: failed to create event loop: {e}");
            std::process::exit(1);
        }
    };
    let context = match Context::new(event_loop.owned_display_handle()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: failed to create softbuffer context: {e}");
            std::process::exit(1);
        }
    };
    let mut app = WinitApp::new(core, opts.anchor.clone(), context);
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("error: event loop failed: {e}");
        std::process::exit(1);
    }
}
