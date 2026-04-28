//! FFI node interface — vtable, metadata, process context, and macros.
//!
//! Plugin nodes implement a set of C-callable functions.  The `sineflow_node!`
//! macro generates the vtable automatically from a Rust struct that implements
//! a small trait-like interface.

use crate::types::*;
use std::ffi::c_void;

// ─── Port & Param definitions ───────────────────────────────────────────────

/// FFI-safe port definition (corresponds to `PortDef` in the host).
#[repr(C)]
pub struct FfiPortDef {
    pub name: FfiString,
    pub port_type: FfiPortType,
    pub description: FfiString,
    /// If port_type is Float, this is the default value.  Otherwise ignored.
    pub default_float: f32,
    /// true if a default value is provided.
    pub has_default: u8,
}

/// FFI-safe parameter definition.
#[repr(C)]
pub struct FfiParamDef {
    pub name: FfiString,
    pub description: FfiString,
    pub kind: FfiParamKind,
    // FloatSlider
    pub float_min: f32,
    pub float_max: f32,
    pub float_default: f32,
    // IntSlider
    pub int_min: i32,
    pub int_max: i32,
    pub int_default: i32,
    // Toggle
    pub bool_default: u8,
    // Dropdown: semicolon-separated option list in `dropdown_options`.
    pub dropdown_options: FfiString,
    pub dropdown_default: u32,
    // ColorPicker
    pub color_default: [f32; 4],
}

// ─── Node Metadata ──────────────────────────────────────────────────────────

/// Complete metadata for a plugin node type.
#[repr(C)]
pub struct FfiNodeMetadata {
    pub type_id: FfiString,
    pub display_name: FfiString,
    pub category: FfiNodeCategory,
    pub description: FfiString,
    pub inputs: *const FfiPortDef,
    pub num_inputs: u32,
    pub outputs: *const FfiPortDef,
    pub num_outputs: u32,
    pub params: *const FfiParamDef,
    pub num_params: u32,
}

// ─── Process Context ────────────────────────────────────────────────────────

/// FFI-safe process context passed to the node's `process` function.
///
/// Input/output access is via function pointers — the plugin calls back
/// into the host to read inputs and write outputs.  This avoids copying
/// large data structures across the FFI boundary.
#[repr(C)]
pub struct FfiProcessContext {
    pub frame: u64,
    pub time: f64,
    pub dt: f64,
    pub fps: f64,
    pub sample_rate: u32,

    /// Opaque host-side context pointer (passed to all callbacks).
    pub host_ctx: *mut c_void,

    /// Read an input port value.
    /// `name` is the port name, returns the current value.
    pub get_input: unsafe extern "C" fn(host_ctx: *mut c_void, name: FfiStr) -> FfiPortValue,

    /// Write an output port value.
    pub set_output: unsafe extern "C" fn(host_ctx: *mut c_void, name: FfiStr, value: FfiPortValue),

    /// Write a texture output (convenience for the common case).
    /// `pixels` is RGBA data, `len` is byte count.
    pub set_output_texture: unsafe extern "C" fn(
        host_ctx: *mut c_void,
        name: FfiStr,
        id: u64,
        width: u32,
        height: u32,
        pixels: *const u8,
        pixels_len: usize,
    ),

    /// Read a parameter value.
    pub get_param: unsafe extern "C" fn(host_ctx: *mut c_void, name: FfiStr) -> FfiParamValue,

    /// GPU operations (NULL in Phase 1+2).
    pub gpu: *const crate::gpu::GpuOps,

    /// Write a GPU texture output (zero-readback path, Phase 3b v1.2.0+).
    /// `gpu_handle` is from `GpuOps::create_texture`. Format: 0=Rgba8, etc.
    /// Plugins built against v1.0/v1.1 don't see this field — they use the pixel path.
    pub set_output_texture_gpu: Option<
        unsafe extern "C" fn(
            host_ctx: *mut c_void,
            name: FfiStr,
            gpu_handle: u64,
            width: u32,
            height: u32,
            format: u32,
        ),
    >,
}

