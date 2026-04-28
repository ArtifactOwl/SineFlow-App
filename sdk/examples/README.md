# Plugin Examples

Working plugin crates. Each is standalone — `cd <example>/ && cargo build --release`.

| Example | Demonstrates |
|---|---|
| `test_plasma` | CPU and GPU paths in one plugin, audio reactivity, three render strategies |
| `test_distort` | Reading texture inputs, GPU compute path |
| `test_truchet` | CPU port of an internal node, parameter surface |
| `test_posterize` | GPU compute on texture input/output, zero-readback chains |

## Where to Put the Built Plugin

Copy the built dynamic library to SineFlow's `plugins/` directory:

- **Windows**: `<SineFlow>/plugins/your_plugin.dll`
- **macOS**: `<SineFlow>/plugins/libyour_plugin.dylib`
- **Linux**: `<SineFlow>/plugins/libyour_plugin.so`

Then either restart SineFlow or use Settings > Plugins > Rescan.
