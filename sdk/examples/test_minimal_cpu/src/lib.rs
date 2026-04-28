//! Minimal CPU plugin: outputs a horizontal hue gradient.
//!
//! The simplest possible SineFlow plugin. Use this as a starting template.
//!
//! Build:   cargo build --release
//! Output:  target/release/test_minimal_cpu.{dll,dylib,so}
//! Install: copy to <SineFlow>/plugins/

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
                param_float("hue_shift", "Hue rotation (cycles per second)", 0.0, 2.0, 0.1),
                param_int("width",  "Output width",  64, 1920, 320),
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
            self.width = w;
            self.height = h;
            self.pixels.resize((w * h * 4) as usize, 0);
        }

        for y in 0..h {
            for x in 0..w {
                let hue = (x as f32 / w as f32 + t * hue_shift).fract();
                let (r, g, b) = hsv_to_rgb(hue, 0.7, 0.9);
                let i = ((y * w + x) * 4) as usize;
                self.pixels[i]     = r;
                self.pixels[i + 1] = g;
                self.pixels[i + 2] = b;
                self.pixels[i + 3] = 255;
            }
        }

        let id = TEX_ID.fetch_add(1, Ordering::Relaxed);
        unsafe {
            (ctx.set_output_texture)(
                ctx.host_ctx,
                FfiStr::from_str("texture"),
                id, w, h,
                self.pixels.as_ptr(),
                self.pixels.len(),
            );
        }
    }
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h6 = h * 6.0;
    let i = h6.floor() as i32;
    let f = h6 - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    let (r, g, b) = match i.rem_euclid(6) {
        0 => (v, t, p), 1 => (q, v, p), 2 => (p, v, t),
        3 => (p, q, v), 4 => (t, p, v), _ => (v, p, q),
    };
    ((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

sineflow_node!(GradientNode);
sineflow_plugin!("Minimal CPU", "SineFlow", "1.0.0", "Minimal CPU plugin example", [GradientNode]);
