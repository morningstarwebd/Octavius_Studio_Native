# F-10 Progress Report — Preview Frame Delivery / IPC Pressure

| Field | Value |
|---|---|
| Implementation | F-10 (bounded follow-up; distinct from F-03 snapshot publication) |
| Date | 2026-12-11 |
| Report created | 2026-12-11 15:53:05 +05:30 (IST) |
| Status | **Source-fixed · Unit-tested (executed) · Not runtime-qualified · Not release-qualified** |
| Next step | Awaiting review. No F-11 or other finding started. |

## 1. Original finding and whether it remains valid

Original: `webgpu-preview-canvas.tsx:289–349` — JS uploads every frame and
performs two IPC operations per frame, without a coalescing mailbox.

**Still valid in substance, with two corrections from current source:**

1. The two per-frame IPC operations are `octavius_preview_fetched`
   (fire-and-forget, at receipt) and `octavius_preview_ack` (request/response,
   after upload). They are **not redundant with each other** (§4) — the
   reducible work is the *upload + ack pair per queued frame*, which F-10
   now collapses. The finding's "two IPC per frame" framing is accurate as a
   count but merging them into one operation is unsafe (§4).
2. Unbounded accumulation was already fixed Rust-side before F-10 (in-flight
   byte bound, §3). What remained missing was exactly the JS-side coalescing
   mailbox: every admitted frame the channel delivered was uploaded, even
   when a newer frame was already queued behind it.

## 2. Exact source path and line references

| Site | Location |
|---|---|
| Canvas component (F-10 change) | `apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx` (mailbox creation :307, delivery leg :344 upload / :368 ack, receipt :395+, fetched :412, receipt gate :417, offer :434, teardown clear :513) |
| New mailbox module | `apps/editor-ui/src/features/editor/player/preview-frame-mailbox.ts` (91 lines) |
| Admission gate | `apps/editor-ui/src/features/editor/player/preview-context.ts` (`evaluateFrame` :166, `noteFramePresented` :195) |
| Upload backends (unchanged) | `apps/editor-ui/src/features/editor/player/preview-blit-renderers.ts` (`upload` :313 WebGPU, :458 WebGL2) |
| Rust producer bound | `apps/desktop/src-tauri/src/frame_stream.rs` (:21–41 design doc, `MAX_INFLIGHT_BYTES_SOFT` 64 MiB :75, `MAX_INFLIGHT_BYTES_HARD` 256 MiB :78, `inflight_admit` :387, `note_ack_kind` cumulative release :303) |
| Rust delivery loop | `apps/desktop/src-tauri/src/preview_loop/delivery.rs` (`take_latest_blocking` coalescing :136, `inflight_full` pre-check :304, `send_frame_with_composition` :384, Backpressured handling :473) |
| Rust ack handlers | `apps/desktop/src-tauri/src/commands/preview_stream.rs` (`octavius_preview_fetched` :123, `octavius_preview_ack` :138) |
| Sidecar ack (exact-pair) | `apps/desktop/src-tauri/src/monitor_presentation/sidecar.rs` (`acknowledge` :69, capacity 12 / TTL 3 s) |
| Precedent pattern | `apps/editor-ui/src/features/editor/player/native-preview.ts` (one-frame buffer + rAF flush :440–511) |

## 3. Actual producer-to-consumer delivery sequence

```text
PlaybackClock → RenderWorker → PreviewRing (bounded, newest-wins)
  → DeliveryWorker (preview_loop/delivery.rs)
      take_latest_blocking()            ← coalesces burst publications
      publish-identity gate (gen/rev)   ← stale dropped before send
      deadline decision (Present/Late/Drop/Hold)
      inflight_full() pre-check         ← 64 MiB soft bound (frame_stream.rs)
      send_frame_with_composition()     ← atomic sequence + sidecar register
  → FrameStream::send_rgba_inner        ← second bound check, ORPV v2 + RGBA
  → Tauri ChannelDataIpcQueue           ← held until JS fetch
  → webgpu-preview-canvas onFrame (JS, per channel message)
      parseFrame (subarray view, no copy)
      octavius_preview_fetched          ← IPC #1, releases Rust budget at fetch
      evaluateFrame (receipt gate)
      [F-10] mailbox.offer              ← newest-wins, ≤1 pending
  → next animation frame: onDeliver
      evaluateFrame RE-check            ← generation/session fence
      r.upload (writeTexture/texSubImage enqueue + draw submit)
      octavius_preview_ack              ← IPC #2, sidecar ack + monitor verdict
```

Answers to the investigation questions:

- **Producer:** Rust preview pipeline (§ above). **Consumer:** JS canvas.
- **Every frame a separate upload?** Yes, before F-10 — each admitted channel
  message synchronously uploaded in its own callback.
