# Cycle 04 — N2 icons + deterministic headless render gate (2026-09-15)

## Done
- Added `ui/icons.slint` from actual TS/Lucide 0.511.0 vector sources:
  - editing rail: `MousePointer2`, `List`, `ArrowRightLeft`, `Scissors`, `Pen`,
    `Square`, `Hand`, `Type` at 12px;
  - media toolbar: `Upload`, `Type`, `Video`, `Captions`, `Image`, `Music`,
    `Camera`, `Volume2`/`Volume1`/`VolumeX`, `AudioWaveform` at 14px;
  - navbar: custom `Icons.undo`/`Icons.redo` at 20px, `LogoIcons.editor` at
    24px, and `Pencil` at 14px.
- Replaced all arrow/text-glyph placeholders in `navbar.slint`,
  `toolbars.slint`, and `timeline.slint` with vector mounts.
- Corrected Download trigger to TS source: 36px rounded-full purple gradient,
  13px semibold `#1A1330`, no trigger icon. Agent X and Edit pill use measured
  React golden widths (85px / 76px).
- Extracted `apply_state`, `content_size`, and `pin_window` into
  `octavius-desktop` lib so headless tests and the executable share one window
  authority.
- Added `tests/render.rs`: initializes Slint's testing backend with the real
  software renderer, dispatches `ScaleFactorChanged(1.0)`, creates a 1600×900
  logical viewport, applies Rust shell geometry, and asserts the rasterized
  scene contains navbar, editing-rail, and media-toolbar icon pixels.
- Added `tests/icons.rs`: parses TS ordering and Lucide/custom `d` attributes,
  converts rect/circle/line primitives to SVG paths, and compares them with
  `ui/icons.slint`; it also requires vector imports rather than Unicode glyph
  placeholders in current shell components.
- Added `verify/capture-native.ps1` (PID-scoped Windows client-area capture).
  OS captures are auxiliary only: winit forces Per-Monitor DPI awareness, and
  screen-pixel coordinates on this 125% host do not equal Slint logical px.
- Corrected the previous DPI mistake: window pinning uses Slint
  `LogicalSize`, not raw physical size. Startup debug showed 1600 physical but
  1280 logical, clipping the right navbar column. Runtime logical values now
  agree with tests: center x=404/w=871, right x=1283/w=317.

- Added `ColorPickerPanel`, `ColorPickerTabs`, `ColorPickerInputs`, and
  `ColorPickerPopover` for the solid color UI (board 154px, tracks 10px, 6px
  alpha checkerboard, 14px pointers, exact 11-stop hue gradient). Geometry is
  extracted by `tests/color_picker.rs` and rasterized by
  `tests/render.rs::color_picker_preview_rasterizes_checkerboard_and_board`.
- Fixed a latent kit-row formatting bug: escaped `\n` text had turned the
  entire self-test primitive block into one comment. The block is now real
  Slint and includes the new color-picker components.

## Verification
- `cargo test --workspace`: 70 green (35 app, 16 core, 2 color-picker,
  5 icons, 9 kit, 2 headless render, media, playback, doc tests).
- `cargo build -p octavius-desktop`: green.
- Deterministic render test: `navbar_rail_and_media_icons_rasterize` PASS.
- `git status --porcelain -- video-editor`: `0` (frozen reference untouched).

## Remaining N2 work
- Color-picker gradient visual UI: result/mode/angle/position controls, gradient
  markers, stop editors (utils are already ported).
- UI batch 2: dropdown-menu, popover, select, scroll-area, resizable, drawer,
  accordion, textarea, toggle/toggle-group, sonner, avatar, card, copy-button,
  chat-message, border-beam, file-preview, horizontal-scroll, image-loading,
  interrupt-prompt, markdown-renderer, mode-toggle, visually-hidden,
  autosize-input.
- Drag-data payloads and uploads UI.
