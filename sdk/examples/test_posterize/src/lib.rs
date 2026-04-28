//! Plugin port of the internal `postfx_posterize` node.
//!
//! Reduce to N color levels, threshold, or ordered dither.
//! GPU compute path using `dispatch_compute_bound` with storage textures.
//! Exercises the full zero-readback input+output plugin chain from CC_P15_181+174.
//!
//! Compute shader uses `textureLoad` (not `textureSample`) — functionally identical
//! for posterize since it's a 1:1 pixel transform with no sub-pixel sampling.

use sineflow_api::*;

struct PosterizeNode {
    gpu_shader: u64,
    gpu_uniform_buf: u64,
    gpu_out_tex: u64,
    out_w: u32,
    out_h: u32,
    gpu_logged: bool,
}

impl PluginNode for PosterizeNode {
    const TYPE_ID: &'static str = "plugin_posterize";

    fn new() -> Self {
        Self {
            gpu_shader: 0,
            gpu_uniform_buf: 0,
            gpu_out_tex: 0,
            out_w: 0,
            out_h: 0,
            gpu_logged: false,
        }
    }

    fn metadata(&self) -> FfiNodeMetadata {
        let inputs = vec![
            input_texture("texture", "Source texture to posterize"),
        ];
        let outputs = vec![
            output_port("texture", FfiPortType::Texture, "Posterized output"),
        ];
        let params = vec![
            param_int("levels", "Number of color levels", 2, 32, 4),
            param_dropdown("mode", "Quantization mode", "Posterize;Threshold;Dither", 0),
            param_float("threshold", "Threshold level (threshold mode)", 0.0, 1.0, 0.5),
        ];

        FfiNodeMetadata {
            type_id: FfiString::from_string("plugin_posterize".to_string()),
            display_name: FfiString::from_string("Posterize (plugin)".to_string()),
            category: FfiNodeCategory::PostFX,
            description: FfiString::from_string(
                "Reduce to N color levels (plugin port, GPU compute)".to_string()
            ),
            inputs: inputs.as_ptr(),
            num_inputs: inputs.len() as u32,
            outputs: outputs.as_ptr(),
            num_outputs: outputs.len() as u32,
            params: params.as_ptr(),
            num_params: params.len() as u32,
        }
    }

    fn process(&mut self, ctx: &mut FfiProcessContext) {
        // Read input texture
        let tex_val = unsafe {
            (ctx.get_input)(ctx.host_ctx, FfiStr::from_str("texture"))
        };

        if tex_val.kind != FfiPortType::Texture
            || tex_val.texture.width == 0
            || tex_val.texture.height == 0
        {
            return;
        }

        let w = tex_val.texture.width;
        let h = tex_val.texture.height;
        let in_gpu_handle = tex_val.texture.gpu_handle;
        let in_format = tex_val.texture.format;

        // Read params
        let levels = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("levels"));
            (v.int_val as f32).clamp(2.0, 32.0)
        };
        let mode = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("mode"));
            v.int_val as f32
        };
        let threshold = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("threshold"));
            if v.float_val >= 0.0 { v.float_val } else { 0.5 }
        };

        // ── GPU compute path (zero-readback) ────────────────────────
        let gpu_ok = unsafe {
            !ctx.gpu.is_null()
                && (*ctx.gpu).compile_shader.is_some()
                && (*ctx.gpu).create_buffer.is_some()
                && (*ctx.gpu).write_buffer.is_some()
                && (*ctx.gpu).create_texture.is_some()
                && (*ctx.gpu).dispatch_compute_bound.is_some()
                && ctx.set_output_texture_gpu.is_some()
        };

        if gpu_ok && in_gpu_handle != 0 && in_format == 0 {
            if !self.gpu_logged {
                self.gpu_logged = true;
                // "plugin_posterize: GPU compute path (zero-readback)"
            }

            unsafe {
                let ops = &*ctx.gpu;
                let compile = ops.compile_shader.unwrap();
                let create_buf = ops.create_buffer.unwrap();
                let write_buf = ops.write_buffer.unwrap();
                let create_tex = ops.create_texture.unwrap();
                let release_tex = ops.release_texture.unwrap();
                let dispatch_bound = ops.dispatch_compute_bound.unwrap();
                let set_gpu_out = ctx.set_output_texture_gpu.unwrap();

                // Compile shader once
                if self.gpu_shader == 0 {
                    let wgsl = POSTERIZE_COMPUTE_WGSL;
                    self.gpu_shader = compile(ops.ctx, wgsl.as_ptr(), wgsl.len());
                }

                if self.gpu_shader != 0 {
                    // Create uniform buffer once
                    if self.gpu_uniform_buf == 0 {
                        self.gpu_uniform_buf = create_buf(ops.ctx, 16);
                    }

                    // Create/resize output texture
                    if self.gpu_out_tex == 0 || self.out_w != w || self.out_h != h {
                        if self.gpu_out_tex != 0 {
                            release_tex(ops.ctx, self.gpu_out_tex);
                        }
                        self.gpu_out_tex = create_tex(ops.ctx, w, h, 0); // Rgba8Unorm
                        self.out_w = w;
                        self.out_h = h;
                    }

                    if self.gpu_uniform_buf != 0 && self.gpu_out_tex != 0 {
                        // Write uniforms
                        let uniforms: [f32; 4] = [levels, mode, threshold, 0.0];
                        write_buf(ops.ctx, self.gpu_uniform_buf,
                            uniforms.as_ptr() as *const u8, 16);

                        // Dispatch: binding(0)=uniform_buf, binding(1)=in_tex, binding(2)=out_tex
                        let bufs = [self.gpu_uniform_buf];
                        let texs = [in_gpu_handle, self.gpu_out_tex];
                        dispatch_bound(ops.ctx, self.gpu_shader,
                            bufs.as_ptr(), 1,
                            texs.as_ptr(), 2,
                            (w + 7) / 8, (h + 7) / 8, 1);

                        // Output via GPU handle — zero readback
                        set_gpu_out(ctx.host_ctx, FfiStr::from_str("texture"),
                            self.gpu_out_tex, w, h, 0);
                        return;
                    }
                }
            }
        }

        // ── CPU pass-through fallback ────────────────────────────────
        // When no GPU or input has no gpu_handle, pass input through unchanged.
        if !tex_val.texture.pixels.is_null() && tex_val.texture.pixels_len > 0 {
            unsafe {
                (ctx.set_output_texture)(
                    ctx.host_ctx,
                    FfiStr::from_str("texture"),
                    72000,
                    w, h,
                    tex_val.texture.pixels,
                    tex_val.texture.pixels_len,
                );
            }
        }
    }

    fn on_param_changed(&mut self, _name: &str, _value: &FfiParamValue) {}
}

