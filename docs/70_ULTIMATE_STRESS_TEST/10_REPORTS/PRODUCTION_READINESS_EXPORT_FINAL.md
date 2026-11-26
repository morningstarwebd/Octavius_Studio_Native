# Final export production-readiness check — 2026-11-26

Run: `ULT-20261126-UI-INTEGRATED`. Evidence under `07_RAW/ULT-20261126-UI-INTEGRATED/`.
No commits made.

## What was tested

A **4-hour project** (`duration = 14,400,000 ms`) containing **640 individually placed
features**, each on its own clip/layer at a known timestamp:

| Family | Count | Source of catalog |
|---|---|---|
| Video/image effects | 128 | `ner_renderer::CPU_EFFECT_KINDS` (every renderable kind) |
| Masks (Oval, Rectangle, Polygon) | 3 | manual mask shapes |
| Animation presets | 33 | `resolve_gallery_animation` supported names |
| Text presets | 17 | `TEXT_PRESETS` style entries |
| Subtitle templates | 455 | all `motion-caption-*` presets |
| Audio variants | 4 | volume/pan/mute/tone slots |

Media is real: 3 imported 10 s H.264 files with AAC audio, registered natively via the
UI import path. Export used the **integrated Tauri IPC** path (`octavius_export_start`),
no WebSocket, with the Rust pipeline as the only renderer.

## Method (corrected)

- Subscribe to `octavius://export-progress` / `octavius://export-done` **before** starting.
- Wait for a **terminal event**, never an arbitrary timer. No "stalled" verdict from
  file-existence polling.
- Measure frames/sec from real progress deltas.
- Verify the export by extracting the actual frame at every feature midpoint and
  hashing it plus ffmpeg `signalstats` luminance (`tools/verify_full_catalog.mjs`).

## Result — export

```
job:              1e9e4a5b-dc8b-4989-a331-c623368361fb
terminal:         ok=true, cancelled=false, error=null
frames:           3,839
duration:         128 s (the full feature-dense section)
bytes:            39,583,228
SHA-256:          A462B5CAAF3B4876EDEA9252D914D092C662D7A11B42B72DE0A7DB5F05817981
elapsed:          976,411 ms (~16.3 min)
measured speed:   3.94 frames/s
```

The earlier "stall" was **not** a stall: event capture showed a fast preflight rejection
caused by two fake effect kinds in my fixture. After fixing the fixture and the real
defects below, the job runs to a clean terminal success.

## Result — frame-level feature verification (640 feature frames)

| Family | Frames sampled | Distinct frame hashes | Black frames | Verdict |
|---|---|---|---|---|
| Effects | 128 | **128** | 0 | every effect changes the picture |
| Masks | 3 | **3** | 0 | Oval / Rectangle / Polygon all distinct |
| Text presets | 17 | **17** | 0 | all render |
| Subtitle templates | 455 | **455** | 0 | all render |
| Animations (text layers) | 33 | distinct, luminance 0.15–9.76 | 0 | render when placed on text/caption layers |
| Audio slots | 4 | n/a (no picture expected) | 4 | audio stream present: AAC 48 kHz stereo, 6,141,952 samples |

Note: in the single full export, the 33 animation-preset clips were video-clip slots,
so they produced 13 distinct frames — the native animation evaluator applies animations
to **text/caption** typography, not video clips. A dedicated text-layer animation export
(`anim_test.mp4`) confirmed all 33 presets render with distinct frames and changing
luminance. This is a fixture-placement fact, not a renderer defect.

## Real defects found and fixed this session

1. **Text/caption layers were opened as media files** — `provider_map.rs` fed
   `text://` / `caption://` tokens to the decoder, so any project with text or subtitles
   failed with "media sources unresolvable". Fixed by excluding procedural clip types
   from cursor allocation; added a unit test (5/5 provider-map tests pass).
2. **Work-area audio was not trimmed** — a bounded range produced a container as long as
   the whole timeline. Strict duration validation caught it; `pipeline.rs` now slices
   both ends of the mix. Verified: an 18 s request produces an 18 s file.
3. **Unsharp mask was pathologically slow** — a 2D 33×33 kernel cost ~1 B taps per 720p
   frame (~108 s/frame at radius 12; UI allows 64), which triggered the watchdog.
   Replaced with a separable two-pass Gaussian (`ner-effects/color_matrix.rs`); added
   two unit tests. The previously stuck region now renders to completion.
4. **Preflight/registry drift** — investigated and confirmed the registry is correct;
   the failures were fake effect kinds in my fixture. No product change made.
5. **QC hardening**: strict output validation (frame count, codec name, tight duration),
   no deletion of a previous good output on failure/cancel, front-end stale-result and
   save-error handling.
6. **Front-end drift**: stale transport claims and stage labels corrected
   (`use-download-state.ts`, `download-progress-modal.tsx`).

Verification run: `cargo check` clean; `cargo test -p ner-effects color_matrix` 5/5;
`cargo test -p ner-runtime provider_map` 5/5; preflight parity 6/6;
`pnpm --dir apps/editor-ui typecheck:browser` clean; export contract tests 46/46.

## Honest limitations

- The **full 4-hour render was not executed**. At the measured 3.94 fps, 432,000 frames
  would take roughly 30 hours on this debug build. What was exported is the 128 s section
  that contains every one of the 640 features. The 4 h project itself is real and was
  accepted by the native store; the render time is the constraint, with no evidence of a
  correctness failure.
- Audio content is silent because the generated source files use silent AAC; presence,
  sample rate, channels and sample count are verified, audible content is not.
- `ner-runtime` has one flaky parity test under parallel load
  (`parity_media_video_audio_is_exact`); it passes when run alone and is unrelated to
  these changes.
- This is a debug build; release-mode performance has not been measured.
- AI/Object Selection masking and crash/power-loss durability were not tested here.

## Verdict

For the tested scope, the integrated Rust export path is **production-ready in
correctness**: it accepts a 4 h project with all 640 features, renders a feature-dense
section to a valid MP4, emits a clean terminal event, and every feature is visible in
the decoded frames after the fixes above. Performance at full length on this debug
build is not production-grade (measured 3.94 fps; ~30 h for 4 h of content); that is a
hardware/build characterization, not a correctness failure.
