# Audio concurrency contract — mailbox, Lane B, tap/meters (2026-11-10)

Status: contract statement for the committed Lane B / ParamMailbox work. Verified
against the current head of `dead-code-removal-of-the-webeditor` (uncommitted).
Numbers without measurements are marked UNKNOWN — none are claimed here.

## What audio obeys, in order

1. **Lane A (ParamMailbox → live rack, per block, slewed)** — audible
   immediately at the next 128-frame block boundary. Reserved for `Continuous`
   params (see `param_mailbox::param_capability`). Keyframe lanes always own
   their parameter; mailbox never overrides.
2. **Lane B (whole-clip re-render, background thread)** — structural params
   and everything not in the Continuous whitelist. The control thread never
   renders; it enqueues, and Lane B coalesces same-clip requests, waits a
   150 ms settle, renders off the fast path, and adopts at a block boundary
   with a 64-frame equal-power crossfade (fallback-PCM swap) or an in-memory
   rack swap with a Stage E crossfade (live-eligible clip). A
   `laneb_postrender_dropped` event means a stale render arrived after a
   newer request and was dropped; `laneb_stale_dropped` means the same check
   fired *before* the render started. Both are surfaces for HUD counters.
3. **RenderedClip PCM registry** — pre-rendered, post-rack buffers for whole
   clips, swapped atomically after each re-render.

## Tap / meters / graphs — eventual consistency, by design (interim)

The `tap` reads the **RenderedClip PCM**, not the live rack. Therefore:

- Lane A edits are **audible immediately** (live rack, slewed at the block).
- Lane A edits are **invisible on tap/meters until the next RenderedClip
  refresh** (a keyframe/structural re-render, a seek, or an explicit preview
  re-render). Example: dragging a limiter `ceilingDb` is heard instantly but
  the meter/graph keeps showing the pre-swap waveform.
- Amplify-gain (`gainDb`) is **Structural** (not in the Continuous
  whitelist): `set_effect_param` enqueues a Lane B re-render, and the tap
  then reflects the change after adoption. Lane-safe kinds (limiter ceiling,
  EQ band gains, compressor thresholds, etc.) are Lane A and do not refresh
  the tap.

This is the "graphs don't match playback" complaint class. It is **known,
accepted interim behavior**, to be closed by Phase 5 (tap fed from the live
mix ring, real-time drag tracking). Until then:

- UI copy / HUD should mark re-rendering activity ("Re-rendering…" badge) so
  the lag is visible, not silent.
- Acceptance tests must never assert the tap reflects a Lane A edit before a
  refresh lands (see `tap_tracks_lane_b_rerender_of_structural_param`, which waits for the
  re-render of the structural gain effect it uses).
- If this document ever stops matching the engine, treat that as a defect.

## Supersession contract

Two independent guards, both load-bearing, each with its own counter:

| Guard | Where | Counter |
|---|---|---|
| Pre-render (not yet started) | `lane_b_main`, before `render_clip` | `laneb_stale_dropped` |
| Post-render (in-flight) | `lane_b_main`, after `render_clip` | `laneb_postrender_dropped` |

The newest same-clip request always owns the output; a stale render is never
adopted, never publishable to the fallback or replacement path, and never
increments `clip_rerenders`. A pre-render drop means no render work was
payed for; a post-render drop means the STFT/render cost was paid and
discarded — it must never reach the output.

## Mid-slew seek — consistent, verified 2026-11-10

`seek_ms` → `publish_plan` rebuilds the live plan from `prep`, which the
mailbox delivery path writes at delivery time (`write_effect_param`). The
rebuilt rack therefore starts from the **latest delivered value**, never
from a mid-slew interpolated `static_value`; in-flight slews belong to the
old rack and are dropped with it. The mailbox shadow (`latest_for_clip`) is
likewise latest-value throughout — the fallback/replacement adoption path
and the Stage E mailbox re-seed both see the same truth. Bounded
deviation vs the export path ≤ τ (≤ 15 ms) for an identical mid-gesture
snapshot; bit-exactness holds at rest and at slew boundaries.

## Fallback adoption seam (producer-side)

`pending_fallback` adoption happens at the **producer cursor**, never the
consumer position: the blend is applied to blocks produced from the producer
frame onward. (An earlier build aligned the blend to the consumer position;
that placed the 64-frame crossfade inside frames already committed to the
ring, where it could never play — the swap then sounded as a hard step.
Fixed; the seam is now verified bitwise against sampled blocks in
`lane_b_fallback_swap_crossfade_max_delta`.) `alc_shift` is 0 for
single-clip fallback chains (shift = max-latency − this-clip latency), so
pre-seam frames are byte-identical to the pre-adoption PCM.
