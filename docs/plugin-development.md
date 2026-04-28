# Plugin Development Guide

## TL;DR

SineFlow plugins are Rust dynamic libraries (`.dll` / `.dylib` / `.so`) that implement one or
more **nodes**. Each node gets a box in the node graph, processes one frame per tick, reads
inputs and parameters, and writes outputs. Plugins can render CPU pixel buffers, dispatch GPU
compute shaders, or both.

The plugin SDK is the `sineflow-api` crate (~800 lines). It defines the FFI contract between
your plugin and the SineFlow host. You implement a trait, run a macro, build with
`cargo build --release`, and drop the resulting library into `plugins/`. That's it.

Start with the [Quickstart](#1-quickstart) below, or jump straight to the
[`test_minimal_cpu`](../sdk/examples/test_minimal_cpu/src/lib.rs) source.

---

## 1. Quickstart

### Copy the template

```bash
cp -r sdk/examples/test_minimal_cpu my_plugin
cd my_plugin
```

Edit `Cargo.toml`: change `name`, update the `sineflow-api` path if needed.

### Build

```bash
cargo build --release
```

The output is in `target/release/`:
- **Windows**: `my_plugin.dll`
- **macOS**: `libmy_plugin.dylib`
- **Linux**: `libmy_plugin.so`

### Install

Copy the library to SineFlow's `plugins/` directory (next to the `sineflow-vis` binary).
Restart SineFlow, or use **Settings > Plugins > Rescan**.

Your node appears in the Add Node palette under its declared category.

### The code (~55 lines)

```rust
use sineflow_api::*;
use std::sync::atomic::{AtomicU64, Ordering};

static TEX_ID: AtomicU64 = AtomicU64::new(0x7000_0000_0000_0000);

struct GradientNode {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl PluginNode for GradientNode {
    const TYPE_ID: &'static str = "minimal_gradient";

    fn new() -> Self {
        Self { width: 320, height: 240, pixels: vec![0u8; 320 * 240 * 4] }
    }

    fn metadata(&self) -> FfiNodeMetadata {
        FfiNodeMetadata::build(
            Self::TYPE_ID,
            "Gradient (minimal CPU)",
            "Render",
            "Horizontal hue gradient — minimal plugin example.",
            vec![output_port("texture", FfiPortType::Texture, "Gradient output")],
            vec![
                param_float("hue_shift", "Hue shift speed", 0.0, 2.0, 0.1),
                param_int("width", "Output width", 64, 1920, 320),
                param_int("height", "Output height", 64, 1080, 240),
            ],
        )
    }

    fn process(&mut self, ctx: &mut FfiProcessContext) {
        let w = read_param_int(ctx, "width").max(64) as u32;
        let h = read_param_int(ctx, "height").max(64) as u32;
        let hue_shift = read_param_float(ctx, "hue_shift");
        let t = ctx.time as f32;

        if w != self.width || h != self.height {
            self.width = w; self.height = h;
            self.pixels.resize((w * h * 4) as usize, 0);
        }

        for y in 0..h {
            for x in 0..w {
                let hue = (x as f32 / w as f32 + t * hue_shift).fract();
                let (r, g, b) = hsv_to_rgb(hue, 0.7, 0.9);
                let i = ((y * w + x) * 4) as usize;
                self.pixels[i] = r;
                self.pixels[i+1] = g;
                self.pixels[i+2] = b;
                self.pixels[i+3] = 255;
            }
        }

        let id = TEX_ID.fetch_add(1, Ordering::Relaxed);
        unsafe {
            (ctx.set_output_texture)(
                ctx.host_ctx, FfiStr::from_str("texture"),
                id, w, h, self.pixels.as_ptr(), self.pixels.len(),
            );
        }
    }
}

sineflow_node!(GradientNode);
sineflow_plugin!("My Plugin", "Author", "1.0.0", "Description", [GradientNode]);
```

---

## 2. The PluginNode Trait

Every node type implements `PluginNode`:

```rust
pub trait PluginNode: Sized {
    const TYPE_ID: &'static str;
    fn new() -> Self;
    fn metadata(&self) -> FfiNodeMetadata;
    fn process(&mut self, ctx: &mut FfiProcessContext);
    fn initialize(&mut self) -> bool { true }
    fn cleanup(&mut self) {}
    fn on_param_changed(&mut self, _name: &str, _value: &FfiParamValue) {}
    fn needs_gpu(&self) -> bool { false }
}
```

### `TYPE_ID`
A unique string identifying this node type across all plugins. Convention:
`<plugin_name>_<node_kind>`, e.g. `"myplug_plasma"`. Must not collide with built-in
node type IDs or other plugins.

### `new()`
Constructor. Receives no arguments. Initialize all fields to safe defaults. Called once
when the host instantiates your node (user drags it from the palette).

### `metadata()`
Returns the node's display name, category, description, list of input/output ports, and
list of parameters. Called once after construction. The host copies the data immediately.

Use `FfiNodeMetadata::build(type_id, name, category, description, outputs, params)` for
convenience, or `FfiNodeMetadata::build_with_inputs(...)` if your node has inputs too.

### `process(ctx)`
Called every frame. This is your main entry point. Read inputs and params via the helpers
(`read_param_float`, `read_input_texture`, etc.), do your work, write outputs.

### `initialize()`
Optional. Called once before the first `process()`. Return `false` to abort loading (the
host will log an error and skip this node).

### `cleanup()`
Optional. Called when the node is removed from the graph. Release GPU resources here.

### `on_param_changed(name, value)`
Optional. Called when the user changes a parameter in the inspector. Useful for reacting
to parameter changes without polling in `process()`.

### `needs_gpu()`
Return `true` if your plugin requires GPU access. SineFlow will skip construction on
CPU-only hosts and show a "requires GPU" placeholder in the palette.

---

## 3. Defining Ports

Ports are typed I/O slots that connect nodes together.

### Port types

| Type | Rust enum | Description |
|------|-----------|-------------|
| Float | `FfiPortType::Float` | Single f32 value |
| Vec2/Vec3/Vec4 | `FfiPortType::Vec2` etc. | Float vectors |
| Trigger | `FfiPortType::Trigger` | Boolean pulse (beat, gate) |
| Buffer | `FfiPortType::Buffer` | Float array (FFT spectrum, waveform) |
| Texture | `FfiPortType::Texture` | RGBA image (CPU pixels or GPU handle) |
| PointCloud | `FfiPortType::PointCloud` | 3D point data |

### Helper functions

```rust
// Input port (float with default)
input_float("bass", "Bass energy 0..1", 0.0)

// Input port (texture, no default)
input_texture("source", "Input image")

// Output port (any type)
output_port("texture", FfiPortType::Texture, "Generated image")
output_port("brightness", FfiPortType::Float, "Average brightness")
```

### Example metadata with inputs

```rust
fn metadata(&self) -> FfiNodeMetadata {
    FfiNodeMetadata::build_with_inputs(
        Self::TYPE_ID,
        "My Effect",
        "PostFX",
        "Applies an effect to the input texture.",
        vec![input_texture("source", "Input image")],
        vec![output_port("texture", FfiPortType::Texture, "Processed image")],
        vec![param_float("intensity", "Effect strength", 0.0, 1.0, 0.5)],
    )
}
```

---

## 4. Defining Parameters

Parameters are user-controlled values shown as sliders, toggles, and dropdowns in the
inspector panel.

### Parameter types

| Type | Builder | Inspector widget |
|------|---------|------------------|
| FloatSlider | `param_float(name, desc, min, max, default)` | Horizontal slider |
| IntSlider | `param_int(name, desc, min, max, default)` | Integer slider |
| Dropdown | `param_dropdown(name, desc, "A;B;C", default_idx)` | Dropdown menu |

Toggle and ColorPicker param kinds exist in the SDK (`FfiParamKind::Toggle`,
`FfiParamKind::ColorPicker`) but don't have convenience builders yet. You can construct
`FfiParamDef` manually for those — see `sineflow-api/src/node.rs` for the struct fields.

### Example

```rust
vec![
    param_float("speed", "Animation speed", 0.1, 10.0, 1.0),
    param_float("intensity", "Effect strength", 0.0, 1.0, 0.5),
    param_int("width", "Output width", 64, 1920, 640),
    param_int("height", "Output height", 64, 1080, 480),
    param_dropdown("mode", "Blend mode", "Normal;Add;Multiply;Screen", 0),
]
```

---

## 5. The process() Function

`process()` is called every frame with a mutable `FfiProcessContext`.

### Reading parameters

```rust
let speed = read_param_float(ctx, "speed");    // f32, defaults to 0.0
let width = read_param_int(ctx, "width");      // i32, defaults to 0
let enabled = read_param_bool(ctx, "enabled"); // bool, defaults to false
```

These helpers wrap the raw FFI `(ctx.get_param)(...)` call. They return sensible defaults
if the parameter doesn't exist.

### Reading inputs

```rust
let bass = read_input_float(ctx, "bass");       // f32
let beat = read_input_bool(ctx, "beat");         // bool (trigger)

// Texture input (returns None if not connected)
if let Some(tex) = read_input_texture(ctx, "source") {
    // tex.width, tex.height, tex.pixels, tex.gpu_handle
}

// Buffer input (e.g. FFT spectrum) — unsafe because of raw pointer lifetime
let spectrum = unsafe { read_input_buffer(ctx, "spectrum") }; // &[f32]
```

### Writing outputs

```rust
// Scalar output
unsafe {
    (ctx.set_output)(ctx.host_ctx, FfiStr::from_str("brightness"),
        FfiPortValue { kind: FfiPortType::Float, float_val: 0.75, ..Default::default() });
}

// CPU texture output (RGBA pixels)
unsafe {
    (ctx.set_output_texture)(
        ctx.host_ctx, FfiStr::from_str("texture"),
        texture_id,   // unique u64 per frame
        width, height,
        pixels.as_ptr(), pixels.len(),
    );
}

// GPU texture output (zero-readback, v1.2+)
unsafe {
    (ctx.set_output_texture_gpu.unwrap())(
        ctx.host_ctx, FfiStr::from_str("texture"),
        gpu_tex_handle, width, height,
        0, // format: 0=Rgba8Unorm
    );
}
```

### Frame timing

| Field | Type | Description |
|-------|------|-------------|
| `ctx.frame` | `u64` | Monotonic frame counter |
| `ctx.time` | `f64` | Seconds since engine start |
| `ctx.dt` | `f64` | Seconds since last frame |
| `ctx.fps` | `f64` | Current frames per second |
| `ctx.sample_rate` | `u32` | Audio sample rate (44100, 48000, etc.) |

---

## 6. CPU Path (No GPU Required)

The simplest plugin shape. No GPU needed — works everywhere.

1. Allocate a `Vec<u8>` pixel buffer in your struct.
2. Fill it pixel-by-pixel in `process()`.
3. Call `set_output_texture` with the pixel data.
4. Cache the buffer — only resize when dimensions change.

### Texture IDs

Each call to `set_output_texture` needs a unique `id: u64`. Use a static atomic counter
starting at a high value to avoid collisions with the host:

```rust
static TEX_ID: AtomicU64 = AtomicU64::new(0x7000_0000_0000_0000);
let id = TEX_ID.fetch_add(1, Ordering::Relaxed);
```

### When to use CPU

- Small textures (< 512x512)
- Irregular access patterns (not per-pixel parallel)
- Complex per-pixel logic that's awkward in WGSL
- Getting something working quickly before optimizing with GPU

See [`test_minimal_cpu`](../sdk/examples/test_minimal_cpu/src/lib.rs) for a complete example.

---

## 7. GPU Path (Compute Shaders)

For high-resolution or per-pixel-parallel work. Requires SineFlow API v1.2+.

### Overview

1. Check `ctx.gpu.is_null()` — fall back to CPU if no GPU.
2. Compile a WGSL compute shader (once, cache the handle).
3. Create an output texture (cache, recreate on size change).
4. Create a uniform buffer for per-frame data.
5. Write uniforms, dispatch the shader, output the GPU texture.

### Step by step

```rust
fn process(&mut self, ctx: &mut FfiProcessContext) {
    if ctx.gpu.is_null() { return; } // no GPU — skip or CPU fallback
    let gpu = unsafe { &*ctx.gpu };
    let gpu_ctx = gpu.ctx;

    // 1. Compile shader (first frame only)
    if self.shader == 0 {
        let wgsl = SHADER_WGSL.as_bytes();
        self.shader = unsafe {
            gpu.compile_shader.unwrap()(gpu_ctx, wgsl.as_ptr(), wgsl.len())
        };
    }

    // 2. Create/resize output texture
    if self.out_tex == 0 || size_changed {
        if self.out_tex != 0 {
            unsafe { gpu.release_texture.unwrap()(gpu_ctx, self.out_tex) };
        }
        self.out_tex = unsafe {
            gpu.create_texture.unwrap()(gpu_ctx, w, h, 0 /* Rgba8Unorm */)
        };
    }

    // 3. Write uniform buffer
    unsafe {
        gpu.write_buffer.unwrap()(gpu_ctx, self.ubuf, data.as_ptr(), data.len())
    };

    // 4. Dispatch compute
    let bufs = [self.ubuf];
    let texs = [self.out_tex];
    unsafe {
        gpu.dispatch_compute_bound.unwrap()(
            gpu_ctx, self.shader,
            bufs.as_ptr(), bufs.len() as u32,
            texs.as_ptr(), texs.len() as u32,
            (w + 7) / 8, (h + 7) / 8, 1,
        );
    }

    // 5. Output GPU texture (zero readback)
    unsafe {
        (ctx.set_output_texture_gpu.unwrap())(
            ctx.host_ctx, FfiStr::from_str("texture"),
            self.out_tex, w, h, 0,
        );
    }
}
```

### WGSL shader structure

```wgsl
struct Uniforms {
    time: f32,
    param_a: f32,
    _pad0: f32,
    _pad1: f32,
}
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var out_tex: texture_storage_2d<rgba8unorm, write>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dims = textureDimensions(out_tex);
    if (gid.x >= dims.x || gid.y >= dims.y) { return; }
    // ... compute pixel color ...
    textureStore(out_tex, vec2<i32>(i32(gid.x), i32(gid.y)), color);
}
```

### Bind group layout

Bindings are assigned in order: buffers first, then textures.

| Array position | WGSL binding |
|---------------|-------------|
| `buffers[0]` | `@binding(0)` |
| `buffers[1]` | `@binding(1)` |
| `textures[0]` | `@binding(buffer_count)` |
| `textures[1]` | `@binding(buffer_count + 1)` |

### Texture format codes

| Code | Format |
|------|--------|
| 0 | Rgba8Unorm |
| 1 | Rgba16Float |
| 2 | Rgba32Float |
| 3 | R32Float |

See [`test_minimal_gpu`](../sdk/examples/test_minimal_gpu/src/lib.rs) for a complete example.

---

## 8. Reading Texture Inputs

When your node receives a texture from upstream:

```rust
if let Some(tex) = read_input_texture(ctx, "source") {
    // tex.width, tex.height — dimensions
    // tex.format — 0=Rgba8Unorm, etc.
    // tex.gpu_handle — nonzero if upstream produced a GPU texture
    // tex.pixels — CPU pixel data pointer (may be null if GPU-only)
    // tex.pixels_len — byte length of CPU pixel data
}
```

### GPU handle path (zero readback)

If `tex.gpu_handle != 0`, you can bind it directly in `dispatch_compute_bound` as a
texture binding. This avoids any GPU-to-CPU readback — best performance.

### CPU pixel path

If `tex.gpu_handle == 0`, the upstream node provided CPU pixels in `tex.pixels` and
`tex.pixels_len`. Read them directly for CPU processing.

### Rules

- **Do NOT cache input texture handles across frames.** The same upstream node may produce
  different handles each frame.
- **Do NOT call `release_texture` on input handles.** They are host-borrowed, not yours.
- **Check the format.** If your shader expects `rgba8unorm` and `tex.format != 0`, you may
  need a format conversion or skip the frame.

---

## 9. Three-Path Pattern

The recommended structure for plugins that work everywhere:

```rust
fn process(&mut self, ctx: &mut FfiProcessContext) {
    if !ctx.gpu.is_null() && ctx.set_output_texture_gpu.is_some() {
        // Path 1: Full GPU (best performance)
        // Check if input also has gpu_handle for zero-readback chain
        self.process_gpu(ctx);
    } else if !ctx.gpu.is_null() {
        // Path 2: GPU compute with CPU input/output (some readback)
        self.process_gpu_cpu(ctx);
    } else {
        // Path 3: Pure CPU (always works)
        self.process_cpu(ctx);
    }
}
```

The `test_plasma` example implements all three paths. Log once on startup which path is
active so users can diagnose performance.

---

## 10. Lifecycle and State

- Your plugin instance lives for the lifetime of the node in the graph.
- State persists across frames inside `&mut self`.
- When the user removes the node, `cleanup()` is called, then the instance is dropped.
- When the host restarts or the DLL is unloaded, all instances are dropped first.
- GPU resources you allocated via `create_texture` / `create_buffer` are yours — release
  them in `cleanup()` via `release_texture` / `release_buffer`.
- Input texture handles from the host are **borrowed** — do not release them.

---

## 11. API Versioning

The SDK uses semver: currently **v1.2.0**.

| Rule | Example |
|------|---------|
| Major must match exactly | Plugin 1.x.x loads on host 1.y.y |
| Plugin minor must be <= host minor | Plugin 1.0.0 loads on host 1.2.0 |
| Newer plugin on older host is rejected | Plugin 1.2.0 does NOT load on host 1.0.0 |

Always build against the **lowest** minor version whose features you actually use.
If you only use CPU textures, build against v1.0. If you use GPU compute, you need v1.2.

Check `sineflow-api/src/version.rs` for current values.

---

## 12. Common Pitfalls

### Panicking across FFI
Never panic in `process()`. The host wraps your calls in `catch_unwind` as a safety net,
but panicking across FFI is undefined behavior in the general case. Catch errors, log them
with `eprintln!`, and fall back gracefully.

### Caching input texture handles
Don't. Different frame, different handle. Read inputs fresh each `process()` call.

### Global state across instances
Each node instance is its own struct. If you need shared state across instances (rare),
use `Arc<Mutex<...>>`. Prefer per-instance state.

### Compute shader bounds check
Always check bounds in your shader:
```wgsl
if (gid.x >= dims.x || gid.y >= dims.y) { return; }
```
Dispatch with `((w+7)/8, (h+7)/8, 1)` overshoots to fill the last workgroup.

### Wrong workgroup size
`@workgroup_size(8, 8, 1)` is the standard for 2D image kernels.

### Allocating textures every frame
Cache GPU resources in your struct. Only recreate on size change. Call `release_texture`
before reallocating.

### Read/write hazards
Writing to a buffer or texture that's also bound for read in the same dispatch is
undefined behavior. Use separate resources.

### Missing `default:` in WGSL switch
WGSL requires a `default:` arm. The shader compiler will reject it without one.

### Uniform alignment
WGSL requires 16-byte alignment for uniform struct members. Pad with `_pad: f32` fields.
For example, a struct with `time: f32, speed: f32` needs two padding fields to reach 16 bytes.

---

## 13. Building & Distributing

### Build

```bash
cargo build --release
```

Output: `target/release/<crate_name>.{dll,dylib,so}`

Cross-compilation is possible but building natively per platform is simpler.

### Distribute

Ship the single dynamic library file. Users drop it into `<SineFlow>/plugins/`.

### License

Your choice. The SDK is Apache-2.0, so you can license your plugin however you want,
including commercial/proprietary.

### Discovery

If you publish on GitHub, tag your repository with `sineflow-plugin` so others can find it.

---

## 14. Reference

### Working examples

| Example | Path | Demonstrates |
|---------|------|-------------|
| `test_minimal_cpu` | `sdk/examples/test_minimal_cpu/` | Simplest CPU plugin (~55 lines) |
| `test_minimal_gpu` | `sdk/examples/test_minimal_gpu/` | Simplest GPU compute plugin (~110 lines) |
| `test_plasma` | `sdk/examples/test_plasma/` | CPU + GPU + zero-readback, audio reactivity |
| `test_distort` | `sdk/examples/test_distort/` | Texture input, GPU compute |
| `test_truchet` | `sdk/examples/test_truchet/` | CPU rendering, parameter surface |
| `test_posterize` | `sdk/examples/test_posterize/` | GPU compute on texture I/O |

### SDK source

The full SDK is ~800 lines across four files. Reading it is the best reference:
- `sineflow-api/src/lib.rs` — re-exports
- `sineflow-api/src/types.rs` — FFI-safe types (`FfiStr`, `FfiPortValue`, `FfiTextureHandle`, etc.)
- `sineflow-api/src/node.rs` — `PluginNode` trait, metadata builders, runtime helpers, macros
- `sineflow-api/src/gpu.rs` — `GpuOps` vtable for compute shaders
- `sineflow-api/src/version.rs` — API version constants

### Getting help

- [Plugin questions](https://github.com/ArtifactOwl/SineFlow-app/issues/new?template=plugin_question.md) on GitHub
- [Discussions](https://github.com/ArtifactOwl/SineFlow-app/discussions) for open-ended design questions
