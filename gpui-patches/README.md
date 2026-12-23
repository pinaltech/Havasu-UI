# GPUI patches

A modified copy of [GPUI](https://github.com/zed-industries/gpui) 0.3.0 and its platform and renderer crates, taken from crates.io. HavasuUI needs it because GPUI has no way to add a shader that sees the frame. This is not an official GPUI release, and Zed Industries doesn't endorse it.

## License

Unlike the rest of this repository, everything in this folder is under the [Apache License 2.0](LICENSE-APACHE), including the changes. GPUI is Copyright 2022 - 2025 Zed Industries, Inc. Code it adapted from other projects is listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

Every file that was modified or added says so on its first line.

## Changes

Examples, benchmarks, tests and development dependencies were removed, and the crates depend on each other by path.

- **`gpui`**
  - `glass.rs` is new: `GlassStyle`, `GlassDeform` and the `Glass` primitive.
  - `scene.rs` sorts and batches glass, and splits the frame where glass has to see what is below it.
  - `window.rs` adds `paint_glass`, `paint_alpha_mask`, `with_content_transformation`, a public `with_element_opacity`, `override_appearance` and `is_background_blur_supported`.
  - `platform.rs` and the test platform support the above. `HeadlessAppContext` can switch between light and dark.
- **`gpui_platform_apple`**, **`gpui_renderer_wgpu`** and **`gpui_renderer_d3d11`** copy the frame so far to a texture with mipmaps, and draw glass that samples it. Its outline is a rounded rectangle or an upright hexagon.
- **`gpui_renderer_wgpu`** can use Metal on macOS, for testing.
- **`gpui_platform_linux`** asks KWin for blur on X11 too, and every platform reports whether it can blur.
- **`gpui_platform`** and **`gpui_platform_macos`** expose a text system for headless tests.
- **`gpui_platform_macos`** gives the Services menu to the system, which was given the item that opens it.

Most of the smaller changes are marked with `HavasuUI addition`.