// ─── Node VTable ────────────────────────────────────────────────────────────

/// Function pointer table for a plugin node type.
/// Each function receives the node instance pointer as the first argument.
#[repr(C)]
pub struct FfiNodeVtable {
    /// Create a new instance.  Returns an opaque pointer.
    pub create: unsafe extern "C" fn() -> *mut c_void,

    /// Destroy the instance (free memory).
    pub destroy: unsafe extern "C" fn(instance: *mut c_void),

    /// Return metadata.  The host copies the data immediately;
    /// the plugin may free it after this call returns.
    pub metadata: unsafe extern "C" fn(instance: *const c_void) -> FfiNodeMetadata,

    /// Initialize the node (called once after creation).
    /// Return true on success, false on failure.
    pub initialize: unsafe extern "C" fn(instance: *mut c_void) -> bool,

    /// Process one frame.
    pub process: unsafe extern "C" fn(instance: *mut c_void, ctx: *mut FfiProcessContext),

    /// Clean up resources (called before destroy).
    pub cleanup: unsafe extern "C" fn(instance: *mut c_void),

    /// Notify of a parameter change.
    pub on_param_changed:
        unsafe extern "C" fn(instance: *mut c_void, name: FfiStr, value: *const FfiParamValue),

    /// Whether this node needs GPU access.
    pub needs_gpu: unsafe extern "C" fn(instance: *const c_void) -> bool,
}

// Vtable is just function pointers — safe to share across threads.
unsafe impl Send for FfiNodeVtable {}
unsafe impl Sync for FfiNodeVtable {}

// ─── Plugin Info ────────────────────────────────────────────────────────────

/// Top-level plugin metadata returned by `sineflow_plugin_info()`.
#[repr(C)]
pub struct FfiPluginInfo {
    pub name: FfiString,
    pub author: FfiString,
    pub version: FfiString,
    pub description: FfiString,
}

// ─── Plugin Node trait (for use with macros) ────────────────────────────────

/// Trait that plugin node types implement.  The `sineflow_node!` macro
/// generates the FFI vtable functions from this trait.
pub trait PluginNode: Sized {
    /// Unique type ID string (e.g. "plugin_plasma").
    const TYPE_ID: &'static str;

    fn new() -> Self;
    fn metadata(&self) -> FfiNodeMetadata;
    fn process(&mut self, ctx: &mut FfiProcessContext);

    fn initialize(&mut self) -> bool {
        true
    }
    fn cleanup(&mut self) {}
    fn on_param_changed(&mut self, _name: &str, _value: &FfiParamValue) {}
    fn needs_gpu(&self) -> bool {
        false
    }
}

// ─── Helper functions for building metadata ─────────────────────────────────

/// Create an input port definition (Float with default).
pub fn input_float(name: &str, desc: &str, default: f32) -> FfiPortDef {
    FfiPortDef {
        name: FfiString::from_string(name.to_string()),
        port_type: FfiPortType::Float,
        description: FfiString::from_string(desc.to_string()),
        default_float: default,
        has_default: 1,
    }
}

/// Create an input port definition (Texture, no default).
pub fn input_texture(name: &str, desc: &str) -> FfiPortDef {
    FfiPortDef {
        name: FfiString::from_string(name.to_string()),
        port_type: FfiPortType::Texture,
        description: FfiString::from_string(desc.to_string()),
        default_float: 0.0,
        has_default: 0,
    }
}

/// Create an output port definition.
pub fn output_port(name: &str, port_type: FfiPortType, desc: &str) -> FfiPortDef {
    FfiPortDef {
        name: FfiString::from_string(name.to_string()),
        port_type,
        description: FfiString::from_string(desc.to_string()),
        default_float: 0.0,
        has_default: 0,
    }
}

