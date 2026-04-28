# SineFlow

Modular real-time audio-reactive visual synthesizer.

<!-- Replace with screenshot or GIF -->
![SineFlow screenshot](docs/images/screenshot.png)

## Status: Public Beta

SineFlow is in public beta. **Free to use during the beta period.** In exchange for trying it
out, we ask that you send feedback — bug reports, feature requests, what you like, what you
hate. Beta testers who provide useful feedback receive a free perpetual license for v1.

See [docs/license-and-feedback.md](docs/license-and-feedback.md) for the details.

## Download

Get the latest build from the [Releases page](https://github.com/ArtifactOwl/SineFlow-app/releases).

- **Windows**: `sineflow-windows-x64.zip` — extract anywhere, run `sineflow-vis.exe` and `sineflow-ctrl.exe`.
- **macOS (Apple Silicon)**: `sineflow-macos-arm64.zip` — extract, right-click > Open the first time
  to bypass Gatekeeper (the app is not yet code-signed).

Older Intel Macs and Linux are not currently supported. Linux build available on request.

## What is SineFlow?

A node-graph visual synthesizer. You wire together generators (plasmas, fractals, particles,
mandalas, ...), post-processing effects (blur, glitch, kaleidoscope, ...), and audio inputs to
build real-time visuals that react to music. Inspired by TouchDesigner, Resolume, and the
Winamp visualization tradition.

Built in Rust on wgpu for cross-platform GPU rendering.

## Reporting Bugs

In-app: **Help > Send Diagnostic Report**. This collects your version, GPU info, recent log
output, and your description of the issue, then opens a pre-filled GitHub issue.

Or open an issue directly: [Bug Report](https://github.com/ArtifactOwl/SineFlow-app/issues/new?template=bug_report.md)

## Plugin Development

SineFlow supports plugins via the open `sineflow-api` SDK. See
[docs/plugin-development.md](docs/plugin-development.md) and the working examples in `sdk/examples/`.

The SDK is Apache-2.0 licensed; you may build and distribute plugins (including commercial
plugins) freely.

## Licensing

- **The SineFlow application** (binaries downloaded from Releases): governed by [LICENSE.md](LICENSE.md).
  Free for personal, non-commercial use during the beta. Commercial use requires a license.
- **The SineFlow plugin SDK** (source in `sdk/sineflow-api/`): Apache License 2.0. See [sdk/LICENSE-APACHE](sdk/LICENSE-APACHE).
- **The plugin example crates** (source in `sdk/examples/`): Apache License 2.0.

## Contact

Feedback, bug reports, and questions go through GitHub:

- Issues: https://github.com/ArtifactOwl/SineFlow-app/issues
- Discussions: https://github.com/ArtifactOwl/SineFlow-app/discussions

In-app: Help → Send Diagnostic Report attaches the bug payload to a new GitHub issue.
