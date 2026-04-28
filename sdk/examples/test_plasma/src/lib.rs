//! Test Plugin: Plasma Generator
//!
//! CPU-based plasma effect with 4 color modes and audio reactivity.
//! Demonstrates the sineflow-api plugin SDK.

use sineflow_api::*;

struct PlasmaNode {
    width: u32,
    height: u32,
    color_mode: u32,
    speed: f32,
    scale: f32,
    complexity: f32,
    pixels: Vec<u8>,
    // GPU state (Phase 3/3b)
    gpu_shader: u64,
    gpu_uniform_buf: u64,
    gpu_pixel_buf: u64,
    gpu_tex_handle: u64,
    gpu_tex_w: u32,
    gpu_tex_h: u32,
    gpu_shader_v2: u64,
    gpu_logged: bool,
}

impl PluginNode for PlasmaNode {
    const TYPE_ID: &'static str = "plugin_plasma";

    fn new() -> Self {
        let w = 320u32;
        let h = 240u32;
        Self {
            width: w,
            height: h,
            color_mode: 0,
            speed: 1.0,
            scale: 4.0,
            complexity: 3.0,
            pixels: vec![0u8; (w * h * 4) as usize],
            gpu_shader: 0,
            gpu_uniform_buf: 0,
            gpu_pixel_buf: 0,
            gpu_tex_handle: 0,
            gpu_tex_w: 0,
            gpu_tex_h: 0,
            gpu_shader_v2: 0,
            gpu_logged: false,
        }
    }

    fn metadata(&self) -> FfiNodeMetadata {
        let inputs = vec![
            input_float("bass", "Bass energy (0..1)", 0.0),
            input_float("mid", "Mid energy (0..1)", 0.0),
            input_float("beat", "Beat trigger (0/1)", 0.0),
        ];
        let outputs = vec![
            output_port("texture", FfiPortType::Texture, "Generated plasma texture"),
        ];
        let params = vec![
            param_int("width", "Output width", 64, 1920, 320),
            param_int("height", "Output height", 64, 1080, 240),
            param_float("speed", "Animation speed", 0.1, 10.0, 1.0),
            param_float("scale", "Plasma scale", 0.5, 20.0, 4.0),
            param_float("complexity", "Number of sine layers", 1.0, 8.0, 3.0),
            param_dropdown("color_mode", "Color palette", "Rainbow;Fire;Ocean;Neon", 0),
        ];

        FfiNodeMetadata {
            type_id: FfiString::from_string("plugin_plasma".to_string()),
            display_name: FfiString::from_string("Plasma Generator".to_string()),
            category: FfiNodeCategory::Render,
            description: FfiString::from_string("CPU plasma effect with audio reactivity".to_string()),
            inputs: inputs.as_ptr(),
            num_inputs: inputs.len() as u32,
            outputs: outputs.as_ptr(),
            num_outputs: outputs.len() as u32,
            params: params.as_ptr(),
            num_params: params.len() as u32,
        }
    }

