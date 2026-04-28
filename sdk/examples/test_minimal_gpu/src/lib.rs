//! Minimal GPU plugin: outputs a horizontal hue gradient via compute shader.
//!
//! Demonstrates the GPU plugin API: shader compile, texture/buffer creation,
//! compute dispatch with bindings, GPU texture output (zero-readback).
//!
//! Falls back to skip-frame when GPU is unavailable (test_minimal_cpu is the
//! CPU equivalent if you want a CPU fallback).
//!
//! Requires SineFlow API v1.2 or later.
//!
//! Build:   cargo build --release
//! Output:  target/release/test_minimal_gpu.{dll,dylib,so}
//! Install: copy to <SineFlow>/plugins/

use sineflow_api::*;

const SHADER_WGSL: &str = r#"
struct Uniforms {
    time: f32,
    hue_shift: f32,
    _pad0: f32,
    _pad1: f32,
}
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var out_tex: texture_storage_2d<rgba8unorm, write>;

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> vec3<f32> {
    let h6 = fract(h) * 6.0;
    let i  = floor(h6);
    let f  = h6 - i;
    let p  = v * (1.0 - s);
    let q  = v * (1.0 - s * f);
    let t  = v * (1.0 - s * (1.0 - f));
    var rgb = vec3<f32>(0.0);
    switch i32(i) {
        case 0:  { rgb = vec3<f32>(v, t, p); }
        case 1:  { rgb = vec3<f32>(q, v, p); }
        case 2:  { rgb = vec3<f32>(p, v, t); }
        case 3:  { rgb = vec3<f32>(p, q, v); }
        case 4:  { rgb = vec3<f32>(t, p, v); }
        default: { rgb = vec3<f32>(v, p, q); }
    }
    return rgb;
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dims = textureDimensions(out_tex);
    if (gid.x >= dims.x || gid.y >= dims.y) { return; }
    let hue = f32(gid.x) / f32(dims.x) + u.time * u.hue_shift;
    let rgb = hsv_to_rgb(fract(hue), 0.7, 0.9);
    textureStore(out_tex, vec2<i32>(i32(gid.x), i32(gid.y)), vec4<f32>(rgb, 1.0));
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
struct Uniforms {
    time: f32,
    hue_shift: f32,
    _pad0: f32,
    _pad1: f32,
}

struct GpuGradientNode {
    shader: u64,
    uniform_buf: u64,
    out_tex: u64,
    out_w: u32,
    out_h: u32,
    logged: bool,
}

impl PluginNode for GpuGradientNode {
    const TYPE_ID: &'static str = "minimal_gradient_gpu";

    fn new() -> Self {
        Self { shader: 0, uniform_buf: 0, out_tex: 0, out_w: 0, out_h: 0, logged: false }
    }

    fn metadata(&self) -> FfiNodeMetadata {
        FfiNodeMetadata::build(
            Self::TYPE_ID,
            "Gradient (minimal GPU)",
            "Render",
            "Horizontal hue gradient via compute shader — minimal GPU plugin example.",
            vec![output_port("texture", FfiPortType::Texture, "Gradient output")],
            vec![
                param_float("hue_shift", "Hue rotation (cycles per second)", 0.0, 2.0, 0.1),
                param_int("width",  "Output width",  64, 1920, 640),
                param_int("height", "Output height", 64, 1080, 480),
            ],
        )
    }

    fn needs_gpu(&self) -> bool { true }

    fn process(&mut self, ctx: &mut FfiProcessContext) {
        if ctx.gpu.is_null() {
            if !self.logged {
                eprintln!("test_minimal_gpu: no GPU context available, skipping frames");
                self.logged = true;
            }
            return;
        }
        let gpu = unsafe { &*ctx.gpu };
        let gpu_ctx = gpu.ctx;

        let w = read_param_int(ctx, "width").max(64) as u32;
        let h = read_param_int(ctx, "height").max(64) as u32;
        let hue_shift = read_param_float(ctx, "hue_shift");

        // First-frame: compile shader and allocate uniform buffer
        if self.shader == 0 {
            let bytes = SHADER_WGSL.as_bytes();
            self.shader = unsafe { gpu.compile_shader.unwrap()(gpu_ctx, bytes.as_ptr(), bytes.len()) };
            if self.shader == 0 {
                if !self.logged { eprintln!("test_minimal_gpu: shader compile failed"); self.logged = true; }
                return;
            }
            self.uniform_buf = unsafe { gpu.create_buffer.unwrap()(gpu_ctx, std::mem::size_of::<Uniforms>()) };
        }

        // Resize output texture on dimension change
        if self.out_tex == 0 || w != self.out_w || h != self.out_h {
            if self.out_tex != 0 {
                unsafe { gpu.release_texture.unwrap()(gpu_ctx, self.out_tex) };
            }
            self.out_tex = unsafe { gpu.create_texture.unwrap()(gpu_ctx, w, h, 0 /* Rgba8Unorm */) };
            self.out_w = w;
            self.out_h = h;
        }

        // Update uniforms
        let uniforms = Uniforms { time: ctx.time as f32, hue_shift, _pad0: 0.0, _pad1: 0.0 };
        let bytes = unsafe {
            std::slice::from_raw_parts(&uniforms as *const _ as *const u8, std::mem::size_of::<Uniforms>())
        };
        unsafe { gpu.write_buffer.unwrap()(gpu_ctx, self.uniform_buf, bytes.as_ptr(), bytes.len()) };

        // Dispatch compute shader
        let bufs = [self.uniform_buf];
        let texs = [self.out_tex];
        unsafe {
            gpu.dispatch_compute_bound.unwrap()(
                gpu_ctx, self.shader,
                bufs.as_ptr(), bufs.len() as u32,
                texs.as_ptr(), texs.len() as u32,
                (w + 7) / 8, (h + 7) / 8, 1,
            );
        }

        // Output GPU texture (zero readback)
        unsafe {
            (ctx.set_output_texture_gpu.unwrap())(
                ctx.host_ctx,
                FfiStr::from_str("texture"),
                self.out_tex, w, h, 0, /* Rgba8Unorm */
            );
        }

        if !self.logged {
            eprintln!("test_minimal_gpu: GPU compute path active ({}x{})", w, h);
            self.logged = true;
        }
    }
}

sineflow_node!(GpuGradientNode);
sineflow_plugin!("Minimal GPU", "SineFlow", "1.0.0", "Minimal GPU compute plugin example", [GpuGradientNode]);