/// Create a FloatSlider parameter definition.
pub fn param_float(name: &str, desc: &str, min: f32, max: f32, default: f32) -> FfiParamDef {
    FfiParamDef {
        name: FfiString::from_string(name.to_string()),
        description: FfiString::from_string(desc.to_string()),
        kind: FfiParamKind::FloatSlider,
        float_min: min,
        float_max: max,
        float_default: default,
        int_min: 0,
        int_max: 0,
        int_default: 0,
        bool_default: 0,
        dropdown_options: FfiString::from_string(String::new()),
        dropdown_default: 0,
        color_default: [1.0, 1.0, 1.0, 1.0],
    }
}

/// Create an IntSlider parameter definition.
pub fn param_int(name: &str, desc: &str, min: i32, max: i32, default: i32) -> FfiParamDef {
    FfiParamDef {
        name: FfiString::from_string(name.to_string()),
        description: FfiString::from_string(desc.to_string()),
        kind: FfiParamKind::IntSlider,
        float_min: 0.0,
        float_max: 0.0,
        float_default: 0.0,
        int_min: min,
        int_max: max,
        int_default: default,
        bool_default: 0,
        dropdown_options: FfiString::from_string(String::new()),
        dropdown_default: 0,
        color_default: [1.0, 1.0, 1.0, 1.0],
    }
}

/// Create a Dropdown parameter definition.  Options are semicolon-separated.
pub fn param_dropdown(name: &str, desc: &str, options: &str, default: u32) -> FfiParamDef {
    FfiParamDef {
        name: FfiString::from_string(name.to_string()),
        description: FfiString::from_string(desc.to_string()),
        kind: FfiParamKind::Dropdown,
        float_min: 0.0,
        float_max: 0.0,
        float_default: 0.0,
        int_min: 0,
        int_max: 0,
        int_default: 0,
        bool_default: 0,
        dropdown_options: FfiString::from_string(options.to_string()),
        dropdown_default: default,
        color_default: [1.0, 1.0, 1.0, 1.0],
    }
}

// ─── FfiNodeMetadata builder ─────────────────────────────────────────────────

impl FfiNodeMetadata {
    /// Convenience builder for plugin metadata (no inputs).
    ///
    /// `type_id` must match `PluginNode::TYPE_ID`.
    /// `category` is a string: "Input", "Processing", "Render", "PostFX", "Output", "AI", "Utility".
    /// Unrecognized values default to Render.
    pub fn build(
        type_id: &str,
        display_name: &str,
        category: &str,
        description: &str,
        outputs: Vec<FfiPortDef>,
        params: Vec<FfiParamDef>,
    ) -> Self {
        Self::build_with_inputs(
            type_id,
            display_name,
            category,
            description,
            Vec::new(),
            outputs,
            params,
        )
    }

    /// Full builder with inputs, outputs, and params.
    pub fn build_with_inputs(
        type_id: &str,
        display_name: &str,
        category: &str,
        description: &str,
        inputs: Vec<FfiPortDef>,
        outputs: Vec<FfiPortDef>,
        params: Vec<FfiParamDef>,
    ) -> Self {
        let cat = match category {
            "Input" => FfiNodeCategory::Input,
            "Processing" => FfiNodeCategory::Processing,
            "PostFX" => FfiNodeCategory::PostFX,
            "Output" => FfiNodeCategory::Output,
            "AI" => FfiNodeCategory::AI,
            "Utility" => FfiNodeCategory::Utility,
            _ => FfiNodeCategory::Render,
        };
        // Leak the Vecs so pointers remain valid after this function returns.
        // The host copies the data immediately in the metadata callback.
        let inputs = inputs.into_boxed_slice();
        let outputs = outputs.into_boxed_slice();
        let params = params.into_boxed_slice();
        let (inp_ptr, inp_len) = (inputs.as_ptr(), inputs.len() as u32);
        let (out_ptr, out_len) = (outputs.as_ptr(), outputs.len() as u32);
        let (par_ptr, par_len) = (params.as_ptr(), params.len() as u32);
        std::mem::forget(inputs);
        std::mem::forget(outputs);
        std::mem::forget(params);
        Self {
            type_id: FfiString::from_string(type_id.to_string()),
            display_name: FfiString::from_string(display_name.to_string()),
            category: cat,
            description: FfiString::from_string(description.to_string()),
            inputs: inp_ptr,
            num_inputs: inp_len,
            outputs: out_ptr,
            num_outputs: out_len,
            params: par_ptr,
            num_params: par_len,
        }
    }
}

