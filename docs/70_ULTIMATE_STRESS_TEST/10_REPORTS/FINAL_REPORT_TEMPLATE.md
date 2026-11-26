# Final report — template

**Do not publish until the DoD in `../00_CHARTER/DEFINITION_OF_DONE.md` is satisfied.**

```markdown
# Ultimate Editor Stress Test — Final Report

Run ids: ...  UTC range: ...
Branch / HEAD: ...
Machine / OS / WebView2 / Rust / Node / ffmpeg: ...
Lane(s): TAURI (primary) / WEBFALLBACK (secondary, labelled)
Build: debug|release  Defender: ACTIVE|disabled

## 1. What was tested
40–50 real media files, total GB, codecs/resolutions/FPS; 56 tracks, ~1,200 clips,
4h30m; effects/transitions/keyframes/curves/masks/text/subtitles counts from the live census;
backend processes launched; crash and export workloads.

## 2. Headline results
Table of W1–W10 with p50/p95/p99, budget result, evidence path.

## 3. Correctness and integrity
Hash chain CK0–CK7; silent-data-loss audit verdict; negative tests N1–N7; crash tests.

## 4. Findings
P0 / P1 / P2 / P3 / Env tables with ids and evidence.

## 5. Eight-state feature list
For every feature: Implemented · Unit-tested · Contract-tested · Integration-tested ·
E2E-tested · Independently audited · Deferred · Not implemented.

## 6. Comparison to Premiere/DaVinci targets
Measured numbers only for Octavius. Competitor: measured / not measured (state which).

## 7. Limitations and untested surfaces
Explicit, prominent. Includes: no power-loss test, bounded export, web-lane gates,
Defender/debug context, any blocked phases.

## 8. Remediation priorities
Top P0/P1 items with verification run ids.

## 9. Evidence
Manifest path, raw tree path, manifest counts (artifacts, missing=0).

## 10. Sign-off
What this report does NOT prove.
```

## Final honesty check

- Every numeric claim has a raw path.
- Every "pass" has a budget ratified before the run.
- Every "not tested" is listed here, not buried.
- No file in `07_RAW/` was deleted or rewritten after capture.
- User work restored and CK0 hash verified.
