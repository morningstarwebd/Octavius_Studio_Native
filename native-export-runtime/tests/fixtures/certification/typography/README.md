# Typography Export Certification Fixture

**Status: PRODUCTION-CERTIFIED** (2026-08-22) — modulo the explicitly
documented degraded 3D capabilities and unrelated pre-existing
environment/GPU test failures.

This directory is the **regression fixture for the entire typography
exporter**: one representative project, its reference evaluation, native
render, evidence chain, and final encoded artifact.

## Regenerate

```powershell
# Native artifacts (snapshot, PNG frames, MP4, trace, capability report):
cd native-export-runtime
$env:CERTIFICATION_WRITE="1"; cargo test -p integration-tests --test certification_export_test

# TS preview references:
cd video-editor
node --import tsx scripts/generate_certification_preview.ts
```

Verify committed bytes at any time: `cargo test -p integration-tests --test certification_export_test`
(compares sha256 of every artifact against `manifest.json`).

## Certification scope

Content/timing · Layout · Word overrides · Caption karaoke · Static paint ·
Geometry · Gallery animations (IN/OUT) · Per-word entry · Stagger ·
Reveal/typewriter · Container properties · Glyph-paint materialization ·
Degraded capability handling · L2→L6 export chain

## Project contents (`project.snapshot.json`, 640×360 @30fps, 20 frames)

| Clip | Technologies exercised |
|---|---|
| Title "Certified" | gradient fill, stroke, shadow+glow layers, gallery fadeIn/fadeOut, impact/motion |
| Caption "One Two Three" | timed karaoke words, word-scoped box props (boxColor/radius/padding/border), staggered fade-in-full |
| Typewriter "TYPE" | reveal/mask wipe via golden-verified gallery engine |

Key frames: 000 (fade-in start), 008 (settled), 019 (fade-out end).

## Evidence map (property → MP4)

```
Editor value      → project.snapshot.json (+ preview/frame-*.json, TS reference)
Snapshot          → ProjectState::from_snapshot
Canonical mapping → CONTRACT.md mappings / gallery-golden.json (24,354 grid)
Evaluation        → canonical-eval.json (native L2 dynamic state per key frame)
Composition       → caption_group_box | per-word glyph paint (forensic-trace.json)
Rasterization     → native/frame-*.png
Backend           → CPU pipeline record per frame
Encoder → MP4     → final.mp4 (+ sha256 in manifest.json)
```

`capability-report.json` records IMPLEMENTED / RENDERABLE / PARITY_VERIFIED /
BEHAVIOR for every gallery preset. The 3D family (`flipEntry`/`flip`) is
recorded as DEGRADED with `parityVerified: false` — permanently.

## Certified scores at time of freezing

```
Canonical parity        71/71
Gallery golden          PASS  (1e-9 tolerance, full grid)
Caption templates       30/30
Contract tests           4/4
Evaluation lib         203/203
Editor TS suites       79/79
MP4 E2E                PASS   (L2 state + pixel chain + real mux)
Typography regressions 0
```

Architecture frozen. New editor features must plug into the existing
**technology → canonical evaluation → IR → renderer → parity → MP4 →
forensic trace** pipeline; no parallel export systems.
