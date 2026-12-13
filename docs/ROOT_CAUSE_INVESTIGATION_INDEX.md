# Octavius Studio — Phase 1 root cause investigation

Date: 2026-12-12 (Asia/Calcutta). Investigation source revision: `c09a46015e17e8a53a7efb339ca8c28a63762b44`. Pre-installed-build candidate: `010c4505c46699113624e41e5fad519b2baa34e3` (latest commit before executable mtime); this is **not proof** of the binary's source revision. Installed executable: `C:\Program Files (x86)\OctaviusStudio\OctaviusStudio.exe`, modified 2026-12-11 19:10:12 IST. Checked-out export files changed after that build. Original UAT-001 reports and evidence remain in `C:\Users\jishu\Documents\Octavius_Independent_UAT_001\`.

Only investigation Markdown files were added. No application source, project file, cache, dependency, or installed binary was changed. The existing untracked directories recorded by `git status` were left alone.

## Findings

| Item | Observed status | RCA status | Report |
|---|---|---|---|
| DEF-UAT-01 long-media crash | Confirmed historically, 2/2 | Inconclusive; no fault stack | [RCA](rca/01_LONG_MEDIA_CRASH.md) |
| DEF-UAT-02 Color Matte | Confirmed black output | **Confirmed color-loss mechanism** | [RCA](rca/02_MATTE_ADJUSTMENT_EXPORT.md) |
| DEF-UAT-02 Adjustment Layer | Standalone black observed | Inconclusive as defect; no underlying pixels/effect | [RCA](rca/02_MATTE_ADJUSTMENT_EXPORT.md) |
| Sequence/export FPS | Confirmed 25 vs 30 mismatch | Inconclusive; missing IPC/build attribution | [RCA](rca/03_SEQUENCE_EXPORT_FPS.md) |
| DEF-UAT-06 preview cache | Generation/persistence confirmed; reuse/invalidation unresolved | Inconclusive | [RCA](rca/04_PREVIEW_CACHE.md) |
| DEF-UAT-03 project name | Confirmed historically | **Confirmed no-op callback** | [RCA](rca/05_PROJECT_NAME.md) |
| DEF-UAT-04 sequence controls | Confirmed interaction failure historically | Inconclusive | [RCA](rca/06_SEQUENCE_CONTROLS.md) |
| DEF-UAT-05 Ctrl+Z | Confirmed historically, toolbar works | Inconclusive | [RCA](rca/07_KEYBOARD_UNDO.md) |
| DEF-UAT-07 In/Out export | Full export confirmed; marks at submission unknown | Inconclusive | [RCA](rca/08_EXPORT_RANGE.md) |
| DEF-UAT-08 buffering overlay | Confirmed historically | Inconclusive | [RCA](rca/09_BUFFERING_OVERLAY.md) |
| DEF-UAT-09 drop position | Three append observations | Gap-fit append mechanism confirmed; defect contract inconclusive | [RCA](rca/10_DRAG_DROP_POSITION.md) |

The two confirmed causes are sufficient repair candidates. They are **not** authorization to implement Phase 2. The remaining investigations require the evidence listed in each report. Do not treat a reproducible symptom as a proven cause.

## Other scope

The UAT inventory touched 38 of 496 deduplicated records; 458 remain NOT TESTED. Insert/Overwrite, media +, transition drag-to-cut, edge trim and clip drag-move are unresolved, not confirmed failures. Historical toolbar Undo failure and FPS-change erasure were contradicted by UAT. High-density stress and cache benefit were not qualified.

See [reproduction results](REPRODUCTION_RESULTS.md), [architecture map](ARCHITECTURE_AND_DEPENDENCY_MAP.md), and [proposed repair sequence](PROPOSED_REPAIR_SEQUENCE.md).
