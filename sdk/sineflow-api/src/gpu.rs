//! GPU operations provided by the host.
//!
//! In Phase 1+2 (CPU-only plugins), the `GpuOps` pointer in
//! `FfiProcessContext` is always NULL.  Plugins should check for
//! null and fall back to CPU rendering.
//!
//! Phase 3 will populate these function pointers with real GPU operations.

use std::ffi::c_void;

/// GPU operations table provided by the host.
///
/// All function pointers are `Option` — check for `None` before calling.
/// In Phase 1+2, `ctx.gpu` is a null pointer, so this struct is never accessed.
/// Phase 3 populates these with real GPU operations (compute path only).
///
/// **Lifetime contract**: the `GpuOps` pointer is valid only for the duration
/// of the `process()` call. Plugins MUST NOT store it across frames.
///
/// **Layout convention**: new fields may only be appended at the end.
/// This preserves ABI compatibility with plugins built against older minors.
///
/// **Compute entry point**: plugins must use `@compute @workgroup_size(...)
/// fn main(...)` as the entry point for shaders compiled via `compile_shader`.
///
/// **Bind group (v1 limitation)**: `dispatch_compute` auto-binds all buffers
/// created by the calling plugin, in creation order, to `@binding(0), @binding(1), ...`.
/// Explicit bind group control is deferred to a future API revision.
#[repr(C)]
pub struct GpuOps {
    /// Opaque host-side GPU context.
    pub ctx: *mut c_void,

    /// Compile a WGSL shader string.  Returns an opaque handle.
    /// Available in Phase 3.
    pub compile_shader:
        Option<unsafe extern "C" fn(ctx: *mut c_void, wgsl: *const u8, len: usize) -> u64>,

    /// Create a GPU buffer of `size` bytes.  Returns an opaque handle.
    /// Available in Phase 3.
    pub create_buffer: Option<unsafe extern "C" fn(ctx: *mut c_void, size: usize) -> u64>,

    /// Write data to a GPU buffer.
    /// Available in Phase 3.
    pub write_buffer:
        Option<unsafe extern "C" fn(ctx: *mut c_void, buffer: u64, data: *const u8, len: usize)>,

    /// Read data from a GPU buffer.
    /// Available in Phase 3.
    pub read_buffer:
        Option<unsafe extern "C" fn(ctx: *mut c_void, buffer: u64, out: *mut u8, len: usize)>,

    /// Dispatch a compute shader (deprecated — use `dispatch_compute_bound` for explicit bindings).
    /// Auto-binds all buffers in creation order. Available in Phase 3.
    pub dispatch_compute:
        Option<unsafe extern "C" fn(ctx: *mut c_void, shader: u64, x: u32, y: u32, z: u32)>,

    // ── Phase 3b: texture handles + explicit bind groups (v1.2.0) ────────
    /// Create a GPU texture. Format: 0=Rgba8, 1=Rgba16Float, 2=Rgba32Float, 3=R32Float.
    /// Returns an opaque handle (0 on failure).
    pub create_texture:
        Option<unsafe extern "C" fn(ctx: *mut c_void, width: u32, height: u32, format: u32) -> u64>,

    /// Dispatch a compute shader with explicit buffer and texture bindings.
    /// Bind group 0 layout: buffers first (storage read_write), then textures
    /// (texture_storage_2d read_write), in the order given by the handle arrays.
    /// Binding index = array position (buffers[0] → @binding(0), textures[0] → @binding(buffer_count), etc.).
    pub dispatch_compute_bound: Option<
        unsafe extern "C" fn(
            ctx: *mut c_void,
            shader: u64,
            buffer_handles: *const u64,
            buffer_count: u32,
            texture_handles: *const u64,
            texture_count: u32,
            x: u32,
            y: u32,
            z: u32,
        ),
    >,

    /// Release a GPU texture handle. Idempotent — unknown handles are no-ops.
    pub release_texture: Option<unsafe extern "C" fn(ctx: *mut c_void, handle: u64)>,

    /// Release a GPU buffer handle. Idempotent — unknown handles are no-ops.
    pub release_buffer: Option<unsafe extern "C" fn(ctx: *mut c_void, handle: u64)>,
}
