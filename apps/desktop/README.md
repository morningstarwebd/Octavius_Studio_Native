# desktop — exact-UI Tauri wrapper (NO migration, NO rebuild)

> Rule: the React UI in `../editor-ui` is the spec and ships **exactly as-is**.
> This shell adds a native window + additive Rust commands only.
> No file under `../video-editor/src` is modified by this shell.

## What it is

- **Frontend:** the untouched Next.js editor (`../editor-ui`), loaded via
  `devUrl: http://localhost:3000` in dev. Zero visual/behavior changes.
- **Backend:** `src-tauri/` — a Tauri 2 shell that path-depends on the
  EXISTING engine crates (`../../rust/engine/crates/*` + selected
  `native-export-runtime` crates). It deliberately does NOT depend on
  `octavius-desktop` (Slint/winit) — two window runtimes must never share
  one process.
- **Bridge status:** commands exist and are tested (`cargo test -p
  octavius-tauri-shell`), but the web UI does NOT call them yet. Wiring
  happens only after the side-by-side diff report.

## Commands (additive, UI-uncalled)

| Command | Delegates to |
|---|---|
| `octavius_ping` | liveness, no engine |
| `octavius_versions` | `ner-protocol::PROTOCOL_VERSION` |
| `octavius_new_project` | `octavius-core::create_empty_project` |
| `octavius_probe_media(path)` | `octavius-media::{media_probe, media_hash}` |
| `octavius_pick_media()` | `rfd` native dialog |
| `octavius_project_save/load` | native FS transport |
| `octavius_runtime_status` | protocol-1.0 compat shape of `use-native-runtime.ts` |

## Environment prerequisite (2026-09-17: D: is 100% full)

`D:\Work` (168 GB) fills the drive, so any build writing to `D:` fails
(`os error 112`). Free space on `D:` before running the dev loop, or as a
stopgap redirect Cargo output to `C:` (verified working):

```powershell
$env:CARGO_TARGET_DIR = "C:\Users\jishu\AppData\Local\Temp\octavius-tauri-target"
cargo test --lib   # 4 passed on 2026-09-17
```

## Side-by-side run (phase 1: preserve exact vis behaviors)

Terminal 1 — web reference (unchanged):

```powershell
pnpm --dir apps/editor-ui dev
# → http://localhost:3000
```

Terminal 2 — Tauri shell (same UI, native window):

```powershell
pnpm --dir apps/desktop dev
# starts the Next server if needed, then opens the Tauri window on the same URL
```

Compare frame-by-frame: playback, timeline edits, transitions.
Record everything in `MANUAL_TEST_CHECKLIST.md`.

## After manual testing

Fill the diff table (what's broken / what likely needs native Rust or
Tauri API). Only after that report do we decide what to wire up
(`routeExport`, probe, dialogs, project persistence, …).

## Prod packaging (later, N15)

Static export (`../editor-ui/out`) becomes `frontendDist`. Enabling it
requires a `output: 'export'` pass on the Next config — explicitly OUT OF
SCOPE for phase 1, since it risks behavior drift (ffmpeg.wasm, Remotion,
OPFS).
