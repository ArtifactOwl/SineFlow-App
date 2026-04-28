# Getting Started

> **For first-time users.** This guide takes you from "downloaded the zip" to "watching audio-reactive visuals" in about 3 minutes.

## 1. Install (1 minute)

1. Download `sineflow-windows-x64.zip` (or macOS equivalent) from the [Releases page](https://github.com/ArtifactOwl/SineFlow-app/releases).
2. Extract anywhere — your Desktop, Documents, or `C:\sineflow`. Avoid `Program Files` (the app writes patches to its own folder).
3. Inside the extracted folder, double-click **`sineflow-vis.exe`** (Windows) or **`sineflow-vis`** (macOS).

That's it. Two windows appear:
- **sineflow-vis** — black render window (this is where visuals will appear)
- **sineflow-ctrl** — white-ish control UI with a node canvas

If only the vis window appears, find `sineflow-ctrl.exe` and double-click it too.

> **macOS first launch**: right-click `sineflow-vis` → Open. Confirm at the security prompt. The app is unsigned for the public beta — this is the only way around macOS Gatekeeper.

---

## 2. Start with a curated patch (30 seconds)

Look for the **★ Start Here** button in the toolbar of sineflow-ctrl. It's flashing rainbow colors near the top — hard to miss.

Click it. A modal opens with 10 example patches:

1. **Paint Chemistry with Your Hands** — wave at your webcam, generate Belousov-Zhabotinsky reaction patterns
2. **Particles Stream from Your Hand** — collision particles emitted from motion you make
3. **Video Points Bloom** — your camera image becomes a glowing point cloud
4. **Mandala Neural Style** — webcam frames painted as mandalas, then neural-style filtered
5. **Composited Renderers** — three different renderers blended in real time
6. **BZ Reaction Acid Trip** — pure chemistry, no camera, just colors
7. **Per-Ring Sampling** — kinetic rings sampled by audio frequency bands
8. **Flowers + Paint** — plant-life patterns over fluid paint
9. **Cycle Drivers (Hands-Free Evolution)** — patterns evolve automatically over time
10. **Carve Voids** — particle interaction with negative space

**For your first patch, click #1 — Paint Chemistry with Your Hands.** It's the gentlest introduction.

The patch loads. You'll see:
- A graph of 4 colorful boxes wired together (this is the node graph)
- A yellow sticky note explaining what to do
- Visuals in the vis window: a swirling green-magenta chemistry pattern

Wave your hand in front of the webcam. The chemistry should respond — patterns warp toward your motion, colors shift.

If nothing happens visually, see the [troubleshooting](#troubleshooting) section.

---

## 3. Understand what you're seeing (1 minute)

The colored boxes in ctrl are **nodes**. Each one does one thing:

- **🎤 audio_input** — your microphone (low / mid / high frequency bands)
- **📷 video_input** — your webcam (raw image + motion detection)
- **🎨 render_bz_reaction** (or similar) — the actual visual generator
- **⬛ window_output** — sends the image to the vis window

Lines between them are **wires**. Audio amplitude flows from `audio_input.bass` to a parameter on the renderer. Video motion flows similarly. The renderer's output flows to `window_output`.

Click a node to select it. The right panel shows its parameters — each can be a slider, dropdown, or color picker. Drag any slider while watching the vis window — you'll see the change immediately.

Try this:
1. Click `render_bz_reaction`
2. In the right panel, find a parameter like `feed_rate` or `k` or `speed`
3. Drag the slider slowly
4. Watch the visual change in real time

Congratulations — you're now using SineFlow.

---

## 4. Try other Start Here patches

When you're ready for more, click **★ Start Here** again. Each numbered patch demonstrates a different visual approach:

- **Patches with hands/motion** (1, 2, 3, 4) need a webcam — most fun if you have one
- **Patches without hands** (6, 7, 9, 10) work with just music
- **Patch 5 (Composited Renderers)** shows how to layer multiple visuals
- **Patch 9 (Cycle Drivers)** demonstrates auto-evolving visuals — start it and walk away

If you don't have a webcam, the camera-based patches will show black or static. Skip to 6, 7, or 9.

If you don't have music playing, click the **♫ Audio** menu in the toolbar and enable "Synthetic audio" — this generates fake bass/mid/high signals for testing.

---

## 5. Common operations

### Save your work
- **Ctrl+S** — saves the current patch to a JSON file
- **Ctrl+Shift+S** — Save As (choose location)
- **Ctrl+O** — Open a saved patch
- **Ctrl+N** — New empty patch

The file menu (📁 in the toolbar) has all of these.

### Add a new node
Click **+ Node** in the toolbar (the rainbow-bordered button). A search box opens. Type to filter — e.g. `bloom`, `kaleidoscope`, `particle`.

Click a node type. It appears on the canvas. Drag to position.

### Wire two nodes together
- Click an output port on one node (a dot on its right edge)
- Drag to an input port on another node (a dot on its left edge)
- Drop. The wire appears.

To delete a wire: click it and press Delete.

### Reset a parameter
Right-click any parameter slider → "Reset to default."

### Pause the engine
Click **⏸** in the toolbar (or press Space). Visuals freeze. Click again to resume.

---

## 6. Troubleshooting

### "Can't connect to sineflow-vis" banner appears

The control UI couldn't reach the visualizer. Three buttons in the banner:

- **▶ Start sineflow-vis** — clicks once and launches it. This usually fixes it.
- **🔌 Connection Settings** — for advanced users (e.g., vis on another machine). Most users ignore.
- **📁 Open Folder** — opens the install directory if you want to launch vis manually.

If you want to keep working without the vis (designing patches in advance), click the small **✕** in the corner of the banner — it dismisses, and you can use ctrl in offline mode.

### Webcam patches show black

**On Windows 11**, the OS blocks webcam access by default. Fix:
1. Open Settings → Privacy & Security → Camera
2. Toggle "Allow apps to access your camera" ON
3. Toggle "Allow desktop apps to access your camera" ON
4. Restart sineflow-vis

**On macOS**, grant camera permission when prompted. If you missed the prompt:
1. System Settings → Privacy & Security → Camera
2. Find sineflow-vis and toggle ON

### Vis window is laggy / stuttering

- Lower the resolution: in the toolbar, click **📺 Video Output: 1080p ▾** and pick **720p** or **480p**
- Or enable adaptive scaling: it should auto-engage. The little `→720×405 (60%) 58fps` indicator next to the resolution menu shows current scale.
- Close other GPU-heavy applications (web browsers with hardware acceleration, video calls, games)

### "vis crashed" or both windows closed unexpectedly

A crash report is written to the install directory: `crash_report_<timestamp>.json`. File a [crash report on GitHub](https://github.com/ArtifactOwl/SineFlow-app/issues/new?template=crash_report.md) and attach the report along with `sineflow-vis.log` from the same folder.

Then: just relaunch. Crashes never destroy your saved patches.

### "I can't find my patch I just saved"

By default, saves go to the install folder. The toolbar's **Recent** menu (inside 📁 File ▾ or 🎛 Patch Library) shows your last few patches — click to reload.

If you accidentally hit Save As and don't remember the path, use Ctrl+O and navigate.

---

## 7. What next?

### Browse all available nodes
Click **▤ Node List** in the toolbar. Sorted by category. Drag any onto the canvas to use.

100+ nodes across categories: render generators, post-fx (bloom, blur, kaleidoscope...), processing (cycle drivers, envelopes, beat dividers...), input (audio, video, MIDI...).

### Try Patch Lab
The **🧬 Patch Lab** button in the toolbar (or inside 🎛) opens a generator that creates random patches by combining nodes from a library. Browse, pick interesting-looking ones, click to load. Great for ideation when you're stuck.

### Read the included examples
The `presets/` folder in your install has more patches beyond Start Here. Open them via Ctrl+O.

### Adjust settings
Click the **⚙ Settings** gear in the bottom-right of the toolbar. Tabs for Audio, Connections, Display, ML, Performance, About.

Worth checking on first run:
- **Audio** — pick your input device if not the default microphone
- **Display** — toggle node tooltips, modulation pulses, the Start Here button itself
- **Connections** — only matters for multi-machine setups

### Make plugins
The plugin SDK is at `sdk/sineflow-api/` in this repo. Examples in `sdk/examples/`. See [Plugin Development docs](plugin-development.md). Free and open-source (Apache-2.0).

---

## 8. Send feedback

This is a public beta. Your feedback shapes what gets fixed and built next.

- **In-app**: Help → Send Diagnostic Report (collects logs and version info)
- **GitHub Issues**: https://github.com/ArtifactOwl/SineFlow-app/issues
- **GitHub Discussions**: https://github.com/ArtifactOwl/SineFlow-app/discussions

Beta testers who provide substantive feedback (bug reports with logs, feature suggestions with use-cases, or just thoughtful "here's how I tried to use it" reports) receive a free perpetual v1 license. See [License & Feedback](license-and-feedback.md) for details.

---

## 9. Acknowledgments

SineFlow is inspired by TouchDesigner, Resolume, Pure Data, and the long Winamp visualization tradition. Built in Rust on [wgpu](https://wgpu.rs/), [egui](https://www.egui.rs/), and the work of countless open-source contributors.

If you make something cool with it, we'd love to see it — share via [GitHub Discussions](https://github.com/ArtifactOwl/SineFlow-app/discussions).

