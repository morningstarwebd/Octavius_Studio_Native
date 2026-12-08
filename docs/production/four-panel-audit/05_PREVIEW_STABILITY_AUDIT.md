# 05 — Preview Stability Audit

Read-only audit of the Preview pipeline from playback initiation to presented frame.
No production source was modified. PRA-09 decoder-window work is accepted evidence and
was not re-audited; the D3D hardware-decoder teardown crash is treated as a known
limitation.

## Executive summary

The native preview architecture is real, layered and defensively built: the Rust playback
clock is authoritative, the ORPV binary stream into the WebGPU canvas is the pixel path,
stale-frame rejection is layered (Rust publish identity → ORPV admission → scrub epoch),
and bounded queues exist at every stage. Ten confirmed defects remain, all P2/P3. The
most important is **PV-1**: after a manual pause the TS transport mirror can stay
`playing:true`, which makes paused stills and paused edits silently not refresh the
monitor. The rest are lifecycle leaks, a dead event contract, and diagnostic
misattribution. Eleven suspected issues are recorded separately.

## Entry points and state owners (verified)

Wiring: `editor.tsx:159-200` installs the revision mirror/transport/audio/preview drivers;
`scene/native-preview-surface.tsx:246-407` owns the monitor rectangle and mounts the
WebGPU canvas when the native HWND surface is inactive; `scene/preview-transport.tsx:98-169`
drives transport gestures.

| State | Owner |
|---|---|
| Latest PNG mirror, gate, stream state | `player/native-preview.ts` |
| Latest transport snapshot | `player/native-transport.ts` (fed only by `octavius://playback-tick`) |
| Preview enable belief / display size | `player/native-preview-driver.ts:193-250` |
| Still-request coalescing (1 in flight + 1 queued) | `player/native-preview-scrub.ts:198-233` |
| Revision debounce/throttle, drag flag, retry | `player/native-preview-revision.ts:47-64` |
| Seek interaction state | `player/native-seek-session.ts:36` |
| Authoritative playhead ref + rAF anchor clock | `player/live-playhead.ts` |
| ORPV admission authority | `player/preview-context.ts:85-89` |
| Canvas renderer / bound context / init epoch | `player/webgpu-preview-canvas.tsx:187-194` |

## Frame pipeline (current architecture, verified)

Live playback: Rust `PlaybackClock` (8 ms cadence, `apps/desktop/src-tauri/src/playback_clock.rs`)
→ render worker → bounded newest-wins `PreviewRing` → delivery worker with deadline decisions
(`preview_loop/delivery.rs`) → `FrameStream` ORPV v2 header + RGBA (`frame_stream.rs`) → Tauri
channel → `WebGPUPreviewCanvas.onFrame` → parse → ORPV admission → GPU upload/blit →
`octavius_preview_ack(contextId, sequence)` → Rust verdict → surface chrome.

Paused stills: UI gesture → `native-preview-scrub.refreshAt` (1 in flight + 1 queued) →
`octavius_render_frame` → generation bump + cancel → `RenderScheduler` (1 active + 8 pending,
`RENDER_OVERLOADED` beyond) → `FrameStream.send(PausedStill)` → canvas paints; the PNG mirror
is diagnostics-only.

Backpressure: bounded ring (newest wins), bounded render scheduler, scrubber coalescing,
revision throttle (33 ms lead / 120 ms trailing), rAF-coalesced mirror. The ORPV IPC channel
has no ack-based flow control (S7).

## Confirmed defects