    fn process(&mut self, ctx: &mut FfiProcessContext) {
        let bass = unsafe {
            let v = (ctx.get_input)(ctx.host_ctx, FfiStr::from_str("bass"));
            v.float_val
        };
        let mid = unsafe {
            let v = (ctx.get_input)(ctx.host_ctx, FfiStr::from_str("mid"));
            v.float_val
        };
        let beat = unsafe {
            let v = (ctx.get_input)(ctx.host_ctx, FfiStr::from_str("beat"));
            v.float_val
        };

        // Read params
        let speed = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("speed"));
            v.float_val
        };
        let scale = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("scale"));
            if v.float_val > 0.0 { v.float_val } else { self.scale }
        };
        let complexity = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("complexity"));
            if v.float_val > 0.0 { v.float_val } else { self.complexity }
        };
        let color_mode = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("color_mode"));
            v.int_val as u32
        };
        let width = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("width"));
            if v.int_val > 0 { v.int_val as u32 } else { self.width }
        };
        let height = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("height"));
            if v.int_val > 0 { v.int_val as u32 } else { self.height }
        };

        // Resize buffer if needed
        let pixel_count = (width * height * 4) as usize;
        if self.pixels.len() != pixel_count {
            self.pixels.resize(pixel_count, 0);
            self.width = width;
            self.height = height;
            // Invalidate GPU buffers on resize
            self.gpu_pixel_buf = 0;
        }

        // ── GPU zero-readback path (Phase 3b, v1.2+ host) ─────────
        let gpu_v2 = unsafe {
            !ctx.gpu.is_null()
                && (*ctx.gpu).create_texture.is_some()
                && (*ctx.gpu).dispatch_compute_bound.is_some()
                && ctx.set_output_texture_gpu.is_some()
        };

        if gpu_v2 {
            if !self.gpu_logged {
                self.gpu_logged = true;
                // "test_plasma: GPU (zero-readback)"
            }

            unsafe {
                let ops = &*ctx.gpu;
                let compile = ops.compile_shader.unwrap();
                let create_buf = ops.create_buffer.unwrap();
                let write_buf = ops.write_buffer.unwrap();
                let create_tex = ops.create_texture.unwrap();
                let dispatch_bound = ops.dispatch_compute_bound.unwrap();
                let release_tex = ops.release_texture.unwrap();
                let set_gpu_out = ctx.set_output_texture_gpu.unwrap();

                // Compile texture-writing shader once
                if self.gpu_shader_v2 == 0 {
                    let wgsl = PLASMA_COMPUTE_TEX_WGSL;
                    self.gpu_shader_v2 = compile(ops.ctx, wgsl.as_ptr(), wgsl.len());
                }

                if self.gpu_shader_v2 != 0 {
                    // Create/recreate texture if size changed
                    if self.gpu_tex_handle == 0 || self.gpu_tex_w != width || self.gpu_tex_h != height {
                        if self.gpu_tex_handle != 0 {
                            release_tex(ops.ctx, self.gpu_tex_handle);
                        }
                        self.gpu_tex_handle = create_tex(ops.ctx, width, height, 0);
                        self.gpu_tex_w = width;
                        self.gpu_tex_h = height;
                    }

                    // Create uniform buffer once
                    if self.gpu_uniform_buf == 0 {
                        self.gpu_uniform_buf = create_buf(ops.ctx, 32);
                    }

                    if self.gpu_tex_handle != 0 && self.gpu_uniform_buf != 0 {
                        // Write uniforms: time, scale, complexity, color_mode, width, height
                        let uniforms: [f32; 6] = [
                            ctx.time as f32 * speed, scale, complexity,
                            color_mode as f32, width as f32, height as f32,
                        ];
                        write_buf(ops.ctx, self.gpu_uniform_buf,
                            uniforms.as_ptr() as *const u8, 24);

                        // Dispatch with explicit bindings: [uniform_buf], [out_tex]
                        let bufs = [self.gpu_uniform_buf];
                        let texs = [self.gpu_tex_handle];
                        dispatch_bound(ops.ctx, self.gpu_shader_v2,
                            bufs.as_ptr(), 1, texs.as_ptr(), 1,
                            (width + 7) / 8, (height + 7) / 8, 1);

                        // Output via GPU handle — zero readback!
                        set_gpu_out(ctx.host_ctx, FfiStr::from_str("texture"),
                            self.gpu_tex_handle, width, height, 0);
                        return;
                    }
                }
            }
        }

        // ── GPU round-trip fallback (Phase 3, v1.1 host) ─────────
        let gpu_v1 = unsafe {
            !ctx.gpu.is_null()
                && (*ctx.gpu).compile_shader.is_some()
                && (*ctx.gpu).dispatch_compute.is_some()
        };

        if gpu_v1 {
            unsafe {
                let ops = &*ctx.gpu;
                let compile = ops.compile_shader.unwrap();
                let create_buf = ops.create_buffer.unwrap();
                let write_buf = ops.write_buffer.unwrap();
                let read_buf = ops.read_buffer.unwrap();
                let dispatch = ops.dispatch_compute.unwrap();

                if self.gpu_shader == 0 {
                    let wgsl = PLASMA_COMPUTE_WGSL;
                    self.gpu_shader = compile(ops.ctx, wgsl.as_ptr(), wgsl.len());
                }

                if self.gpu_shader != 0 {
                    if self.gpu_uniform_buf == 0 {
                        self.gpu_uniform_buf = create_buf(ops.ctx, 16);
                    }
                    if self.gpu_pixel_buf == 0 {
                        self.gpu_pixel_buf = create_buf(ops.ctx, pixel_count);
                    }

                    if self.gpu_uniform_buf != 0 && self.gpu_pixel_buf != 0 {
                        let uniforms: [f32; 4] = [
                            ctx.time as f32 * speed, scale, complexity, color_mode as f32,
                        ];
                        write_buf(ops.ctx, self.gpu_uniform_buf,
                            uniforms.as_ptr() as *const u8, 16);
                        dispatch(ops.ctx, self.gpu_shader,
                            (width + 7) / 8, (height + 7) / 8, 1);
                        read_buf(ops.ctx, self.gpu_pixel_buf,
                            self.pixels.as_mut_ptr(), pixel_count);
                        (ctx.set_output_texture)(ctx.host_ctx,
                            FfiStr::from_str("texture"), 70000,
                            width, height, self.pixels.as_ptr(), self.pixels.len());
                        return;
                    }
                }
            }
        }

        // ── CPU path ─────────────────────────────────────────────────
        let t = ctx.time as f32 * speed;
        let bass_boost = 1.0 + bass * 2.0;
        let beat_flash = if beat > 0.5 { 0.3 } else { 0.0 };
        let layers = complexity as i32;

        for y in 0..height {
            for x in 0..width {
                let fx = x as f32 / width as f32 * scale;
                let fy = y as f32 / height as f32 * scale;

                let mut v = 0.0f32;
                for layer in 0..layers {
                    let phase = layer as f32 * 1.7;
                    let freq = (layer + 1) as f32 * 0.7;
                    v += (fx * freq + t * 0.7 + phase).sin();
                    v += (fy * freq + t * 0.5 + phase).cos();
                    v += ((fx + fy) * freq * 0.5 + t * 0.3 + phase).sin();
                }
                v /= layers as f32 * 3.0;
                v = v * bass_boost;
                v = (v + 1.0) * 0.5; // normalize to 0..1
                v = v.clamp(0.0, 1.0);

                let brightness = (1.0 + beat_flash + mid * 0.5).min(2.0);

                let (r, g, b) = match color_mode {
                    0 => {
                        // Rainbow
                        let h = v * 6.0;
                        let hi = h as u32 % 6;
                        let f = h - h.floor();
                        match hi {
                            0 => (1.0, f, 0.0),
                            1 => (1.0 - f, 1.0, 0.0),
                            2 => (0.0, 1.0, f),
                            3 => (0.0, 1.0 - f, 1.0),
                            4 => (f, 0.0, 1.0),
                            _ => (1.0, 0.0, 1.0 - f),
                        }
                    }
                    1 => {
                        // Fire
                        let r = (v * 3.0).min(1.0);
                        let g = ((v - 0.33) * 3.0).max(0.0).min(1.0);
                        let b = ((v - 0.66) * 3.0).max(0.0).min(1.0) * 0.3;
                        (r, g, b)
                    }
                    2 => {
                        // Ocean
                        let r = ((v - 0.5) * 2.0).max(0.0).min(1.0) * 0.3;
                        let g = ((v - 0.2) * 2.5).max(0.0).min(1.0) * 0.8;
                        let b = v;
                        (r, g, b)
                    }
                    _ => {
                        // Neon
                        let r = ((v * 2.0).sin() * 0.5 + 0.5).max(0.0);
                        let g = ((v * 3.0 + 1.0).sin() * 0.5 + 0.5).max(0.0) * 0.7;
                        let b = ((v * 4.0 + 2.0).sin() * 0.5 + 0.5).max(0.0);
                        (r, g, b)
                    }
                };

                let idx = ((y * width + x) * 4) as usize;
                self.pixels[idx]     = ((r * brightness).min(1.0) * 255.0) as u8;
                self.pixels[idx + 1] = ((g * brightness).min(1.0) * 255.0) as u8;
                self.pixels[idx + 2] = ((b * brightness).min(1.0) * 255.0) as u8;
                self.pixels[idx + 3] = 255;
            }
        }

        // Output texture
        unsafe {
            (ctx.set_output_texture)(
                ctx.host_ctx,
                FfiStr::from_str("texture"),
                70000, // texture ID for plugin_plasma
                self.width,
                self.height,
                self.pixels.as_ptr(),
                self.pixels.len(),
            );
        }
    }

    fn on_param_changed(&mut self, name: &str, value: &FfiParamValue) {
        match name {
            "width" => self.width = value.int_val.max(64) as u32,
            "height" => self.height = value.int_val.max(64) as u32,
            "speed" => self.speed = value.float_val,
            "scale" => self.scale = value.float_val,
            "complexity" => self.complexity = value.float_val,
            "color_mode" => self.color_mode = value.int_val as u32,
            _ => {}
        }
    }
}

