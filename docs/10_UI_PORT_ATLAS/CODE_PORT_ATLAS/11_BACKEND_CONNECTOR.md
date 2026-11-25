# 11 — GPUI ↔ Rust backend connector

Status: **implemented and unit/integration-tested; live click-through not automated**.
All work is uncommitted (user prohibition on committing).

## Why this exists

The GPUI shell rendered a complete editor, but was functionally inert:

1. The media bin read `project.uploads`, while a real engine import writes
   `project.media_assets`. No import path existed in GPUI, so the bin stayed
   empty and nothing could be dropped onto the timeline.
2. The `window.on_key_event` shortcut listener was registered inside a
   zero-size sibling `gpui::canvas`. GPUI attaches window listeners to the
   active dispatch node, so the listener was never an ancestor of the focused
   element and never appeared on a key dispatch path.
3. The Program Monitor was placeholder text. The native video surface was
   opt-in behind an env var and had no real frame producer.
4. `SetPlaying` was dispatched, but no ticker advanced the playhead.

## What was changed

| Concern | Implementation | Evidence |
| --- | --- | --- |
| Import | `apps/native-gpui/src/backend/mod.rs::import_media_file` calls `octavius_app::media_ops::import_media_file_as` (probe + SHA-256 + `AddMediaAsset`) and mirrors a typed `AddUpload` row with the **same id**, `native_path` and `folder_id: None` so the GPUI bin renders it and clips resolve by `assetId`. | `backend::tests::import_registers_authoritative_asset_and_visible_upload_row` |
| Native dialogs | `EngineBridge::prompt_and_import_media`, `prompt_and_save_project`, `prompt_and_load_project` use GPUI's own `cx.prompt_for_paths` / `cx.prompt_for_new_path`; no `rfd` dependency was added. | `bridge.rs` |
| Persistence | `backend::save_project` / `load_project` call `octavius_app::persistence_ops` directly; load uses `Store::replace_project` (authoritative swap). | `backend/mod.rs` |
| Video frames | `backend::frames::extract_frame` uses `octavius_media::media_thumb::extract_thumbnail` (canonical ffmpeg resolver), converts RGBA→BGRA and builds a GPUI `RenderImage`. The Program Monitor draws it with `img(...).object_fit(Contain)` and releases the previous atlas image via `window.drop_image`. | `backend::frames::tests::decodes_a_real_video_still` |
| Source resolution | `backend::source_at_playhead` resolves `details.src` (non-blob) or `assetId` against `media_assets`/`uploads`; keys on `(clip id, 100 ms bucket)` so paint never spawns ffmpeg. | `backend/mod.rs` |
| Playback | A 100 ms background ticker advances the playhead by measured elapsed time and wraps at the last clip's `display.to`; `SetPlayhead` goes through the same typed `EngineBridge::dispatch`. | `shell.rs::AppShell::new` |
| Shortcuts | `dispatch_shortcut` is attached with `.capture_key_down(cx.listener(...))` to the **root** element, whose dispatch node is an ancestor of every focusable child. The zero-size canvas now registers only genuine window-scope mouse drag listeners. | `ui::shortcut_model::tests::key_listener_is_on_root_element_not_a_sibling_canvas` |
| Errors | Backend errors are surfaced as a dismissible toast (`EngineBridge::notice`), never swallowed into a silent no-op. | `shell.rs` render |

## Architecture position

The engine is linked in-process (`octavius-app`, `octavius-core`, `octavius-media`),
exactly as the Tauri shell links it. Tauri IPC is **not** used: the Tauri
commands are thin wrappers (locking, cancellation, PNG/base64 packaging,
WebView asset scope) around the same plain Rust APIs. For a native GPUI process
those wrappers are unnecessary. The desktop shell's preview pipeline (frame
ring, presentation acks, persistent preview cache) remains shell-only and is
**not** claimed here.

## Verified

- `cargo test --manifest-path apps/native-gpui/Cargo.toml`
  → `test result: ok. 186 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`
- `cargo build --manifest-path apps/native-gpui/Cargo.toml`
  → `Finished 'dev' profile ...`
- Live launch: window renders the full editor; no panic, no stderr.
- Real ffmpeg-generated MP4 decodes to a 160×90 GPUI `RenderImage`.

## Known limitations / not claimed

- Live file-dialog click-through and keystroke E2E were not automated: the
  harness could not reliably give the GPUI window foreground focus without
  stealing input from the user's session. Evidence is source-level (GPUI dispatch
  semantics) plus unit/integration tests.
- Playback updates the Program Monitor at roughly 10 fps (100 ms tick / decode
  bucket), not 30/60 fps. No frame ring or presentation acknowledgement.
- Import uses the file's original absolute path (`native_path`); no content-
  addressed copy into an app-data asset store is made yet.
- Right-click context menus, drag/trim/snap, VCS, export runner, audio devices,
  AI and browser-agent bodies remain out of scope.
- The engine's `fps` is preserved for imported assets but the media-bin drop
  builder still passes `fps: 0.0` (engine falls back to 30); tightening that is
  a separate change.
