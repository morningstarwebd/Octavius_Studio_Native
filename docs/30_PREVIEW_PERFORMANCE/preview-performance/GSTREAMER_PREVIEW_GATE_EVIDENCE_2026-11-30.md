# Preview gate evidence — 2026-11-30

Scope: Tauri/React main editor only. No GPUI work. No architecture redesign.
No default decoder change: FFmpeg remains the production default; GStreamer stays
opt-in behind `OCTAVIUS_VIDEO_DECODER=gstreamer|gst`.

## What was actually wrong

The historical `docs/DESKTOP_E2E_VERIFICATION.md` failure (60 s timeouts for
`octavius_ping`, `octavius_project_hydrate`, `octavius_dispatch`,
`octavius_assets_init`, `octavius_render_frame`, plus `Couldn't find callback id`)
was **not a product code defect**. Two environment causes are established:

1. The shell executable was stale relative to the current source.
2. Next.js dev-server HMR reloaded the page while native commands were in
   flight. Tauri then dropped the JS callback IDs, so `invoke()` promises never
   settled; `bridge/native-invoke.ts:16-21,74-90` turns that into 60 s timeouts.

`docs/NATIVE_RUNTIME_RECOVERY_REPORT.md:94-116` reached the same conclusion for
the earlier run; this session reproduced it with a fresh binary and a static
frontend export.

## Gate 1 — application functionality (IPC, asset resolution, import)

**Status: Integration-tested (runtime), not E2E mouse-driven.**

Actions:
- Restored the missing `libclang.dll` build tool into
  `C:\Users\jishu\AppData\Local\Temp\opencode\libclang-pkg\clang\native`
  (environment only; no product dependency).
- `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml`: exit 0.
- Fresh shell: `D:\octavius-tauri-target\debug\octavius-tauri-shell.exe`,
  2026-11-30 05:05:06, SHA-256
  `F329B0B047896301E3A9816B5F8C60965283D3868ED62B1EA162A5BCDF720BC9`.
- Rebuilt the static frontend with `pnpm build:tauri` and
  `NODE_OPTIONS=--max-old-space-size=2048`; served it with
  `apps/editor-ui/scripts/static-serve.mjs` (no webpack, no HMR).
- Launched the fresh shell with the static server on port 3000 and captured
  stdout/stderr for 45 s.

Evidence (`Temp/opencode/preview-gate-{stdout,stderr}.log`):
- `stage=ipc-ready t_ms=26301` (all earlier stages present, no hang).
- GStreamer initialized when opted in.
- `[media-debug] asset scope verdict ... servable=true via $APPDATA/projects/**`.
- `[NATIVE-PREVIEW][DISPATCH] SET_FONTS via=dispatch applied rev=1->2`.
- `timed out` count: **0**. `Couldn't find callback id` count: **0**.

Import registration is covered at engine/native-state level by
`apps/desktop/src-tauri/src/tests/storage_readback_tests.rs:144-168` (ingest,
register, resolve, and library row) and the blob path at `:172-221`. The
large lib-test harness could not be linked on this 8 GB host (linker OOM), so
those tests were not re-executed in this session; their source coverage stands
as **Unit-tested / Integration-tested (historical)**, not re-measured here.

## Gate 2 — GStreamer decode through the approved seam

**Status: Unit-tested + Integration-tested (runtime, opt-in).**

Command (SDK `bin` on PATH *before process start*; opt-in flag set):

```powershell
$env:OCTAVIUS_GSTREAMER_TEST='1'
cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder \
  --test gstreamer_provider_test -- --nocapture --test-threads=1
```

Result: **5 passed / 0 failed**, including
`MEASURE delivered=60 elapsed_ms=2000 pushed=60 consumed=60 depth=0/8
high_watermark=1 dropped_stale=0 deferrals=0 restarts=1`.
Dense RGBA (`320*240*4`), first frame at source 0 ms (no double origin
subtraction), and two independent consumer windows were verified.

Note: the decoder test sets `PATH` inside the process, which is too late for
Windows import loading of `gstreamer-1.0-0.dll`. The SDK `bin` must be on PATH
before launch; without it the test binary exits `STATUS_DLL_NOT_FOUND`.

## Gate 3 — frames reach the editor renderer and ORPV-facing ring

**Status: Integration-tested (runtime, opt-in).**

New file: `apps/desktop/src-tauri/tests/gstreamer_preview_integration.rs`.
It opens the committed 320x240 clip with `GStreamerVideoProvider`, inserts it
into the same provider map the editor renderer consumes, calls
`preview_pipeline::render_frame` at 100 ms and 1500 ms, checks non-black luma,
checks the frames actually differ, encodes a real PNG, and publishes/takes the
frame through `PreviewRing`.

Result: **1 passed / 0 failed** (20.08 s).

This proves the seam only. It does not prove GUI scrubbing, audio drift,
effects compositing on a 663 s clip, or packaged-runtime playback.

## Eight-state report

| Item | State |
|---|---|
| Fresh shell + static frontend (no HMR) | Implemented · Integration-tested (runtime) |
| IPC liveness / hydrate / assets_init / dispatch | Integration-tested (runtime) |
| Native import registration | Unit-tested · Integration-tested (historical) |
| GStreamer decoder | Implemented · Unit-tested · Integration-tested (opt-in runtime) |
| GStreamer → render → PreviewRing → PNG | Implemented · Integration-tested (opt-in runtime) |
| Effects, grading, masks, keyframes, captions, export | Preserved by architecture; not re-verified this session |
| AudioSession as master A/V clock and drift correction | Deferred verification (unchanged) |
| Full GUI E2E, 663 s clip, packaged runtime, A/V drift | Deferred / Not verified |

## Known limitations

- No GUI input could be delivered reliably, so import was not driven by a real
  click and the 30-case checklist remains unexecuted.
- The machine has ~8 GB RAM with <500 MB free at times; the full shell lib-test
  harness cannot link here without OOM.
- GStreamer remains opt-in. Runtime proof on the real editor GUI is still
  required before any default-decoder change.

## No product source was changed

The only repository change in this session is the new opt-in integration test
above. The fix for the observed "no output" symptom was environmental and
verification work: restore the build tool, rebuild fresh artifacts, remove HMR
from the test harness, and prove the existing GStreamer seam end to end.
