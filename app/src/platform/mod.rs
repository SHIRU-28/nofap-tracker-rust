//! Platform backends. Each backend owns the OS window/event loop and
//! delegates state/events into [`crate::core::Core`]; it exposes a single
//! entry point `pub fn run(opts: &crate::core::RunOptions)`.
//!
//! - Linux: `linux` (sctk layer-shell) — implemented.
//! - Windows: `windows` — native Win32 layered-window backend
//!   (per-pixel alpha via UpdateLayeredWindow).
//! - macOS: `macos` — thin wrapper over the `winit_soft` backend
//!   (winit + softbuffer, CPU-presented).

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(target_os = "macos")]
pub mod winit_soft;

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "macos")]
pub mod macos;