/// Compute shader writing to a storage texture (zero-readback path, v1.2+).
/// Explicit bindings: @binding(0) = uniform buffer, @binding(1) = output texture.
const PLASMA_COMPUTE_TEX_WGSL: &str = r#"
struct Uniforms {
    time: f32, scale: f32, complexity: f32, color_mode: f32,
    width: f32, height: f32,
};

@group(0) @binding(0) var<storage, read> uniforms: Uniforms;
@group(0) @binding(1) var out_tex: texture_storage_2d<rgba8unorm, write>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) gid: vec3u) {
    let w = u32(uniforms.width);
    let h = u32(uniforms.height);
    if gid.x >= w || gid.y >= h { return; }

    let fx = f32(gid.x) / f32(w) * uniforms.scale;
    let fy = f32(gid.y) / f32(h) * uniforms.scale;
    let t = uniforms.time;
    let layers = i32(uniforms.complexity);

    var v = 0.0;
    for (var layer = 0; layer < layers; layer++) {
        let phase = f32(layer) * 1.7;
        let freq = f32(layer + 1) * 0.7;
        v += sin(fx * freq + t * 0.7 + phase);
        v += cos(fy * freq + t * 0.5 + phase);
        v += sin((fx + fy) * freq * 0.5 + t * 0.3 + phase);
    }
    v /= f32(layers) * 3.0;
    v = clamp((v + 1.0) * 0.5, 0.0, 1.0);

    let hv = v * 6.0;
    let hi = u32(hv) % 6u;
    let f = hv - floor(hv);
    var r: f32; var g: f32; var b: f32;
    switch hi {
        case 0u: { r = 1.0; g = f; b = 0.0; }
        case 1u: { r = 1.0 - f; g = 1.0; b = 0.0; }
        case 2u: { r = 0.0; g = 1.0; b = f; }
        case 3u: { r = 0.0; g = 1.0 - f; b = 1.0; }
        case 4u: { r = f; g = 0.0; b = 1.0; }
        default: { r = 1.0; g = 0.0; b = 1.0 - f; }
    }

    textureStore(out_tex, vec2i(gid.xy), vec4f(r, g, b, 1.0));
}
"#;

