//! Windows backend: thin wrapper over the shared winit+softbuffer backend.

use crate::core::RunOptions;

pub fn run(opts: &RunOptions) {
    super::winit_soft::run(opts);
}
