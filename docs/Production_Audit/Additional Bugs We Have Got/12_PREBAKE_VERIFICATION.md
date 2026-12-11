# PRG-06 Pre-Bake / Render-Cache Verification (UAT-campaign continuation)

**Overall: PARTIAL.** Generation + durable commit proven; playback consumption unproven; invalidation gap observed; strip semantics inconclusive.

## Environment
Installed app; cache at `%LOCALAPPDATA%\OctaviusStudio\cache\preview-render\v1\` (index.json + artifacts/<seq>/<profile16>/<dep16>_<start>_<end>.mp4). Read-only index analysis via python.

## Test 1 — Initial bake: PASS (generation + commit)
- Text timeline (25 s, 5 clips): Sequence▸Render Previews In-to-Out committed 13 new ready segments (frames 0–750, 60 f chunks, expected==encoded, SHA-256 in manifest). Index 295→308.
- Full index at campaign end: 641 segments, all `ready`, single sequenceId, profiles: d4efaa76 (320×240@25, 332 segs, 50 f chunks — clip663 timeline auto-baked during buffering), 04ea58d5 (1280×720, 288 segs — vd6s-era), 1281b6fd (20 segs), 0c8b762e (1 seg, 648×486).

## Test 2 — Cache-key matching & consumption: INCONCLUSIVE (negative evidence)
- Played baked ranges extensively (looping text playback; vd6s/clip663 playback): index count did not grow during text playback; **`lastAccessedUnixMs` never exceeded `committedAtUnixMs` for any segment** in any session, including after graceful exit (index mtime unchanged at exit) and after restart.
- Either hits are in-memory-only (never persisted) or playback never hits the index. Smooth playback was NOT counted as hit evidence.

## Test 3 — Seeking/partial: PARTIAL
Seeks land correctly across baked/unbaked boundaries (clip663↔vd6s↔adjustment↔matte); Program frames correspond. Screenshot capture intermittently hung during playback (>180 s), limiting frame-change evidence. One post-restart sample showed apparently frozen playhead readout — inconclusive, not classified.

## Test 4 — Persistence: PASS (artifacts)
Graceful restart: all artifacts + index intact; project restored; playback resumed. Reuse-after-restart inherits Test 2 inconclusive status.

## Test 5 — Invalidation: FAIL-ish (gap observed)
After split@27 s + Levels + duplicates + caption edits, explicit Render Previews (UIA-invoked, confirmed) produced **zero** new segments in 45 s+30 s polls (count frozen 641, newest commit unchanged). UI/index treated the range as ready despite scene changes — stale-ready behavior consistent with the historical key-mismatch concern. (Alternative: bake queued silently >75 s — CPU idle observed, so no-op is the better-supported reading.)

## Test 6 — Profile mismatch: PARTIAL
FPS 30→25 created a new profile (d4efaa76, 320×240@25) whose chunks auto-committed during buffering; strip/index coexisted across 4 profiles without error. Deliberate mismatch playback (bake@25 → play@30) not completed (FPS increment input inert, DEF-UAT-04).

## Test 7 — Cancellation: NOT TESTED
No bake was running when cancellation was attempted (bake no-ops on ready ranges); Cancel Preview Render menu item exists. Partial-artifact correctness therefore unverified this campaign. Prior-session evidence (PRG-06 historical notes) reported cancellation reaches terminal state without leftover artifacts — not re-verified here.

## Strip colors (green/yellow/red) — measured
- Pixel analysis of ruler strip row: text timeline post-bake segments measure **teal (28,189,135)/(16,185,129)** alternating with **olive (137,173,73)** per 2 s chunk — not uniform green.
- Clip663@25 timeline (332 ready index segments): **no saturated strip pixels detected** at fit zoom (dark uniform).
- Work-area (in/out) bar renders orange separately.
- Interpretation (inconclusive): strip segments encode per-chunk lookup state for the *current* profile/dependency — teal when hit-ready, olive/yellow when present-but-not-hit/partial, dark when absent. The sponsor's "always yellow, never green" on their file is consistent with lookup keys never matching committed artifacts for that timeline. Exact semantics could not be established from black-box evidence alone; the mismatch between strip state, index presence (641 ready), and zero recorded accesses is itself the finding (DEF-UAT-06).

## Smoothness (A/B/C) — INCONCLUSIVE
Baseline vs post-bake vs post-restart playhead-advance measured only at ≈realtime on trivial/testsrc content; no frame-interval telemetry exposed; vd6s (AV1 SW) playback slows export-class rendering (~20 fps render) but preview consumed via buffering chunks. No measurable bake benefit isolated. See 07_PERFORMANCE_BASELINE.md.
