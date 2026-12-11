# F-08-Audio Progress Report — Preview Audio Graph vs Offline Export Mixer Equivalence

| Field | Value |
|---|---|
| Implementation | F-08 residual investigation (audio equivalence), scoped follow-up to F-08 |
| Date | 2026-12-11 |
| Report created | 2026-12-11 15:36:24 +05:30 (IST) |
| Status | **Defect confirmed and source-fixed · Unit-tested (executed) · Not runtime-qualified** |
| Next step | Awaiting review. Alias-effect equivalence remains a separate follow-up. |

## 1. Investigation (Phase 1 only, per instruction)

Traced both audio paths from the same `project_to_audio_snapshot`:

- **Preview:** `audio_session.rs` — session built from the snapshot,
  deterministic clip order explicitly matching export summation
  (comment at create_impl), shared `ner-audio` rack/volume/fades helpers,
  live slew machinery for volume/pan.
- **Export:** `ner-audio` `render_audio` + `render_audio_streaming`
  (ClipVoice) — rack → range effects → volume (automation-aware) →
  window bound → fades, mute/solo isometric, master volume clamp 0..4.

Compared stage-by-stage. Shared: rack processing, range effects, volume
(static + keyframed automation), fades (incl. block variants), mute/solo
rules, master volume. **One stage exists in preview and nowhere in export:
static clip pan.**

## 2. Confirmed defect

Preview applies `details.pan` in both its render routes:
fallback `render_clip` (`apply_pan` after volume, before fades) and the
live worker path (`ClipPostPlan.pan` seeded from details, slewed per block).
The session API `set_clip_pan` documents the contract explicitly:
*"The static value also lands in the clip's details (**export reads it**)"*
(audio_session.rs:2845). **Export never reads it:** `apply_pan` had zero
callers in `ner-audio`'s render paths; a clip panned hard-left in preview
(with its pan persisted in `details.pan` — written by `set_clip_pan` and
by project load paths) exported dead-center. User-visible: stereo image
wrong in every export of a panned clip, silently.

Note the distinction from track pan: the workspace "stereo-tools" track
effect pan (−100..+100) rides the shared rack in both paths and was never
broken. This defect is the per-clip static balance only.

## 3. Fix (export only; preview already correct)

Mirror preview placement exactly — after volume, before window bound/fades:

- `render_audio` (reference path): `apply_pan` when `details.pan` present.
- `ClipVoice` (streaming path): new `pan` field seeded from `details.pan`
  in `ClipVoice::new`, applied in `gen_chunk` after `apply_volume_block`,
  before `apply_fades_block`. Constant-power law shared via the existing
  `automation_helpers::apply_pan`; no-op at center (0.0 default when the
  detail is absent — byte-identical output for unpanned clips).

## 4. Files changed

| File | Change |
|---|---|
| `rust/export/crates/audio/src/lib.rs` | `ClipVoice.pan` field + seeding + gen_chunk application; `render_audio` pan application; `export_applies_clip_pan_like_preview_f08` test (diffstat includes earlier EA-02 hunks in same file) |

Preview code, snapshot writers, and UI untouched.

## 5. Tests and results (attempt log)

| # | Attempt | Result |
|---|---|---|
| 1 | Trace preview vs export audio stage-by-stage | Pan divergence confirmed (documented contract vs zero export callers) |
| 2 | Implement pan in both export paths | Complete |
| 3 | `cargo test -p ner-audio clip_pan` | **1/1 pass, executed** — hard-left silences R at unity L, hard-right vice versa, streaming path pans identically |
| 4 | Full `ner-audio --lib` regression | **114/114 pass** |

**Total attempts: 4.** (One filter-string miss between attempts 3a/3b — test
name substring; no code impact.)

Test design: sine WAV fixture through the real mixer/snapshot plumbing;
channel-peak ratios vs center render (±2% tolerance for resampling);
streaming path asserted silent-right at pan −1. This pins export output to
preview's documented `apply_pan` placement/law. It does not compare against
a live preview render (no device run).

## 6. Runtime comparison evidence / unverified

No live preview-vs-export listening/null comparison was run. Unverified:
actual preview slew behaviour vs static export pan during live pan rides
(preview slews ~8 ms quanta; export renders the static end value — steady
-state equivalence, transient path differs by design); sample-accurate
alignment of pan vs fades at clip edges (order mirrored, both linear
gains — commutes); alias-effect kernel equivalence (separate follow-up).

## 7. Residual limitations

1. **Keyframed pan** (`pan` automation track): preview slews a static
   setpoint; any keyframed pan lanes would need automation plumbing —
   no such lane exists in the snapshot contract today (details.pan is
   static in both paths). Recorded, not implemented.
2. Alias-effect GPU-vs-CPU kernel equivalence remains open (separate
   investigation, per reviewer sequencing).
3. Mixer/preview float-summation order already matched by design
   (documented at session create); not re-verified by listening test.

## 8. Qualification status

**Source-fixed · Unit-tested (executed: 1/1 new + 114/114 crate) · NOT
runtime-qualified** (no live preview/export audio comparison performed;
no GPU/audio-device run). General audio parity beyond the confirmed pan
defect remains **not established** — this closes the one demonstrated
divergence only.

**Stopping here. Alias-effect investigation not started, pending review.**