- **IPC per frame:** 2 for admitted frames (fetched + ack); 1 for
  stale-rejected frames (fetched only, fired before the gate).
- **Accumulation when consumer < producer?** Bounded Rust-side: sent-but-
  unfetched/unacked bytes capped at 64 MiB soft (plus audited forgiveness:
  aged >500 ms entries, cumulative 64 MiB, hard cap 256 MiB). JS-side, queued
  channel messages each triggered a full upload when the main thread freed.
- **Older frame queued after newer available?** Yes in the Tauri queue;
  JS then uploaded them in order, painting stale frames briefly.
- **Existing backpressure/latest semantics elsewhere?** Yes, producer-side
  (ring coalescing, deadline gate, in-flight bound). The JS consumer leg was
  the missing coalescer — the same one-frame-buffer pattern already existed
  in `native-preview.ts` for the mirror path.
- **Ownership/lifetime constraints:** `pixels` is a `subarray` view on the
  message buffer; holding the pending frame retains that buffer — bounded
  at one frame by the mailbox. Upload is synchronous enqueue
  (`writeTexture` + submit / `texSubImage2D` + draw); the ack contract is
  "upload enqueue completed", not GPU completion (unchanged).

## 4. IPC operations per frame before and after

| Frame fate | Before | After F-10 |
|---|---|---|
| Received, stale-rejected at receipt | 1 fetched | 1 fetched (unchanged) |
| Received, admitted, presented (normal spaced playback) | 1 fetched + 1 upload + 1 ack | 1 fetched + 1 upload + 1 ack (deferred ≤1 vsync tick) |
| Received, admitted, superseded before presentation | 1 fetched + 1 upload + 1 ack | 1 fetched; **no upload, no ack** |

Fetches intentionally remain per-received-frame: `octavius_preview_fetched`
releases Rust in-flight budget truthfully at fetch *including for frames
that never present* (rejected/superseded), keeping sessions off the
forgiveness budget (`frame_stream.rs:82–89`). The ack is not redundant with
it: ack performs the exact-pair sidecar acknowledgement
(counters Removed/Duplicate/Unknown/Expired) and returns the native monitor
verdict (`valid_for_current_asset/request`, `monitor_presentation`) that
drives surface chrome (`preview_stream.rs:138–171`). Merging the two would
falsify sidecar accounting or lose fetched-age/forgiveness separation — a
protocol change, explicitly out of the narrow-fix boundary, and unnecessary:
the mailbox removes the redundant upload+ack pairs directly.

Superseded frames' sidecar entries (registered at Rust send) expire/evict
under the existing bounded sidecar (12 entries / 3 s TTL) and are counted by
existing counters — honest accounting, no ack is fabricated for a frame that
was never uploaded (ack semantics: "VALIDATED and SUCCESSFULLY UPLOADED").

## 5. Queue/buffer bounds and replacement semantics

- **JS mailbox:** capacity exactly 1 pending frame. Offer replaces pending;
  displaced frame reported via `onSuperseded` (trace sample closed as
  incomplete). Arrivals between animation frames collapse to the newest.
- **Tauri queue + Rust in-flight:** unchanged hard bounds (64 MiB soft /
  256 MiB hard accounting bytes; forgiveness cumulative-capped).
- **Normal playback:** frames spaced beyond one vsync present individually —
  no frames dropped in the common case, only deferred to the next tick.
- **Semantics required frames:** none. This path is real-time preview only;
  export never traverses the JS canvas. Rust-side deadline/coalescing
  already dropped preview frames under overload by design.

## 6. Generation, synchronization, ownership, teardown guarantees

- **Generation/session:** receipt gate retained; delivery leg **re-runs
  `evaluateFrame`** before upload (:327) — authority moved while pending
  (detach, historical switch, newer binding) ⇒ dropped as stale
  (`noteFrameRejectedStale`), never painted. Sequence monotonicity is
  preserved: only strictly increasing sequences are ever offered, and only
  the newest pending presents.
- **Renderer identity:** delivery requires `rendererRef.current` to still be
  the renderer captured at mailbox creation; a retry/remount can never
  receive the previous mount's pending frame.
- **Teardown:** cleanup clears the mailbox (cancels the scheduled rAF,
  returns the dropped frame for trace accounting, :513–514) before detach
  and renderer destroy; the effect `cancelled` flag is a second fence in
  `onDeliver`.
- **Resolution/surface change:** pending frame carries its own `w/h`;
  upload recreates the texture on size mismatch (existing renderer logic);
  blit uniforms are computed at delivery from current canvas/refs, so a
  display-mode change during the pending window applies to the presented
  frame.
