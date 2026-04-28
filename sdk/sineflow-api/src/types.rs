//! FFI-safe primitive types for crossing the DLL boundary.
//!
//! All types here are `#[repr(C)]` so they have a guaranteed layout.

use std::ffi::c_void;

// ─── FFI Strings ────────────────────────────────────────────────────────────

/// Borrowed string slice across FFI (like `&str`).
/// Valid only for the duration of the call — do NOT store.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct FfiStr {
    pub ptr: *const u8,
    pub len: usize,
}

unsafe impl Send for FfiStr {}
unsafe impl Sync for FfiStr {}

impl FfiStr {
    /// Create from a Rust `&str`. The caller must ensure `s` outlives this `FfiStr`.
    ///
    /// Note: the name `from_str` matches `std::str::FromStr::from_str` superficially
    /// but cannot implement that trait — `FfiStr` is a non-owning borrow view, while
    /// `FromStr::from_str` requires returning an owned/copyable type via `Result`.
    /// The inherent method here is infallible and lifetime-bound to the caller's
    /// `&str`. Renaming would break public SDK call sites; the lint allowance is
    /// the canonical fix for this FFI-builder pattern.
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        Self {
            ptr: s.as_ptr(),
            len: s.len(),
        }
    }

    pub fn empty() -> Self {
        Self {
            ptr: std::ptr::null(),
            len: 0,
        }
    }

    /// Convert back to `&str`.
    ///
    /// # Safety
    /// The pointer must still be valid and the bytes must be valid UTF-8.
    pub unsafe fn as_str(&self) -> &str {
        if self.ptr.is_null() || self.len == 0 {
            return "";
        }
        let bytes = std::slice::from_raw_parts(self.ptr, self.len);
        std::str::from_utf8_unchecked(bytes)
    }
}

/// Owned string that can be passed across FFI (like `String`).
/// The allocator that created it must also free it.
#[repr(C)]
pub struct FfiString {
    pub ptr: *mut u8,
    pub len: usize,
    pub cap: usize,
}

unsafe impl Send for FfiString {}
unsafe impl Sync for FfiString {}

impl FfiString {
    /// Take ownership of a Rust `String` into an FFI-safe representation.
    pub fn from_string(s: String) -> Self {
        let mut s = std::mem::ManuallyDrop::new(s.into_bytes());
        Self {
            ptr: s.as_mut_ptr(),
            len: s.len(),
            cap: s.capacity(),
        }
    }

    /// Reconstruct a Rust `String` from this FFI string.
    ///
    /// # Safety
    /// Must only be called once.  After this call the `FfiString` is consumed.
    pub unsafe fn to_string(&self) -> String {
        if self.ptr.is_null() || self.len == 0 {
            return String::new();
        }
        let bytes = std::slice::from_raw_parts(self.ptr, self.len);
        String::from_utf8_lossy(bytes).into_owned()
    }

    /// Free the owned allocation.
    ///
    /// # Safety
    /// Must only be called by the same allocator that created it.
    pub unsafe fn free(self) {
        if !self.ptr.is_null() && self.cap > 0 {
            drop(Vec::from_raw_parts(self.ptr, self.len, self.cap));
        }
    }
}

// ─── FFI Slices ─────────────────────────────────────────────────────────────

/// Read-only slice across FFI (like `&[T]`).
#[repr(C)]
pub struct FfiSlice<T> {
    pub ptr: *const T,
    pub len: usize,
}

impl<T> FfiSlice<T> {
    pub fn from_slice(s: &[T]) -> Self {
        Self {
            ptr: s.as_ptr(),
            len: s.len(),
        }
    }

    pub fn empty() -> Self {
        Self {
            ptr: std::ptr::null(),
            len: 0,
        }
    }

    /// # Safety
    /// Pointer must be valid for `len` elements.
    pub unsafe fn as_slice(&self) -> &[T] {
        if self.ptr.is_null() || self.len == 0 {
            return &[];
        }
        std::slice::from_raw_parts(self.ptr, self.len)
    }
}

/// Mutable slice across FFI (like `&mut [T]`).
#[repr(C)]
pub struct FfiSliceMut<T> {
    pub ptr: *mut T,
    pub len: usize,
}

impl<T> FfiSliceMut<T> {
    pub fn from_slice(s: &mut [T]) -> Self {
        Self {
            ptr: s.as_mut_ptr(),
            len: s.len(),
        }
    }

    /// # Safety
    /// Pointer must be valid for `len` elements. The host that constructed this
    /// `FfiSliceMut` vouches for unique mutable access for its lifetime.
    pub unsafe fn as_slice_mut(&mut self) -> &mut [T] {
        if self.ptr.is_null() || self.len == 0 {
            return &mut [];
        }
        std::slice::from_raw_parts_mut(self.ptr, self.len)
    }
}