| ID | Sev | Defect | Evidence | Minimal fix |
|---|---|---|---|---|
| PV-1 | P2 | After a manual pause the transport mirror stays `playing:true`, so paused stills / paused edits never refresh | mirror single writer `native-transport.ts:201-212,239` fed only by ticks; `playback_clock.rs:386-397,654` (pause path emits no event; `transport_pause` `state/transport.rs:275-324` emits none); pause response applied without mirror update `native-transport-driver.ts:337-350`; gates `native-preview-scrub.ts:527,365-371,487-496`; `native-preview-revision.ts:118-121,236-237,299-301`; `upload-store.ts:707` | Export `recordAppliedTransport(t)` (non-notifying) and call it at the top of `applyNativeTransport` |
| PV-2 | P3 | `octavius://preview-frame` stream subscribed by the mirror is never emitted by the shell | `native-preview.ts:132,664-734`; `preview-context.ts:8-11`; `preview_identity.rs:95-98`; real path `octavius_preview_attach_stream` | Delete the dead subscription and re-source skipped-sources from the ORPV/ack path, or re-emit; update docs |
| PV-3 | P3 | Canvas init retry leaks renderers/observers/callbacks and keeps re-initialising after success | `webgpu-preview-canvas.tsx:392-404` (interval cleared only after 5 attempts/unmount), `:210-406` re-creates without releasing previous, cleanup only last `:410-426` | Clear the retry interval on success; release previous resources at init start |
| PV-4 | P3 | Canvas unmount race: late attach re-installs authority after cleanup; detach can target wrong stream | `webgpu-preview-canvas.tsx:410-426` does not bump `initEpoch`; `:357-363` checks epoch, not `cancelled`; detach uses `boundContextId.current ?? undefined` | Bump epoch in cleanup, re-check `cancelled` after attach, detach with captured context |
| PV-5 | P3 | Unmount mid-drag can leak the global seek session (ticks suppressed app-wide) | `native-seek-session.ts:36` global; `native-transport-driver.ts:268-271`; `live-playhead.ts:181`; `timeline.tsx:412,444`, `ruler.tsx:305,343` lack cleanup vs `playhead.tsx:333-350` | `finishNativeSeekSession()` on unmount in timeline/ruler |
| PV-6 | P3 | `octavius://playback-ended` emitted with no TS consumer | `playback_clock.rs:619-643`; grep over editor src finds no listener | Subscribe in `native-transport.ts` or delete the contract claim |
| PV-7 | P3 | Request validity never invalidated on seek; ack verdicts can regress out of order | `noteRequestInvalidated` imported unused `webgpu-preview-canvas.tsx:59` (def `webgpu-preview-state.ts:141-148`); optimistic validity `:123-137` vs comment `:105-121`; fire-and-forget acks `:316-331` | Invalidate on seek/attach; apply verdicts only when not older than last applied |
| PV-8 | P3 | Device-lost handler fires after teardown, poisons global status, no recovery | `preview-blit-renderers.ts:236-238`; `webgpu-preview-canvas.tsx:423-424`; `webgpu-preview-state.ts:96-103` | Guard with init epoch/`cancelled`; re-init or leave banner without poisoning next lifetime |
| PV-9 | P3 | Execution proof attributes the PNG mirror as the monitor raster path | `native-preview-surface.tsx:138-156`; `native-execution-proof.ts:140-156` | Feed proof from ORPV admission/presentation counters |
| PV-10 | P3 | Delivery telemetry can report negative coalescing | `native-preview.ts:490-499` counts deliveries without an image; `:431-434,761-781`; `:538-547` computes `arrival − delivered` | Count only real deliveries or clamp |

## Suspected issues (recorded, not proven)

S1 resize can re-enable a disabled preview (`native-preview-driver.ts:411-435` vs `:248-250`).
S2 revision debounce lacks a preroll guard (`native-preview-revision.ts:117-121`).
S3 rAF playhead write ignores the 350 ms user-seek settle window (`live-playhead.ts:186` vs `:57-71`).
S4 WebGPU context never configured if the canvas CSS box equals the 300×150 default (`webgpu-preview-canvas.tsx:303-312`).
S5 Hidden-tab tracing accumulates one closure per frame outside the ring bound (`presentation-trace.ts:133-141`).
S6 Anchor emitted only on playing flip, not on seek/rate change as documented (`playback_clock.rs:583-605`).
S7 No ack-based flow control on ORPV (`frame_stream.rs:262`).
S8 Per-frame bind group/encoder allocation (`webgpu-preview-canvas.tsx:277-284`).
S9 Historical-preview exit can restore `last_sequence = 0` and admit queued pre-history frames (`preview-context.ts:116-150`).
S10 No runtime validation of transport numbers; `NaN` playback_rate reaches the playhead (`native-transport.ts:299-313`; `live-playhead.ts:141` vs guarded `:185`).
S11 `NATIVE_BUILD_REV` stale (`native-preview.ts:125-126`).

## Runtime evidence from this audit

- Software-decode playback of a 1.5 s two-clip timeline: 17 render underruns, 22 overruns,
  51 dropped-stale frames; playhead advanced in real time and stopped at content end.
- Six `decoder-cursor-capacity-exhausted … DEFERRED` messages with two live windows, and one
  `gpu.media-warming-timeout … layer left empty` after a 515 ms bounded wait (see XP-1 in 12).
- The hardware-decode session crashed with `0xC0000005` in `igd12dxva64.dll` right after a
  hardware-decoded window was opened (known limitation reproduced; see 07/12 XP-2).

## Test inventory (all green in the 4154-test suite)

Preview tests are extensive: ORPV admission (`preview-frame-identity`), scrub coalescing,
revision debounce, gesture refresh, drag regression, transport/anchor/seek-session contracts,
canvas attach/ack/detach, diagnostics, perf mode, geometry/quality, readback, matte staging
and parity, presentation trace. Full per-test assessment is in the auditor record.

Coverage gaps that matter:

- `native-preview-contract.test.ts` drives a fake host that emits the PNG event the real
  shell never emits (PV-2), so it can be green while the integration is dead.
- The scrubber test injects `isPlaying`; the production `getNativeTransport` gate (PV-1) is
  never exercised with a paused transport.
- Canvas retry/teardown paths (PV-3/PV-4) have no runtime canvas test.

## Known limitation (accepted, not a new finding)

D3D hardware-decoder teardown crash on `GStreamerVideoProvider::drop`
(`rust/export/crates/decoder/src/gstreamer_provider.rs:2096-2103`); the GStreamer preview
decoder is the sole video decoder with no FFmpeg fallback and fails closed on an
incomplete runtime. Software decode is stable in this audit.

## Acceptance assessment

Preview: **WORKING WITH LIMITATIONS**. Live playback, seek cancellation, stale-frame
rejection and recovery are implemented and layered; PV-1 is a real functional defect in
the paused-edit refresh path, and several lifecycle leaks remain. Hardware-decoder
shutdown is not production-safe on this machine (separate known limitation).
