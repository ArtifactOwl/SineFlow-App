//! Test Plugin: Rubber Sheet Distortion
//!
//! PostFX-style node that reads an input texture and applies 4 distortion modes.
//! Demonstrates texture I/O across the plugin FFI boundary.

use sineflow_api::*;

struct RubberSheetNode {
    mode: u32,
    intensity: f32,
    frequency: f32,
    pixels: Vec<u8>,
}

impl PluginNode for RubberSheetNode {
    const TYPE_ID: &'static str = "plugin_rubber_sheet";

    fn new() -> Self {
        Self {
            mode: 0,
            intensity: 0.5,
            frequency: 4.0,
            pixels: Vec::new(),
        }
    }

    fn metadata(&self) -> FfiNodeMetadata {
        let inputs = vec![
            input_texture("texture", "Input texture to distort"),
            input_float("bass", "Bass energy modulates intensity", 0.0),
            input_float("beat", "Beat trigger for pulse effects", 0.0),
        ];
        let outputs = vec![
            output_port("texture", FfiPortType::Texture, "Distorted output texture"),
        ];
        let params = vec![
            param_dropdown("mode", "Distortion mode", "Ripple;Swirl;Pinch;Wave", 0),
            param_float("intensity", "Effect strength", 0.0, 2.0, 0.5),
            param_float("frequency", "Spatial frequency", 0.5, 20.0, 4.0),
            param_float("speed", "Animation speed", 0.0, 10.0, 1.0),
        ];

        FfiNodeMetadata {
            type_id: FfiString::from_string("plugin_rubber_sheet".to_string()),
            display_name: FfiString::from_string("Rubber Sheet".to_string()),
            category: FfiNodeCategory::PostFX,
            description: FfiString::from_string("Texture distortion with 4 modes: ripple, swirl, pinch, wave".to_string()),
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

        // Need a valid texture input
        if tex_val.kind != FfiPortType::Texture
            || tex_val.texture.width == 0
            || tex_val.texture.height == 0
            || tex_val.texture.pixels.is_null()
            || tex_val.texture.pixels_len == 0
        {
            return;
        }

        let w = tex_val.texture.width;
        let h = tex_val.texture.height;
        let src = unsafe {
            std::slice::from_raw_parts(tex_val.texture.pixels, tex_val.texture.pixels_len)
        };

        // Read params
        let mode = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("mode"));
            v.int_val as u32
        };
        let intensity = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("intensity"));
            if v.float_val > 0.0 { v.float_val } else { self.intensity }
        };
        let frequency = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("frequency"));
            if v.float_val > 0.0 { v.float_val } else { self.frequency }
        };
        let speed = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("speed"));
            v.float_val
        };
        let bass = unsafe {
            let v = (ctx.get_input)(ctx.host_ctx, FfiStr::from_str("bass"));
            v.float_val
        };
        let beat = unsafe {
            let v = (ctx.get_input)(ctx.host_ctx, FfiStr::from_str("beat"));
            v.float_val
        };

        let pixel_count = (w * h * 4) as usize;
        if self.pixels.len() != pixel_count {
            self.pixels.resize(pixel_count, 0);
        }

        let t = ctx.time as f32 * speed;
        let amp = intensity * (1.0 + bass * 1.5);
        let beat_pulse = if beat > 0.5 { 1.5 } else { 1.0 };

        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        let max_r = (cx * cx + cy * cy).sqrt();

        for dy in 0..h {
            for dx in 0..w {
                let fx = dx as f32 - cx;
                let fy = dy as f32 - cy;
                let r = (fx * fx + fy * fy).sqrt();
                let angle = fy.atan2(fx);

                let (sx, sy) = match mode {
                    0 => {
                        // Ripple: radial sine displacement
                        let disp = (r * frequency * 0.1 - t * 3.0).sin() * amp * 10.0 * beat_pulse;
                        let nx = if r > 0.001 { fx / r } else { 0.0 };
                        let ny = if r > 0.001 { fy / r } else { 0.0 };
                        (dx as f32 + nx * disp, dy as f32 + ny * disp)
                    }
                    1 => {
                        // Swirl: rotate based on distance from center
                        let swirl_amount = amp * 3.0 * beat_pulse * (1.0 - r / max_r).max(0.0);
                        let new_angle = angle + swirl_amount + t * 0.5;
                        (cx + r * new_angle.cos(), cy + r * new_angle.sin())
                    }
                    2 => {
                        // Pinch: pull towards/push from center
                        let factor = 1.0 + amp * beat_pulse * (1.0 - (r / max_r).powf(0.5));
                        let nr = r / factor;
                        if r > 0.001 {
                            (cx + fx / r * nr, cy + fy / r * nr)
                        } else {
                            (dx as f32, dy as f32)
                        }
                    }
                    _ => {
                        // Wave: horizontal + vertical sine displacement
                        let dx_off = (fy * frequency * 0.05 + t * 2.0).sin() * amp * 15.0 * beat_pulse;
                        let dy_off = (fx * frequency * 0.05 + t * 1.7).cos() * amp * 15.0 * beat_pulse;
                        (dx as f32 + dx_off, dy as f32 + dy_off)
                    }
                };

                // Bilinear sample from source
                let sx_clamped = sx.clamp(0.0, (w - 1) as f32);
                let sy_clamped = sy.clamp(0.0, (h - 1) as f32);
                let x0 = sx_clamped as u32;
                let y0 = sy_clamped as u32;
                let x1 = (x0 + 1).min(w - 1);
                let y1 = (y0 + 1).min(h - 1);
                let fx = sx_clamped - x0 as f32;
                let fy = sy_clamped - y0 as f32;

                let idx_out = ((dy * w + dx) * 4) as usize;
                for c in 0..4 {
                    let c00 = src[((y0 * w + x0) * 4) as usize + c] as f32;
                    let c10 = src[((y0 * w + x1) * 4) as usize + c] as f32;
                    let c01 = src[((y1 * w + x0) * 4) as usize + c] as f32;
                    let c11 = src[((y1 * w + x1) * 4) as usize + c] as f32;
                    let val = c00 * (1.0 - fx) * (1.0 - fy)
                        + c10 * fx * (1.0 - fy)
                        + c01 * (1.0 - fx) * fy
                        + c11 * fx * fy;
                    self.pixels[idx_out + c] = val.clamp(0.0, 255.0) as u8;
                }
            }
        }

        // Output distorted texture
        unsafe {
            (ctx.set_output_texture)(
                ctx.host_ctx,
                FfiStr::from_str("texture"),
                71000, // texture ID for plugin_rubber_sheet
                w,
                h,
                self.pixels.as_ptr(),
                self.pixels.len(),
            );
        }
    }

    fn on_param_changed(&mut self, name: &str, value: &FfiParamValue) {
        match name {
            "mode" => self.mode = value.int_val as u32,
            "intensity" => self.intensity = value.float_val,
            "frequency" => self.frequency = value.float_val,
            _ => {}
        }
    }
}

sineflow_node!(RubberSheetNode);

sineflow_plugin!(
    "Test Distortion",
    "SineFlow",
    "1.0.0",
    "Rubber sheet texture distortion with 4 modes",
    [RubberSheetNode]
);