// ─── Plugin-side runtime helpers ─────────────────────────────────────────────
//
// These wrap the raw FFI callbacks in `FfiProcessContext` for ergonomic use
// from plugin process() bodies. All return reasonable defaults if the named
// port/param doesn't exist or has an unexpected type, so plugin code can stay
// simple.

/// Read a float parameter by name. Returns `default` if the param doesn't
/// exist or isn't a float-typed parameter.
pub fn read_param_float(ctx: &FfiProcessContext, name: &str) -> f32 {
    unsafe {
        let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str(name));
        v.float_val
    }
}

/// Read an integer parameter by name (FloatSlider/IntSlider/Dropdown all
/// return integer-coercible values). Returns 0 if the param doesn't exist.
pub fn read_param_int(ctx: &FfiProcessContext, name: &str) -> i32 {
    unsafe {
        let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str(name));
        if v.kind == FfiParamValueKind::Int {
            v.int_val
        } else {
            v.float_val as i32
        }
    }
}

/// Read a boolean parameter by name. Returns false if the param doesn't exist.
pub fn read_param_bool(ctx: &FfiProcessContext, name: &str) -> bool {
    unsafe {
        let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str(name));
        v.bool_val != 0
    }
}

/// Read a float input port by name. Returns 0.0 if the port isn't connected.
pub fn read_input_float(ctx: &FfiProcessContext, name: &str) -> f32 {
    unsafe {
        let v = (ctx.get_input)(ctx.host_ctx, FfiStr::from_str(name));
        v.float_val
    }
}

/// Read a boolean/trigger input port by name. Returns false if not connected.
pub fn read_input_bool(ctx: &FfiProcessContext, name: &str) -> bool {
    unsafe {
        let v = (ctx.get_input)(ctx.host_ctx, FfiStr::from_str(name));
        v.bool_val != 0
    }
}

/// Read a texture input port by name. Returns None if no texture is connected.
pub fn read_input_texture(ctx: &FfiProcessContext, name: &str) -> Option<FfiTextureHandle> {
    unsafe {
        let v = (ctx.get_input)(ctx.host_ctx, FfiStr::from_str(name));
        if v.kind == FfiPortType::Texture && v.texture.width > 0 && v.texture.height > 0 {
            Some(v.texture)
        } else {
            None
        }
    }
}

/// Read a buffer input port by name (e.g., FFT spectrum). Returns an empty
/// slice if not connected. The returned slice borrows from host memory and is
/// valid only for the duration of the current process() call.
///
/// # Safety
/// Caller must not retain the slice past the current process() call.
pub unsafe fn read_input_buffer<'a>(ctx: &'a FfiProcessContext, name: &str) -> &'a [f32] {
    let v = (ctx.get_input)(ctx.host_ctx, FfiStr::from_str(name));
    if v.kind == FfiPortType::Buffer && !v.buffer_ptr.is_null() && v.buffer_len > 0 {
        std::slice::from_raw_parts(v.buffer_ptr, v.buffer_len)
    } else {
        &[]
    }
}

// ─── Macros ─────────────────────────────────────────────────────────────────

