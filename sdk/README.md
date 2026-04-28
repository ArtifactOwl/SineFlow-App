# SineFlow Plugin SDK

This directory contains everything you need to build plugins for SineFlow.

- `sineflow-api/` — the SDK crate. Add as a dependency in your plugin's `Cargo.toml`.
- `examples/` — working plugin crates demonstrating CPU and GPU paths.

## Quickstart

```bash
cd examples/test_plasma
cargo build --release
# .dll / .dylib / .so appears in target/release/
# Copy it to <SineFlow>/plugins/ and restart, or use Settings > Plugins > Rescan.
```

See [../docs/plugin-development.md](../docs/plugin-development.md) for the full guide.

## License

The SDK and examples are Apache License 2.0. You may build and distribute plugins (including
commercial plugins) freely.
