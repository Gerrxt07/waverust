# WaveRust wxDragon preview

This standalone application checks native wxWidgets menus, tabs, status fields, buffered timeline drawing and file-drop coordinates. It uses a generated waveform and opens no WaveRust projects.

Build with Rust, CMake and the platform C++ toolchain. On Windows, use Ninja and the MSVC tools or an equivalent cross-compilation setup. The first build compiles wxWidgets, as configured by wxDragon 0.9.25.

```sh
cargo run --locked --manifest-path prototypes/wxdragon/Cargo.toml
cargo run --locked --manifest-path prototypes/wxdragon/Cargo.toml -- --dark
```
