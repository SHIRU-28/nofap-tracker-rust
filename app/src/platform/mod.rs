//! Platform backends. Each backend owns the OS window/event loop and
//! delegates state/events into [`crate::core::Core`]; it exposes a single
//! entry point `pub fn run(opts: &crate::core::RunOptions)`.
//!
//! - Linux: `linux` (sctk layer-shell) — implemented.
//! - Windows/macOS: `windows` / `macos` — cfg-gated stubs for Task 2, which
//!   fills them with the shared winit+softbuffer backend.

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "macos")]
pub mod macos;
