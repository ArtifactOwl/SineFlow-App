//! Plugin port of the internal `texture_truchet` node.
//!
//! Truchet tile patterns — quarter-circle arcs or diagonal lines in randomly-rotated tiles.
//! CPU-only. Pixel-identical to the internal version when given the same params.
//!
//! NOTE: The internal node's `points` (PointCloud) output is dropped because
//! the plugin SDK v1.2 has no PointCloud emit path. The `beat_reshuffle` and
//! `multi_scale` toggles are read but unused — matching the reference.

use sineflow_api::*;
use std::sync::atomic::{AtomicU64, Ordering};

/// Plugin-local texture ID counter. Starts at a high base to avoid collision with host IDs.
static PLUGIN_TEX_ID: AtomicU64 = AtomicU64::new(0x7000_0000_0000_0000);
fn next_tex_id() -> u64 { PLUGIN_TEX_ID.fetch_add(1, Ordering::Relaxed) }

// ── HSV → RGB helper (copied from src/nodes/render/extra_helpers.rs at v2175) ──

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = ((h % 1.0) + 1.0) % 1.0;
    let c = v * s;
    let x = c * (1.0 - ((h * 6.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h * 6.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r + m, g + m, b + m]
}

fn hsv_to_rgb_u8(h: f32, s: f32, v: f32) -> [u8; 3] {
    let [r, g, b] = hsv_to_rgb(h, s, v);
    [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]
}

// ── Toggle param helper (SDK lacks param_toggle) ───────────────────────────

fn param_toggle(name: &str, desc: &str, default: bool) -> FfiParamDef {
    FfiParamDef {
        name: FfiString::from_string(name.to_string()),
        description: FfiString::from_string(desc.to_string()),
        kind: FfiParamKind::Toggle,
        float_min: 0.0, float_max: 0.0, float_default: 0.0,
        int_min: 0, int_max: 0, int_default: 0,
        bool_default: if default { 1 } else { 0 },
        dropdown_options: FfiString::from_string(String::new()),
        dropdown_default: 0,
        color_default: [0.0; 4],
    }, category: None
}

// ── Node ────────────────────────────────────────────────────────────────────

struct TruchetNode {
    output_id: u64,
    width: u32,
    height: u32,
    frame: u64,
    framebuffer: Vec<u8>,
}

impl PluginNode for TruchetNode {
    const TYPE_ID: &'static str = "plugin_truchet";

    fn new() -> Self {
        Self {
            output_id: next_tex_id(),
            width: 640,
            height: 480,
            frame: 0,
            framebuffer: Vec::new(),
        }
    }

    fn metadata(&self) -> FfiNodeMetadata {
        let inputs = vec![
            input_float("bass", "Bass tightens line width", 0.0),
            input_float("beat", "Beat re-shuffles tile rotations", 0.0),
        ];
        let outputs = vec![
            output_port("texture", FfiPortType::Texture, "Truchet texture"),
            // NOTE: `points` (PointCloud) output dropped — SDK v1.2 has no PointCloud path.
        ];
        let params = vec![
            param_int("tile_size", "Tile size in pixels", 8, 128, 32),
            param_float("line_width", "Arc/line width (0-1 within tile)", 0.05, 0.5, 0.15),
            param_dropdown("tile_mode", "Tile type", "Arcs;Diagonals;Mixed;Quarter Circles;Maze", 0),
            param_float("hue_a", "First colour hue", 0.0, 1.0, 0.55),
            param_float("hue_b", "Second colour hue", 0.0, 1.0, 0.0),
            param_toggle("animate", "Slowly evolve tile seed", false),
            param_toggle("multi_scale", "Overlay multiple tile scales", false),
            param_int("seed", "Random seed (0=time)", 0, 9999, 0),
            param_toggle("beat_reshuffle", "Randomize on beat", false),
            param_int("width", "Width", 64, 1920, 640),
            param_int("height", "Height", 64, 1080, 480),
        ];

        FfiNodeMetadata {
            type_id: FfiString::from_string("plugin_truchet".to_string()),
            display_name: FfiString::from_string("Truchet (plugin)".to_string()),
            category: FfiNodeCategory::Render,
            description: FfiString::from_string(
                "Truchet tile patterns — quarter-circle arcs or diagonal lines (plugin port)".to_string()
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
        self.frame += 1;
        let t = ctx.time as f32;

        // Read params
        let width = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("width"));
            if v.int_val > 0 { v.int_val as u32 } else { self.width }
        };
        let height = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("height"));
            if v.int_val > 0 { v.int_val as u32 } else { self.height }
        };
        let w = width.max(64);
        let h = height.max(64);
        if w != self.width || h != self.height {
            self.width = w;
            self.height = h;
        }

        let tile_px = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("tile_size"));
            (v.int_val as u32).max(4).min(256)
        };
        let line_w = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("line_width"));
            if v.float_val > 0.0 { v.float_val } else { 0.15 }
        };
        let tile_mode = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("tile_mode"));
            v.int_val as u32
        };
        let hue_a = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("hue_a"));
            v.float_val
        };
        let hue_b = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("hue_b"));
            v.float_val
        };
        let animate = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("animate"));
            v.bool_val != 0
        };
        let _multi = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("multi_scale"));
            v.bool_val != 0
        };
        let seed_p = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("seed"));
            v.int_val as u32
        };
        let _beat_res = unsafe {
            let v = (ctx.get_param)(ctx.host_ctx, FfiStr::from_str("beat_reshuffle"));
            v.bool_val != 0
        };
        let bass = unsafe {
            let v = (ctx.get_input)(ctx.host_ctx, FfiStr::from_str("bass"));
            v.float_val
        };

        // ── Pixel loop (verbatim from src/nodes/render/texture_truchet.rs) ──

        let eff_lw = line_w * (1.0 - bass * 0.3);
        let seed_offset = if seed_p > 0 { seed_p }
            else if animate { (t * 0.1).floor() as u32 }
            else { 0 };
        let npx = (w * h * 4) as usize;
        self.framebuffer.resize(npx, 0);
        self.framebuffer.fill(0);

        let tile_hash = |tx: u32, ty: u32| -> u32 {
            let n = tx.wrapping_mul(1619).wrapping_add(ty.wrapping_mul(31337))
                       .wrapping_add(seed_offset.wrapping_mul(997));
            n.wrapping_mul(1664525).wrapping_add(1013904223)
        };

        let [ra, ga, ba] = hsv_to_rgb_u8(hue_a, 0.8, 0.95);
        let [rb, gb, bb] = hsv_to_rgb_u8(hue_b, 0.8, 0.95);

        for y in 0..h {
            for x in 0..w {
                let tx = x / tile_px;
                let ty = y / tile_px;
                let lx = (x % tile_px) as f32 / tile_px as f32;
                let ly = (y % tile_px) as f32 / tile_px as f32;
                let cx = lx - 0.5;
                let cy = ly - 0.5;
                let rotation = tile_hash(tx, ty) & 1;

                let mode = match tile_mode { 2 => tile_hash(tx + 7, ty + 3) % 2, m => m };
                let on_line = match mode {
                    0 => {
                        let r0 = (cx * cx + cy * cy).sqrt();
                        let r1 = ((cx - 1.0).powi(2) + (cy - 1.0).powi(2)).sqrt();
                        let (check_r, target) = if rotation == 0 { (r0, 0.5f32) } else { (r1, 0.5f32) };
                        let alt_r = if rotation == 0 { r1 } else { r0 };
                        (check_r - target).abs() < eff_lw || (alt_r - 0.5).abs() < eff_lw
                    }
                    1 => {
                        if rotation == 0 { (cx - cy).abs() < eff_lw }
                        else { (cx + cy).abs() < eff_lw }
                    }
                    3 => {
                        let r0 = (cx * cx + cy * cy).sqrt();
                        let r1 = ((cx - 1.0).powi(2) + (cy - 1.0).powi(2)).sqrt();
                        if rotation == 0 { (r0 - 1.0).abs() < eff_lw }
                        else { (r1 - 1.0).abs() < eff_lw }
                    }
                    4 => {
                        let mid = 0.5;
                        if rotation == 0 {
                            (cy - mid).abs() < eff_lw && cx >= mid - eff_lw
                        } else {
                            (cx - mid).abs() < eff_lw && cy >= mid - eff_lw
                        }
                    }
                    _ => {
                        let r0 = (cx * cx + cy * cy).sqrt();
                        (r0 - 0.5).abs() < eff_lw
                    }
                };

                let (r, g, b) = if on_line {
                    if rotation == 0 { (ra, ga, ba) } else { (rb, gb, bb) }
                } else {
                    (8, 8, 12)
                };

                let i = ((y * w + x) * 4) as usize;
                if i + 3 < self.framebuffer.len() {
                    self.framebuffer[i] = r;
                    self.framebuffer[i + 1] = g;
                    self.framebuffer[i + 2] = b;
                    self.framebuffer[i + 3] = 255;
                }
            }
        }

        // Output texture via CPU pixel path
        unsafe {
            (ctx.set_output_texture)(
                ctx.host_ctx,
                FfiStr::from_str("texture"),
                self.output_id,
                w, h,
                self.framebuffer.as_ptr(),
                self.framebuffer.len(),
            );
        }
    }

    fn on_param_changed(&mut self, name: &str, value: &FfiParamValue) {
        match name {
            "width" => self.width = (value.int_val as u32).max(64),
            "height" => self.height = (value.int_val as u32).max(64),
            _ => {}
        }
    }
}

sineflow_node!(TruchetNode);

sineflow_plugin!(
    "Truchet Plugin",
    "SineFlow",
    "1.0.0",
    "Plugin port of the internal Truchet tile pattern node",
    [TruchetNode]
);
