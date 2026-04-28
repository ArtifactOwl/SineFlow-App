//! SineFlow Plugin API
//!
//! This crate provides everything a plugin DLL needs:
//! - FFI-safe type definitions (`types`)
//! - The node interface via vtable (`node`)
//! - API version constants (`version`)
//! - GPU operations stub for future Phase 3 (`gpu`)
//!
//! Plugin authors depend only on this crate (no sineflow internals).
//! Use the `sineflow_plugin!` macro to export a complete plugin with
//! minimal boilerplate.

pub mod gpu;
pub mod node;
pub mod types;
pub mod version;

pub use gpu::*;
pub use node::*;
pub use types::*;
pub use version::*;