/// Generate the FFI vtable for a `PluginNode` type.
///
/// Usage: `sineflow_node!(MyNode);`
///
/// This creates a static `FfiNodeVtable` and the necessary extern "C" functions.
#[macro_export]
macro_rules! sineflow_node {
    ($ty:ty) => {
        paste::paste! {
            // We use a module to keep the generated names out of the plugin's namespace.
            mod [<__sineflow_vtable_ $ty:lower>] {
                use super::*;
                use $crate::node::*;
                use $crate::types::*;
                use std::ffi::c_void;

                unsafe extern "C" fn create() -> *mut c_void {
                    let node = Box::new(<$ty>::new());
                    Box::into_raw(node) as *mut c_void
                }

                unsafe extern "C" fn destroy(instance: *mut c_void) {
                    if !instance.is_null() {
                        drop(Box::from_raw(instance as *mut $ty));
                    }
                }

                unsafe extern "C" fn metadata(instance: *const c_void) -> FfiNodeMetadata {
                    let node = &*(instance as *const $ty);
                    node.metadata()
                }

                unsafe extern "C" fn initialize(instance: *mut c_void) -> bool {
                    let node = &mut *(instance as *mut $ty);
                    node.initialize()
                }

                unsafe extern "C" fn process(instance: *mut c_void, ctx: *mut FfiProcessContext) {
                    let node = &mut *(instance as *mut $ty);
                    node.process(&mut *ctx);
                }

                unsafe extern "C" fn cleanup(instance: *mut c_void) {
                    let node = &mut *(instance as *mut $ty);
                    node.cleanup();
                }

                unsafe extern "C" fn on_param_changed(
                    instance: *mut c_void,
                    name: FfiStr,
                    value: *const FfiParamValue,
                ) {
                    let node = &mut *(instance as *mut $ty);
                    let name_str = name.as_str();
                    node.on_param_changed(name_str, &*value);
                }

                unsafe extern "C" fn needs_gpu(instance: *const c_void) -> bool {
                    let node = &*(instance as *const $ty);
                    node.needs_gpu()
                }

                pub static VTABLE: FfiNodeVtable = FfiNodeVtable {
                    create,
                    destroy,
                    metadata,
                    initialize,
                    process,
                    cleanup,
                    on_param_changed,
                    needs_gpu,
                };
            }
        }
    };
}

/// Generate the three DLL entry points for a complete plugin.
///
/// Usage:
/// ```ignore
/// sineflow_plugin!("My Plugin", "Author Name", "1.0.0", "Description", [NodeType1, NodeType2]);
/// ```
///
/// This exports:
/// - `sineflow_api_version() -> u32`
/// - `sineflow_plugin_info() -> FfiPluginInfo`
/// - `sineflow_register_nodes(callback)`
#[macro_export]
macro_rules! sineflow_plugin {
    ($name:expr, $author:expr, $version:expr, $desc:expr, [ $( $node:ty ),+ $(,)? ]) => {
        #[no_mangle]
        pub unsafe extern "C" fn sineflow_api_version() -> u32 {
            $crate::API_VERSION
        }

        #[no_mangle]
        pub unsafe extern "C" fn sineflow_plugin_info() -> $crate::node::FfiPluginInfo {
            $crate::node::FfiPluginInfo {
                name: $crate::types::FfiString::from_string($name.to_string()),
                author: $crate::types::FfiString::from_string($author.to_string()),
                version: $crate::types::FfiString::from_string($version.to_string()),
                description: $crate::types::FfiString::from_string($desc.to_string()),
            }
        }

        #[no_mangle]
        pub unsafe extern "C" fn sineflow_register_nodes(
            register: unsafe extern "C" fn($crate::types::FfiStr, *const $crate::node::FfiNodeVtable),
        ) {
            $(
                paste::paste! {
                    let type_id = <$node as $crate::node::PluginNode>::TYPE_ID;
                    let ffi_id = $crate::types::FfiStr::from_str(type_id);
                    register(ffi_id, &[<__sineflow_vtable_ $node:lower>]::VTABLE);
                }
            )+
        }
    };
}
