# Preview / Playback / Frame Delivery Investigation (delegated deep review, spot-checked by lead)

**Scope:** shell `preview_pipeline`, `preview_render`, `preview_loop`, `monitor_presentation`, `preview_surface`, `playback_clock`, `frame_stream`, `preview_scheduler`, `source_monitor`; engine `octavius-playback`, `octavius-preview-cache`; TS player/readback/bridge.
**Method:** read-only source trace plus existing on-disk artifacts. No app launch. Lead independently re-read the P1 delivery gate.

## Execution path (condensed)
Play → `native-transport-driver.ts` → `octavius_playback_play` → `transport_play_checked` → preroll (bounded 500 ms) → playback clock (8 ms) → render worker (scheduler 1 active/8 pending, snapshot rebuild, decode warmer) → decoder providers (GStreamer, MAX_WINDOWS=2, MAX_LIVE_STREAMS=2) → frame cache (precision-aware) → `PreviewRing` (4, max 8, newest-wins) → delivery worker (deadline, in-flight gate, tap, native present or ORPV send) → `FrameStream` (64 MiB soft / 256 MiB hard) → WebGPU/WebGL canvas or native surface.

## Named claims revalidated
| Claim | Verdict | Notes |
|---|---|---|
| D-17 no preview parity oracle / PROOF_RECORDED=false | **CONFIRMED** | `preview_default.rs:86,94`; `verify/parity/PARITY_REPORT.md` GATE 2 NOT RUN; transition goldens are native-GPU self-produced; the provenance check demanding `browser-preview` has no callers. Nuance: oracle fixtures exist but are not automated and last recorded PARTIAL (3/4 blocked). |
| D-33 software-decode latch | **CONFIRMED (source + marker)** | marker present on this host since 2026-12-18 (`armed pid=4588`); cleared only on clean `RunEvent::Exit` when armed. Whether this launch is demoted depends on env, unobservable. |
| D-34 double reconcile | **CONFIRMED (lead re-verified)** | `store.rs:159` inside `open()`, then `service.rs:259`; main thread; 689 files / 220.9 MB measured corpus. |
| D-35 decoder churn | **MECHANISM CONFIRMED; impact from prior logs** | Correction: current `GstWindow` pool **defers** when all windows are live (`gstreamer_provider.rs:2014-2019`); kill/rebuild applies to ended/dead/idle victims; the "2-window pool" is two independent constants. Historical restarts up to 13-19 in repo logs were not re-run. |
| D-32 preview shutdown | **CONFIRMED** | coordinator only in its own test; `PreviewRenderService::shutdown` no production caller; Exit clears the marker only. |

## New discoveries
| ID | Finding | Location | Sev | Evidence |
|---|---|---|---|---|
| P-N1 | **4 MiB in-flight gate silently drops every delivered frame larger than 1024×1024**, even with zero bytes in flight: `inflight + rgba.len() > 4 MiB`. 1920×1080 = 8.29 MB. Gate sits before the tap and native-present branch. Zero-readback GPU frames (empty rgba) are unaffected; ORPV/webview frames are affected. Runtime frequency unmeasured; old logs show `stream-backpressured 288`. **Lead verified the code and arithmetic.** | `preview_loop/delivery.rs:10,326-331` | **P1** | source arithmetic |
| P-N2 | Merged clips blank on the GPU preview path as well as export (extends D-01 to the Program Monitor). | `builder.rs:1134-1146`; `renderer/timeline/core.rs:532` | P1 | source |
| P-N3 | Hidden tracks still paint in preview; the fast path's hidden check just forces the slower path that ignores it. | `scene/projection.rs:335`; `clip_eval.rs:114-123`; `fast_path.rs:324-332` | P2 | source |
| P-N4 | Live presentation identity check is a tautology (identity built from the candidate itself). | `delivery.rs:71-79`; `monitor_presentation/identity.rs:163-170` | P2 | source |
| P-N5 | Post-attach still render runs blocking work on the async runtime instead of the blocking pool. | `commands/preview_stream.rs:58-90` | P2 | source |
| P-N6 | Analysis readback is a synchronous main-thread command base64-encoding the whole frame; the memo is checked only after the transfer; per-byte JS decode at up to 12.5 Hz. | `commands/preview.rs:652-655`; `preview-readback.ts:45-52,128-162` | P2 | source |
| P-N7 | Tap reports a full-size frame with an empty payload for GPU-texture frames, so scopes/AI analyse black while the surface shows the real image. | `tap.rs:79-126`; `ring.rs:380-397` | P2/P3 | source |
| P-N8 | Native-present fall-through loses GPU-only frames on timeout/error. | `delivery.rs:351-404`; `frame_stream.rs:593-604` | P3 | source |
| P-N9 | Stale-while-revalidate frames are dropped at delivery because the snapshot revision is the pre-clone one → possible freeze while editing. | `warmer_and_rebuilder.rs:260-268`; `delivery.rs:123-130` | P2 | mechanism; frequency unknown |
| P-N10 | FrameStream forgiven bytes are monotonic across reattachments, permanently consuming the hard cap. | `frame_stream.rs:272-284,387-424` | P3 | source |
| P-N11 | No frame-index monotonic gate across the ring's two producers (live worker vs cache reader) → possible one-frame backwards jump. | `ring.rs:576-597`; `preview-context.ts:221-236` | P3 | source |
| P-N12 | Preview queue never reaps terminal jobs; `cancel_sequence` has no caller. | `queue.rs:299-346` | P3 | source |
| P-N13 | Concurrent index writers share `index.json.tmp` with no lock; corrupt index is a hard boot error. | `store.rs:684-719,231-244` | P3 | source |
| P-N14 | `resolve_cached` discards the eviction pin it just took (latent, no caller). | `service.rs:542-573` | P3 | source |
| P-N15 | Canvas init retry interval is not cleared on success → extra GPU devices/mailboxes until GC. | `webgpu-preview-canvas.tsx:572-584` | P3 | source |
| P-N16 | Track-level effects absent from preview-cache dependency projection (latent; currently audio-only). | `deps.rs:229-237,581-595` | P3 | source |
| P-N17 | Ring memory admission outcome is ignored. | `ring.rs:448-453` | P3 | source |

## What holds up
Layered seek invalidation (generation/revision fences at store, render, ring, delivery, JS admission); newest-wins ring with stale rejection and slot lifecycle; bounded preroll with lost-wakeup-safe parking; explicit byte bounds (ring, stream, bake queue, reader ahead-queue); content-addressed cache identity including merged interiors, transition direction, fonts, asset fingerprints and precision; bounded still scheduler with generation fencing; explicit GPU device-loss recovery.

## Unverifiable here
Physical presentation, GATE 2 parity, export/preview pixel parity, A/V drift under load, whether P-N1 is hit on this host, presented FPS, long-session memory.