- **Synchronization:** upload remains a synchronous enqueue on the JS main
  thread; ack still issued only after successful `r.upload` (existing
  contract test asserts this ordering and passes). No async upload path
  introduced.

## 7. Exact files changed

| File | Change |
|---|---|
| `apps/editor-ui/src/features/editor/player/preview-frame-mailbox.ts` | **New** (91 lines): `createLatestFrameMailbox`, `rafFrameScheduler` (rAF + synchronous fallback when rAF absent) |
| `apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx` | Mailbox wiring: creation with delivery leg (:307), `onFrame` reduced to receipt+offer (:434), teardown clear (:513), header note. Upload/ack/error block moved verbatim into `onDeliver` |
| `apps/editor-ui/tests/preview-frame-mailbox.test.ts` | **New**: 9 executed tests (below) |

No Rust changes. No IPC protocol changes. F-03 publication, playback clock,
decoder, export, shaders, F-08 alias routing, audio: untouched.
Note: canvas file is 530 lines post-change (471 before) — the >400-line
state pre-dates F-10 (grandfathered); F-10 kept the growth net-small by
extracting the mailbox into its own module rather than growing the closure.

## 8. Focused tests and execution status

| # | Attempt | Result |
|---|---|---|
| 1 | Trace producer→consumer (Rust ring/delivery/in-flight bound, sidecar, canvas, gate, renderers) | Finding confirmed in part (§1); JS mailbox identified as the missing coalescer |
| 2 | Implement mailbox module + canvas wiring | Complete |
| 3 | `node --import tsx --test tests/preview-frame-mailbox.test.ts tests/webgpu-preview-contract.test.ts tests/preview-frame-identity.test.ts` | 33/33 executed, pass (new mailbox tests 8 at that point + existing contracts, incl. upload-before-ack ordering) |
| 4 | `tests/playback-diagnostics.test.ts tests/native-preview-shared-contract.test.ts tests/native-execution-proof.test.ts` | 33/33 executed, pass |
| 5 | `tsc --noEmit` (editor-ui) | Clean (exit 0) |
| 6 | Biome check on changed files | New files formatted clean; canvas format drift is pre-existing (untouched lines) — deliberately not reformatted |
| 7 | Re-run mailbox + contract + identity + diagnostics after formatting | 40/40 executed, pass |

New regression coverage (`preview-frame-mailbox.test.ts`, all executed):
normal single-frame path (delivers once per tick, in order, no wedge);
producer-faster-than-consumer burst (5 offers → newest only, superseded
reported in order); bounded pending work (100 offers → 99 superseded,
1 retained); teardown while pending (`clear()` cancels scheduler, returns
dropped frame, later tick delivers nothing); resolution change while
pending (newest dimensions win); rAF-absent synchronous fallback; plus
three composed tests against the **real** `preview-context` gate:
generation/context change while pending (re-gated at delivery, never
presented), authority cleared while pending, and burst ordering under the
gate (older sequences stay rejected after the newest presents).

**Executed, not merely compiled:** all 40 tests above ran under node:test.

## 9. Remaining risks and unverified runtime behavior

1. **rAF deferral adds ≤1 vsync of presentation latency** (≤16.7 ms @60 Hz).
   Intentional trade for burst coalescing; not measured in the live shell.
2. **Hidden/occluded webview:** rAF may stall while the window is hidden;
   a pending frame then presents on the next tick after visibility returns
   (or is superseded/dropped by then). No timer fallback added (keeps the
   push-only, arrival-scheduled contract of the native-preview precedent).
3. **Scrub/pause feel:** paused-still frames now present at the next rAF
   rather than synchronously in the channel callback. Expected imperceptible
   at display refresh, unverified by eye in the live shell.
4. **Sidecar eviction counters** will rise under sustained consumer overload
   (superseded entries expire rather than ack) — visible in existing
   presentation diagnostics; no counter semantics changed.
5. **Presented-vs-admitted diagnostics divergence** under overload is new
   but honest: `noteFrameAdmitted` counts receipts, `notePresented` counts
   uploads. Trace samples for superseded frames close as incomplete.
6. No live-shell playback, scrub, resize, or teardown run was performed;
   WebGPU/WebGL2 backends were not exercised at runtime for this change.

## 10. Qualification status

| Label | Status |
|---|---|
| Source-fixed | **Yes** — one-frame latest-wins mailbox; upload+ack only for presented frames |
| Unit-tested | **Executed** — 9 new mailbox tests + 31 existing contract/identity/diagnostics tests pass; `tsc --noEmit` clean |
| Runtime-qualified | **No** — no live-shell playback/presentation verification |
| Release-qualified | **No** |

**Stopping here. No further finding started, pending review.**
