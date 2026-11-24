# 3. GPUI API and dependency verification

Research date 2026-11-23. **[V]** = verified from a primary source (URL given).
**[U]** = unresolved. No API below is assumed from Rune or from training data.

## 3.1 Version and availability

| Fact | Evidence |
|---|---|
| **[V]** Current crate is `gpui 0.2.2`, published 2025-10-22, edition 2024 | crates.io API: `https://crates.io/api/v1/crates/gpui` |
| **[V]** Recent versions: 0.2.1 (2025-10-14), 0.2.0 (2025-10-09); older tests yanked | same API |
| **[V]** No declared MSRV; README says "latest stable Rust" | `https://docs.rs/crate/gpui/0.2.2/source/README.md` |
| **[V]** Standalone use is supported: `Application::new()`, `app.run(...)` | `https://gpui.rs/` and docs.rs 0.2.2 |
| **[V]** In 0.2.2, `Application::new()` uses the built-in Windows platform (`WindowsPlatform`) | published `platform.rs` in 0.2.2 tarball |
| **[U]** Zed `main` now documents `gpui_platform::application()`; **no official `gpui_platform` crate is published** — do not follow that recipe for 0.2.2 | `https://raw.githubusercontent.com/zed-industries/zed/main/crates/gpui/README.md`; crates.io search |

Local toolchain **[V]**: `rustc 1.97.1`, `cargo 1.97.1`, `stable-x86_64-pc-windows-msvc`
(overridden by repo `rust-toolchain.toml`) — edition 2024 is supported.

## 3.2 Verified 0.2.2 API signatures (docs.rs)

Source index: `https://docs.rs/gpui/0.2.2/gpui/`

| Area | Verified signature | docs.rs page |
|---|---|---|
| Application | `pub fn new() -> Self`, `pub fn headless() -> Self`, `pub fn run<F>(self, on_finish_launching: F) where F: FnOnce(&mut App)` | `struct.Application.html` |
| Window | `App::open_window<V: Render>(&mut self, options: WindowOptions, build: impl FnOnce(&mut Window, &mut App) -> Entity<V>) -> Result<WindowHandle<V>>` | `struct.App.html` |
| Window options | `WindowOptions { window_bounds, titlebar, focus, show, kind, is_movable, is_resizable, is_minimizable, display_id, window_background, app_id, window_min_size, window_decorations, tabbing_identifier }`; `TitlebarOptions { title: Option<SharedString>, appears_transparent, traffic_light_position }`; `WindowBounds::centered(size, &App)` | `struct.WindowOptions.html`, `struct.TitlebarOptions.html`, `enum.WindowBounds.html` |
| Render | `trait Render { fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement; }` | `trait.Render.html` |
| Element | `trait IntoElement { type Element: Element; fn into_element(self) -> Self::Element; }`; implementations include `Div`, `Canvas<T>`, `Entity<V>` | `trait.IntoElement.html` |
| Styling | `div() -> Div`; `Styled` provides `flex`, `flex_col`, `flex_row`, `p(...)`, `p_1/2/3/4`, `bg(...)` (`Into<Fill>`), `border`, `border_1`, `text_size`, `text_color` (`Into<Hsla>`) | `fn.div.html`, `trait.Styled.html` |
| Parent | `ParentElement::child(impl IntoElement)`, `children(...)` | `trait.ParentElement.html` |
| Entities | `AppContext::new<T>(&mut self, build: impl FnOnce(&mut Context<T>) -> T) -> Result<Entity<T>>`; `Entity::read(&self, &App) -> &T`; `Entity::update(...)`; `Context::notify()`; `Context::listener(...)` | `trait.AppContext.html`, `struct.Entity.html`, `struct.Context.html` |
| Events | `Interactivity::on_click(...)`; `actions!` macro; `KeyBinding::new(keystrokes, action, context)`; `Keymap::add_bindings(...)`; `App::on_action` | `struct.Interactivity.html`, `macro.actions.html`, `struct.KeyBinding.html`, `struct.Keymap.html` |
| Custom painting | `Element` trait with `request_layout`, `prepaint`, `paint`; shortcut `canvas(prepaint, paint) -> Canvas<T>` | `trait.Element.html`, `fn.canvas.html` |
| Window drawing | `Window::draw(&mut self, &App)`, `paint_quad`, `paint_layer`, `paint_shadows`, `paint_svg`, `paint_image(bounds, radii, Arc<RenderImage>, frame_index, grayscale)` | `struct.Window.html` |

## 3.3 Capability gaps (verified negatives)

- **[V]** No `wgpu` dependency and no public `Texture` type in published gpui 0.2.2.
- **[V]** `surface(source: impl Into<SurfaceSource>) -> Surface` exists, but
  `SurfaceSource` is an **empty enum** in public docs — no usable GPU-texture
  variant is exposed. `https://docs.rs/gpui/0.2.2/gpui/`
- **[V]** No screenshot / offscreen render API in published gpui 0.2.2.
  `Application::headless()` only prevents opening windows.
- **[V]** Zed's `capture_screenshot` lives in an internal, **macOS-only**
  `VisualTestAppContext` using Metal, not in the published crate:
  `https://raw.githubusercontent.com/zed-industries/zed/main/crates/gpui/src/app/visual_test_context.rs`
- **[V]** `RenderImage` is a cached BGRA CPU-side image ("cached and processed
  image, in BGRA format"), not a GPU texture handle.
- **[U]** Whether private `SurfaceSource` variants could wrap a GPU texture is
  not publicly verifiable; not relied upon.

## 3.4 Build prerequisites (Windows)

- **[V]** gpui 0.2.2 default features: `font-kit`, `wayland`, `x11`,
  `windows-manifest`. `build.rs` invokes `fxc.exe` for HLSL **in release builds**
  (`GPUI_FXC_PATH` override) and `embed-resource` (`rc.exe`) for the Windows
  manifest. Debug builds skip shader compilation. Windows renderer uses D3D11,
  DXGI and DirectWrite via `windows 0.61`.
- **[V]** Zed Windows dev docs require MSVC C++ build tools, Windows 10/11 SDK
  (≥10.0.20348.0), CMake (for a Zed dependency, not gpui itself), long paths:
  `https://raw.githubusercontent.com/zed-industries/zed/main/docs/src/development/windows.md`
- **[U]** Whether `fxc.exe`/`rc.exe` are present on this machine is untested;
  Phase 1 verifies with `cargo check` (debug) before any release build.

## 3.5 gpui-kit compatibility

- **[V]** `gpui-kit 0.10.0` (published 2026-11-16) pins
  `gpui-pre =0.3.12` / `gpui-pre-platform` / `gpui-pre-macros` / `gpui-pre-web`.
  It does **not** depend on `gpui`. Evidence:
  `https://crates.io/api/v1/crates/gpui-kit/0.10.0/dependencies` and
  `https://raw.githubusercontent.com/longbridge/gpui-kit/main/Cargo.toml`.
- **[V]** Therefore gpui-kit components cannot be combined with `gpui 0.2.2`.
  Decision D1 in `01_...` selects official GPUI; the design-guides skill is used
  as design discipline only.

## 3.6 Verification status of the skills used

The installed `gpui-*` skills were treated as orientation only. Every API used
in Phase 1 is checked against the docs.rs 0.2.2 pages above and then compiled.
Where a skill example disagrees with 0.2.2 (e.g. `cx.spawn` closure shape), the
docs.rs signature plus compiler output wins.