/// Compute shader port of the internal posterize fragment shader.
/// Uses textureLoad/textureStore instead of textureSample.
/// Bindings: @binding(0) = uniform buffer, @binding(1) = input texture (read_write),
///           @binding(2) = output texture (read_write).
const POSTERIZE_COMPUTE_WGSL: &str = r#"
struct Uniforms {
    levels: f32, mode: f32, threshold: f32, _pad: f32,
};

@group(0) @binding(0) var<storage, read> u: Uniforms;
@group(0) @binding(1) var in_tex: texture_storage_2d<rgba8unorm, read_write>;
@group(0) @binding(2) var out_tex: texture_storage_2d<rgba8unorm, read_write>;

fn bayer4(x: u32, y: u32) -> f32 {
    let bx = x % 4u;
    let by = y % 4u;
    var row0 = array<f32, 4>(0.0/16.0, 8.0/16.0, 2.0/16.0, 10.0/16.0);
    var row1 = array<f32, 4>(12.0/16.0, 4.0/16.0, 14.0/16.0, 6.0/16.0);
    var row2 = array<f32, 4>(3.0/16.0, 11.0/16.0, 1.0/16.0, 9.0/16.0);
    var row3 = array<f32, 4>(15.0/16.0, 7.0/16.0, 13.0/16.0, 5.0/16.0);
    switch by {
        case 0u: { return row0[bx]; }
        case 1u: { return row1[bx]; }
        case 2u: { return row2[bx]; }
        default: { return row3[bx]; }
    }
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) gid: vec3u) {
    let dims = textureDimensions(in_tex);
    if gid.x >= dims.x || gid.y >= dims.y { return; }

    let coord = vec2i(i32(gid.x), i32(gid.y));
    let col = textureLoad(in_tex, coord);
    let lvl = max(u.levels, 2.0);
    let lvl1 = max(lvl - 1.0, 1.0);
    let mode = u32(u.mode);

    var r = col.r;
    var g = col.g;
    var b = col.b;

    switch mode {
        case 0u: {
            r = floor(r * lvl + 0.5) / lvl1;
            g = floor(g * lvl + 0.5) / lvl1;
            b = floor(b * lvl + 0.5) / lvl1;
        }
        case 1u: {
            let t = u.threshold;
            r = select(0.0, 1.0, r > t);
            g = select(0.0, 1.0, g > t);
            b = select(0.0, 1.0, b > t);
        }
        default: {
            let bv = bayer4(gid.x, gid.y);
            r = floor((r + (bv - 0.5) / lvl) * lvl + 0.5) / lvl1;
            g = floor((g + (bv - 0.5) / lvl) * lvl + 0.5) / lvl1;
            b = floor((b + (bv - 0.5) / lvl) * lvl + 0.5) / lvl1;
        }
    }

    textureStore(out_tex, coord, vec4f(clamp(r, 0.0, 1.0), clamp(g, 0.0, 1.0), clamp(b, 0.0, 1.0), col.a));
}
"#;

sineflow_node!(PosterizeNode);

sineflow_plugin!(
    "Posterize Plugin",
    "SineFlow",
    "1.0.0",
    "Plugin port of the internal posterize node (GPU compute path)",
    [PosterizeNode]
);
