# Drakkar VFX

[![CI](https://github.com/ParkSnoopy/bevy_drakkar_vfx/actions/workflows/rust.yml/badge.svg?branch=main)](https://github.com/ParkSnoopy/bevy_drakkar_vfx/actions/workflows/rust.yml)
[![License](https://img.shields.io/github/license/ParkSnoopy/bevy_drakkar_vfx)](LICENSE)

Simple VFX editor for [Bevy](https://bevyengine.org/) and [Hanabi](https://github.com/djeedai/bevy_hanabi).

<div align="center">
    <img src="assets/drakkar.jpg" alt="Drakkar VFX Logo" width="400">
</div>

---

<div align="center">
    <img src="demo.gif" alt="Drakkar VFX Demo" width="1024">
</div>

---

## About

Drakkar VFX is a simple VFX editor for [Bevy](https://bevyengine.org/) and [Hanabi](https://github.com/djeedai/bevy_hanabi).

This project is a work-in-progress and not yet production-ready. It currently focuses on 2-D particle effects. We welcome pull requests that add 3-D support, update the codebase to the latest Bevy and Hanabi releases, fix bugs, or enhance the editor's UI and features.

Thanks for helping the project grow!

### Features

- 2D viewer
- General asset properties (file, name, capacity, etc)
- Spawner properties
- Render modifiers (color, size, force field, etc)
- Init modifiers (position, velocity, attribute, etc)
- Update modifiers (position, velocity, etc)
- Properties editor
- Expression editor
- Git integration
- Basic gizmos (grid, axes, force fields, etc.)
- Serialization to/from Hanabi RON files
- Command Server to control the viewer from the editor.

## Crate Layout

A single-crate Rust project that bundles two executables:

| Binary                    | Purpose                                |
|---------------------------|----------------------------------------|
| `bevy-drakkar-vfx`        | Stand-alone editor powered by **gpui** |
| `bevy-drakkar-vfx-viewer` | Real-time preview built on **Bevy**    |

## Building

Build both editor and viewer binaries:
```bash
cargo build --all --release
```

## Running

Run the editor:
```bash
cargo run --release \
    --bin bevy-drakkar-vfx -- \
    --assets-root ./examples
```

## Bevy and Hanabi compatibility

| Drakkar | Bevy | Hanabi |
|---------|------|--------|
| 0.2     | 0.20 | 0.20   |
| 0.1     | 0.11 | 0.7*   |

*Note: Drakkar VFX 0.1 required a forked `bevy_hanabi` with public APIs. Drakkar VFX 0.2 uses upstream `bevy_hanabi 0.20` from crates.io.

## OS Compatibility

| OS                   | Status     |
|----------------------|------------|
| MacOS x86            | Supported  |
| MacOS Apple Silicone | Supported  |
| Windows 64           | Supported  |
| Linux x11            | Supported  |
| Linux Wayland        | Not tested |

## License

See [LICENSE](LICENSE) for details.