// ─── Port types ─────────────────────────────────────────────────────────────

/// FFI-safe port type enum.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FfiPortType {
    Float = 0,
    Vec2 = 1,
    Vec3 = 2,
    Vec4 = 3,
    Trigger = 4,
    Buffer = 5,
    Texture = 6,
    Table = 7,
    PointCloud = 8,
    Any = 9,
}

/// FFI-safe node category enum.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FfiNodeCategory {
    Input = 0,
    Processing = 1,
    Render = 2,
    PostFX = 3,
    Output = 4,
    AI = 5,
    Utility = 6,
}

// ─── Param types ────────────────────────────────────────────────────────────

/// FFI-safe parameter type discriminant.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FfiParamKind {
    FloatSlider = 0,
    IntSlider = 1,
    Toggle = 2,
    TextInput = 3,
    CodeEditor = 4,
    Dropdown = 5,
    ColorPicker = 6,
}

/// FFI-safe parameter value (tagged union).
#[repr(C)]
#[derive(Copy, Clone)]
pub struct FfiParamValue {
    pub kind: FfiParamValueKind,
    pub float_val: f32,
    pub int_val: i32,
    pub bool_val: u8, // 0 or 1
    pub color_val: [f32; 4],
}

#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FfiParamValueKind {
    Float = 0,
    Int = 1,
    Bool = 2,
    String = 3,
    Color = 4,
}

impl FfiParamValue {
    pub fn from_float(v: f32) -> Self {
        Self {
            kind: FfiParamValueKind::Float,
            float_val: v,
            int_val: 0,
            bool_val: 0,
            color_val: [0.0; 4],
        }
    }

    pub fn from_int(v: i32) -> Self {
        Self {
            kind: FfiParamValueKind::Int,
            float_val: 0.0,
            int_val: v,
            bool_val: 0,
            color_val: [0.0; 4],
        }
    }

    pub fn from_bool(v: bool) -> Self {
        Self {
            kind: FfiParamValueKind::Bool,
            float_val: 0.0,
            int_val: 0,
            bool_val: if v { 1 } else { 0 },
            color_val: [0.0; 4],
        }
    }

    pub fn from_color(c: [f32; 4]) -> Self {
        Self {
            kind: FfiParamValueKind::Color,
            float_val: 0.0,
            int_val: 0,
            bool_val: 0,
            color_val: c,
        }
    }
}

// ─── Texture handle ─────────────────────────────────────────────────────────

/// FFI-safe texture handle — carries CPU pixel data for Phase 1+2,
/// GPU handle for Phase 3b zero-readback path.
///
/// **Growth-only rule**: new fields may only be appended at the end.
/// Never reorder, never remove. Plugins built against v1.N see v1.M (M>N)
/// structs correctly because the layout prefix is stable.
#[repr(C)]
pub struct FfiTextureHandle {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    /// Format: 0=Rgba8, 1=Rgba16Float, 2=Rgba32Float, 3=R32Float
    pub format: u32,
    /// Pointer to RGBA pixel data (may be null).
    pub pixels: *const u8,
    /// Length of pixel data in bytes.
    pub pixels_len: usize,
    /// GPU texture handle from `GpuOps::create_texture`. 0 = no GPU handle (use pixel path).
    /// Available in Phase 3b (API v1.2.0+).
    pub gpu_handle: u64,
}

/// FFI-safe port value (tagged union).
#[repr(C)]
pub struct FfiPortValue {
    pub kind: FfiPortType,
    pub float_val: f32,
    pub vec2_val: [f32; 2],
    pub vec3_val: [f32; 3],
    pub vec4_val: [f32; 4],
    pub bool_val: u8,
    /// For Buffer: pointer to float data.
    pub buffer_ptr: *const f32,
    pub buffer_len: usize,
    /// For Texture: inline handle.
    pub texture: FfiTextureHandle,
    /// Opaque host-side data for complex types (PointCloud, Table).
    pub opaque: *const c_void,
}

impl Default for FfiPortValue {
    fn default() -> Self {
        Self {
            kind: FfiPortType::Float,
            float_val: 0.0,
            vec2_val: [0.0; 2],
            vec3_val: [0.0; 3],
            vec4_val: [0.0; 4],
            bool_val: 0,
            buffer_ptr: std::ptr::null(),
            buffer_len: 0,
            texture: FfiTextureHandle {
                id: 0,
                width: 0,
                height: 0,
                format: 0,
                pixels: std::ptr::null(),
                pixels_len: 0,
                gpu_handle: 0,
            },
            opaque: std::ptr::null(),
        }
    }
}