/// Compute shader for GPU plasma (round-trip path, v1.1 fallback).
/// Buffers auto-bound in creation order: @binding(0) = uniforms, @binding(1) = pixels.
const PLASMA_COMPUTE_WGSL: &str = r#"
struct Uniforms {
    time: f32,
    scale: f32,
    complexity: f32,
    color_mode: f32,
};

@group(0) @binding(0) var<storage, read> uniforms: Uniforms;
@group(0) @binding(1) var<storage, read_write> pixels: array<u32>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) gid: vec3u) {
    // Hard-coded max dims — actual dims inferred from buffer size
    let width = 320u;
    let height = 240u;
    if gid.x >= width || gid.y >= height { return; }

    let idx = gid.y * width + gid.x;
    let fx = f32(gid.x) / f32(width) * uniforms.scale;
    let fy = f32(gid.y) / f32(height) * uniforms.scale;
    let t = uniforms.time;
    let layers = i32(uniforms.complexity);

    var v = 0.0;
    for (var layer = 0; layer < layers; layer++) {
        let phase = f32(layer) * 1.7;
        let freq = f32(layer + 1) * 0.7;
        v += sin(fx * freq + t * 0.7 + phase);
        v += cos(fy * freq + t * 0.5 + phase);
        v += sin((fx + fy) * freq * 0.5 + t * 0.3 + phase);
    }
    v /= f32(layers) * 3.0;
    v = clamp((v + 1.0) * 0.5, 0.0, 1.0);

    // Rainbow palette (simplified)
    let h = v * 6.0;
    let hi = u32(h) % 6u;
    let f = h - floor(h);
    var r: f32; var g: f32; var b: f32;
    switch hi {
        case 0u: { r = 1.0; g = f; b = 0.0; }
        case 1u: { r = 1.0 - f; g = 1.0; b = 0.0; }
        case 2u: { r = 0.0; g = 1.0; b = f; }
        case 3u: { r = 0.0; g = 1.0 - f; b = 1.0; }
        case 4u: { r = f; g = 0.0; b = 1.0; }
        default: { r = 1.0; g = 0.0; b = 1.0 - f; }
    }

    let ri = u32(clamp(r, 0.0, 1.0) * 255.0);
    let gi = u32(clamp(g, 0.0, 1.0) * 255.0);
    let bi = u32(clamp(b, 0.0, 1.0) * 255.0);
    pixels[idx] = ri | (gi << 8u) | (bi << 16u) | (255u << 24u);
}
"#;

sineflow_node!(PlasmaNode);

sineflow_plugin!(
    "Test Plasma",
    "SineFlow",
    "1.0.0",
    "CPU plasma generator with 4 color modes and audio reactivity",
    [PlasmaNode]
);
