//! Platform backends. Each backend owns the OS window/event loop and
//! delegates state/events into [`crate::core::Core`]; it exposes a single
//! entry point `pub fn run(opts: &crate::core::RunOptions)`.
//!
//! - Linux: `linux` (sctk layer-shell) — implemented.
//! - Windows/macOS: `windows` / `macos` — thin wrappers over the shared
//!   `winit_soft` backend (winit + softbuffer, CPU-presented).

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(any(target_os = "windows", target_os = "macos"))]
pub mod winit_soft;

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "macos")]
pub mod macos;
