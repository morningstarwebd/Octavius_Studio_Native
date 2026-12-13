# Phase 0 — Release Baseline & Defect Dependency Audit

Date: 2026-12-12. Mode: read-only audit. No source modified, nothing built/launched
for repairs, no staging/commits. Companion: `01_ISSUES_TRACKER.md`, `02_CODE_ANALYSIS.md`.

---

## 1. Current release baseline

### 1.1 Revisions and branches (verified at audit time)

| Revision | Meaning | In `codex/phase2b-color-matte` | In main checkout line |
|---|---|---|---|
| `010c4505c46699113624e41e5fad519b2baa34e3` (2026-12-11 04:49, "docs(evidence): add XP-2 WM_CLOSE shutdown helper") | **Old production EXE build commit** (see §1.3) | ancestor ✅ | ancestor ✅ |
| `a7fca5f9d3ec3d84683d968ba438b703b3bc5e23` (2026-12-12 06:40) | Phase 2A Project Name repair | parent of 2B ✅ | ancestor ✅ |
| `9b3701d93d5be878851f33bfa49a4a7c9c102685` (2026-12-12 07:29) | Phase 2B Color Matte repair | ✅ | ❌ not ancestor |
| `188b9d771cc3a355b62b121c0ae4c5dd7f3480f5` (2026-12-12 15:51) | Desktop runtime attempt report | tip ✅ | ❌ not ancestor |

Linear chain on codex branch: `…010c4505c → … → c09a46015 → a7fca5f9d → 9b3701d93 → 188b9d771`.
Codex worktree (`C:\Users\jishu\.codex\worktrees\phase2b-color-matte\…`) is tracked-clean at `188b9d771`.

Main checkout: branch renamed duringprogramme to `rename/catalogue-rebrand`, HEAD `eee9ca427`
(same commit formerly on `chore/batch-457-commits`). It contains `a7fca5f9d` but **not**
`9b3701d`/`188b9d771`. Partial Phase 2B hunks were swept into unrelated Recordly commits on
that line (picker guard `disabled={!/^#[0-9a-fA-F]{6}$/.test(color)}` present;
render-graph blue assertions present), while the core fix is **absent**:
`timeline-media-drop.ts` at HEAD contains no `matteColor` (verified). Main line is therefore
divergent and is **not** a clean release candidate.

**Recommended release-candidate source revision (Phase 0 conclusion):**
`codex/phase2b-color-matte @ 188b9d771` — the only linear revision containing both repairs
plus the runtime report, with a clean tracked tree. Caveat: it predates the main line's
235 Recordly-removal commits and the main worktree's in-progress catalogue work (§1.4).
Reconciling those lines (merge/cherry-pick strategy) is a separate, explicit integration
decision — do not silently mix them during hardening repairs.

### 1.2 Regression baselines already proven (preserve)

- Project Name: dialog → canonical state → saved file (name at line 3) → close/relaunch
  auto-restore → File→Open reopen. Automated: 4 frontend tests, typecheck, web build,
  native temp-file SaveAs/load/rename/repeat-save/reload test. Commit `a7fca5f9d`.
- Color Matte: drag carry → `details.color` → snapshot/reload → native pixel render
  `#3B82F6` (desktop export pixels (58,130,244), deviation ≤2). Automated: frontend +
  snapshot + render-graph + serialized/reloaded pixel tests, typecheck, web build. Commit `9b3701d`.
- Runtime path that works on this 8 GB machine: webpack production build served via
  `next start`; live `next dev` compile OOMs (two documented failures). Recipe in tracker handoff.

### 1.3 Old production EXE provenance (solved)

`dist/VERSION.txt`: "Octavius Studio Native 0.2.0, Build: release, Mode: full (ZIP + MSI),
Date: 2026-12-11 19:18:47, **Commit: 010c4505c**". EXE SHA-256 re-verified this audit:
`65D606EAB0E8607916A2316F28FE0CE9BE2C73F147A2F9B76D3E277196DB9876` — matches VERSION.txt/SHA256SUMS.
FileVersion/ProductVersion in EXE metadata: 0.1.0 (metadata lags package version; VERSION.txt is authoritative).
`010c4505c` (2026-12-11 04:49) predates both repairs (next morning). **Any behaviour observed
from this EXE — including historical sequence-FPS/export-FPS mismatch and long-media crashes —
cannot be attributed to current source.** Conversely, defects reproduced on the fresh
`188b9d771` diag build are current-source defects. Do not launch this EXE against original
data; keep it as a dated artifact only.

### 1.4 Working-tree inventory (preserved, unexplained changes: none unattributed)

Main checkout (`rename/catalogue-rebrand @ eee9ca427`):
- Tracked modifications: **156 files** — active catalogue/rebrand workstream
  (adopted-transitions catalog, caption templates, preset-caption, lumetri tools,
  icon registry, snapshot validator, animation catalog ≈44 editor-ui src;
  rust/export crates 57; rust/engine 16; tests 20+16; `.gitignore` 1 = this audit's
  cleanup edit). **Preserve; do not use this tree as RC until that workstream lands.**
- Untracked: **234** — docs 223 (incl. this bundle + kalakar research), specs 4, apps 3, rust 2, scripts 2.
- Ignored generated (after 2026-12-12 `.gitignore` fix): `dist/` 1,242 files / 3,381 MB,
  `gstreamer-runtime/` 778 files / 1,089 MB, `verify/integrated-*/` 43 files.

Codex worktree (`@188b9d771`): tracked tree **clean**; untracked ≈780 (runtime payloads/
build outputs, incl. real `node_modules` install replacing the former junction, `out/`, `.next/`).

### 1.5 Existing tests & UAT evidence inventory

- Frontend: 396 tracked test files in `apps/editor-ui/tests/` (wt @188b). Relevant:
  `project-name-repair`, `color-matte-drop`, `native-transport-contract`,
  `native-transport-driver-contract`, `transport-entrypoint-parity-contract`,
  `historical-transport`, `audio-transport-reanchor`, `menu-adoption(+surfaces)`,
  `export-canonicalize`, `export-formats`, `export-workspace-contract`,
  `native-export-{driver,save}-contract`, `preset-params-contract`,
  `text-template-contract`, `native-captions-contract`, `caption-*` (many),
  `track-select`, `locked-track-{authority,enforcement}`, `new-track-drop-resolver`, `clear-all-root-sequence`.
- Rust: `transport_tests.rs` (pause/step/loop/seek/rate/sync), `preview_pipeline_tests.rs`
  (engine/store agreement), `worker_clock_tests.rs` (preroll forced-start),
  `edit_ops_tests::delete_clip_command_expands_to_whole_link_group`,
  render-graph `builder_roundtrip/*`, snapshot `project_state` matte test,
  export `end_to_end_test` matte pixel test.
- UAT evidence: original project + shared cache hashes (see tracker §session context);
  diag evidence bundle in `evidence/` (logs, exported MP4, pixel frames).
  No Phase 0 test executions were run — inventory only, per audit scope.

---

## 2. Eleven-issue defect matrix

Observed-in key: **OLD** = old EXE (pre-2A/2B) / historical user use; **CUR** = reproduced or
code-confirmed on current `188b9d771` source. Root-cause key: **Confirmed** (code-level proof),
**Suspected** (mechanism identified, exact fault pending measurement), **Unresolved**.

| # | Symptom (short) | Observed-in | Root cause | Priority |
|---|---|---|---|---|
| 1 | Play/pause delayed/seemingly ignored | OLD + CUR (746–1,302 ms measured) | Confirmed mechanism, exact split unresolved | **P0** |
| 2 | Delete leaves audio or video orphan | OLD + CUR reports; live CUR trial inconclusive | Suspected (linkage timing/preservation) | **P1** |
| 3 | Adjustment+effect shrinks video to corner | CUR (user A/B, diag build) | Suspected — preview path; export exonerated | **P0** |
| 4 | Color card duplicated in Edit Effect Controls | CUR | Confirmed (no workspace gate) | P2 |
| 5 | In/Out pre-bake range/indicator doubted | CUR (screenshot) + code | Confirmed path; range exactness unresolved | **P1** |
| 6 | Razor cut imprecise/intermittent | CUR | Confirmed code mechanism (stale hover fallback) | **P1** |
| 7 | Minimized browser pill overlay | CUR (screenshot) | Confirmed (intentional pill branch; close≠destroy) | P2 |
| 8 | Text/caption presets look wrong | CUR (screenshots) | Confirmed mismatches (preview≠apply values) | P2 |
| 9 | Sequence FPS/resolution/aspect change doubted | Suspicion only; wiring CUR | Wiring confirmed; semantics/product decision open | **P1** |
| 10 | Menu options may not do their job | CUR (photos) + code audit | Confirmed miswires (subset) | P2 (Save-a-Copy slice P1) |
| 11 | Export slow; settings/format/codec doubted | OLD + CUR reports | Confirmed gaps (Queue, buffer_kb); speed unmeasured | **P0** |

### Per-issue detail (symptom → modules → tests → deps → risk → scope → acceptance)

**#1 Playback/preroll.** Modules: `preview-transport.tsx`, `timeline/header.tsx`,
`native-transport-driver.ts`, `commands/playback.rs`, `state/transport.rs`,
`playback_clock.rs`, `preview_loop/render.rs`. Existing tests: transport/preview-pipeline/
worker-clock suites + frontend transport contracts (above). Missing: toggle-during-preroll
intent test, pending-state/latency test, rapid double-toggle test. Depends: gates verification
of #6 and #10 shortcuts. Independent-fix risk: medium (state machine; keep IPC contract green).
Scope: instrument gesture→frame; honor pause-intent in preroll (`transport.rs:118-120`);
immediate pending UI. Acceptance: every command deterministic; UI never falsely shows
active/inactive; overlapping Play/Pause tests pass.

**#2 Linked delete/placement.** Modules: `upload-store.ts` (placement/link dispatch),
`engine-core/reducer.ts` DELETE_CLIP, Rust `reducer/clips.rs::delete_clips_linked`,
`delete-track-modal.tsx`, `track-headers/part_02.tsx`, split/overwrite/range paths.
Existing: Rust link-group expansion test; TS/SQLite parity implied by mirror tests.
Missing: placement→immediate-delete race test; link preservation across overwrite/slip/split/range.
Depends: #6 split parity. Risk: high if blind (TS/Rust parity + undo). Scope: capture exact
gesture first; make linkage atomic at placement (`upload-store.ts:1077` fire-and-forget);
audit link-stripping paths. Acceptance: paired delete removes both, exactly, via every entry point.

**#3 Adjustment geometry.** Modules: evaluation `clip_eval.rs`, render-graph `builder.rs`
(exonerated), GPU `composite.rs::render_adjustment` (exonerated), preview assembly
(`commands/preview.rs`, `preview_loop/render.rs`), frontend monitor draw.
Existing: builder_roundtrip suites, evaluation tests. Missing: adjustment preview-vs-export
geometry parity pixel test. Depends: shares preview snapshot assembly with #5 consumption checks.
Risk: medium (must not regress export). Scope: same-frame base/clip/adjustment comparison
(preview+export pixels) → fix responsible preview/evaluation layer only.
Acceptance: adjustment+effect geometry == clip+effect geometry, no intentional transform.

**#4 Duplicate adjustments card.** Modules: `effect-controls-inner.tsx:126-137`,
`adjustment-effects.ts`. Existing: preset-params/menu-adoption frontend tests (adjacent).
Missing: workspace-gating render test. Deps: none. Risk: low. Scope: gate/remove
`AdjustmentsSection` in Edit; keep Applied Effects + Color workspace own controls.
Acceptance: Edit Effect Controls shows each parameter once; Color workspace unchanged.

**#5 In/Out + pre-bake/cache.** Modules: `menu-bar.tsx` Render Previews,
`use-preview-render-status.ts`, `native-preview-render-client.ts`,
`preview_render/{commands,service}.rs`, `preview-render-bar.tsx`, export `snapshot.ts` range.
Existing: preview pipeline/state-cache tests (adjacent). Missing: marked-range→ready coverage
integration test; export-range probe; stale-consumption after edit test.
Depends: #9 timebase semantics (ms vs frames); #3 preview-path fix. Risk: medium
(cache chunking/stale semantics). Scope: exact-range bake or documented chunk granularity;
indicator semantics (ready=green verified in code) surfaced with labels.
Acceptance: bake covers intended range (exact or explicitly chunked), green only when ready,
export start/end == marks.

**#6 Razor precision.** Modules: `timeline-clip-interactions.ts:138-146,225-300`,
reducers' split (TS `reducer.ts:738`, Rust `reduce.rs:210`). Existing: split/reducer tests.
Missing: click-coordinate determinism test (hover-stale case), endpoint-guard test.
Depends: verification shares #1 input-latency instrumentation. Risk: low-medium.
Scope: synchronous click-frame from event+clip rect; hover visual-only. Acceptance:
cut lands at clicked frame every time, incl. immediately after pointer move.

**#7 Browser lifecycle.** Modules: `browser-agent-window.tsx:205-238,293-319`,
`workspace-visibility.ts:112-131`, `menu-bar.tsx` Window→Browser, native browser session.
Existing: browser-agent tests (inventory to confirm in repair step). Missing: minimize→restore
same-session test; close→new-session test; zero-overlay assertion.
Deps: none (no renderer path). Risk: medium (agent-owned browser work must get close event).
Scope: remove pill branch; explicit hidden/minimized/restored/destroyed states; native destroy on close.
Acceptance: minimize = zero overlay + same session on reopen; close = new session on reopen.

**#8 Text/caption presets.** Modules: `text-section.tsx:39-54,498-532`,
`adjustment-effects.ts` (snapshot path), `snapshot.ts:342-359`, caption pipeline
(`caption-template-apply.ts` — note: actively modified in main WT, coordinate!).
Existing: preset-params-contract, text-template-contract, native-captions-contract, caption-*.
Missing: preview-definition == applied-state consistency test per preset (Elegant italic,
Red Border width 2→4, Glow 1→2, Title letterSpacing — all code-confirmed mismatches).
Deps: main-WT catalogue work touches same area — sequence after that lands or coordinate.
Risk: medium (preset definitions may be user data). Scope: single authoritative preset
definition (preview and apply read the same object); explicit partial-vs-complete scope per style.
Acceptance: thumbnail == applied == preview == export for every preset, pixel-checked.

**#9 Sequence settings.** Modules: `sequence-settings-dialog.tsx`, both reducers
(`SET_SEQUENCE_SETTINGS`), `ruler.tsx`, `scene.tsx`, export `snapshot.ts`, pixel-aspect handling.
Existing: `clear-all-root-sequence` frontend test (adjacent). Missing: 30→60 fps propagation
(ruler/timecode/playhead/export), resolution/aspect preview+export geometry tests.
Depends: gates #5 range semantics and #11 fps fidelity. Risk: **high** (timebase authority;
historical FPS mismatch). Scope: first a **product decision** — clip boundaries in absolute ms
vs frame numbers, rounding/warning policy on populated timelines (Premiere allows edit;
FCP/Resolve restrict fps change with clips) — then wiring fixes. Acceptance: timeline, preview,
export all reflect new settings identically, with documented rounding.

**#10 Menus.** Modules: `menu-bar.tsx`, `menu-adoption/{catalog,actions,useMenuAdoptions}.tsx`,
`commands/project.rs`, shortcut registry. Existing: `menu-adoption(. -surfaces)` tests.
Missing: Save-a-Copy path-association test, Previous-Marker single-step test, shortcut-registry completeness.
Confirmed defects: Save a Copy re-associates `current_project_path`; Properties toast reads no
media metadata; Previous Marker double-call (`menu-bar.tsx:1045-1048`); Scale/Fill distinction unclear.
Deps: #5 (Render Previews), #2 (Delete Tracks), #1/#6 (shortcut firing). Risk: low-medium per item.
Scope: split Save Copy natively; real metadata or relabel; dedupe Previous; audit Scale/Fit/Fill;
grey unsupported honestly. Acceptance: every enabled item does its labelled job; greyed only for
correct contextual reasons. **Save-a-Copy slice is P1** (silent wrong-file saves); rest P2.

**#11 Export.** Modules: `export-presets.ts`, `use-export-workspace.ts`, `export-client.ts`,
`estimate.ts`, native `pipeline.rs`, `h264-backend/adapter.rs`, `muxer/rate_control.rs`.
Existing: export-canonicalize/formats/workspace-contract, native-export contracts, Rust e2e pixel test.
Missing: Queue-deferral test, buffer_kb backend-parity test, per-codec ffprobe fidelity matrix,
software-vs-hardware benchmark harness. Deps: #9 fps/dims semantics; #3 preview/export parity for verification.
Risk: medium-high (encoder params, queue UX contract). Scope: enqueue≠start (Resolve model);
wire or mark-unsupported `buffer_kb` per backend; ffprobe-verify codec/profile/level/GOP/fps/dims/bitrate/A-V sync.
Acceptance: files match requested settings; Queue does not render; speed benchmarked per backend
(diag `OCTAVIUS_HWACCEL=none` confound removed for measurement).

---

## 3. Shared root-cause dependency map

- **A. Transport state machine (#1)** — gates trustworthy verification of #6 (click responsiveness)
  and #10 (shortcut firing). Fix/instrument first.
- **B. Preview≠export divergence (#3, #5, partly #11)** — preview snapshot assembly is used by
  monitor, cache consumption, and export-preview. One divergence hunt, three verifications.
- **C. Timebase authority (#9 → #5, #11)** — ms-vs-frame semantics must be decided once;
  In/Out ranges, cache frames, and export fps all consume it. Historical FPS mismatch lives here.
- **D. Linkage lifecycle (#2, split part of #6)** — creation→link→split→delete metadata chain;
  TS/Rust parity required at every hop.
- **E. Persistence ownership (#10 Save-a-Copy; Phase 2A lesson)** — exactly one owner per
  canonical property/path; copy-vs-associate semantics.
- **F. Duplicate-definition pattern (#4, #8)** — preview/apply or panel/panel definitions of the
  same parameters drifting apart. Single-source definitions fix the class.
- **G. Input responsiveness under preview load (#1, #6, #2 menu trial)** — observed "Buffering
  preview…" blocking menu clicks; investigate after A instrumentation distinguishes stall vs logic.

No shared root cause is asserted beyond these traced links; symptoms were not merged without evidence.

## 4. Prioritization (P0/P1/P2)

**P0 — release-blocking:** #1 (playback trust + verification gate for everything),
#3 (rendering correctness — user-visible corruption), #11 (export = deliverable contract;
Queue misfire + ignored buffer param produce wrong output).
**P1 — integrity:** #2 (orphaned clips corrupt timelines), #9 (sequence authority underpins
#5/#11; historical mismatch), #5 (range/cache correctness), #6 (core edit precision),
#10-persistence slice (Save a Copy silent re-association risks wrong-file saves).
**P2 — consistency/UX:** #4 (duplicate UI, no data risk), #7 (browser lifecycle UX),
#8 (preset look quality), #10 remainder (menu honesty/labels).

## 5. Regression / qualification test plan

Per repair, in order: unit → state/reducer → IPC contract → native render → pixel comparison →
desktop runtime (current-source diag build) → installed-build (Gate 3) → performance benchmark (export/playback).
Adopted qualification areas (34-check programme list): project lifecycle (create/save/close/reopen,
Save As vs Copy, name persistence, interrupted-save recovery); timeline (insert/overwrite, move/trim,
razor, linked deletion, undo/redo, track add/delete); playback (play/pause, pause-in-preroll, seek/resume,
long-duration, mixed-resolution); rendering (adjustment, matte, transitions/masks, captions/text, parity);
sequence/cache (fps, resolution/aspect, in/out bake, reuse/invalidation); export (containers/codecs,
rational fps/dims, A/V sync, queue vs immediate, metadata+pixel verify); desktop release (fresh install,
launch/close, persistence after relaunch, runtime deps, clean-machine smoke).
Every check records: exact source revision + build config, project/assets, expected vs actual,
logs/screenshots, and where it passed (unit / dev build / production build / installed app).
Phase 2A + 2B results above are the first entries in this suite — preserve as regression baselines.

## 6. Recommended implementation sequence

Adopt the programme candidate order unchanged (dependencies support it):
1. **#1 Playback/preroll** — gates verification of #6/#10.
2. **#3 Adjustment preview/render** — preview-path fix reused by #5 checks.
3. **#11 Export pipeline** — needs #9 fps semantics for full verification; encoder/queue fixes themselves independent.
4. **#9→#5 Sequence then cache** — timebase decision first, then bake/coverage.
5. **#2→#6 Timeline integrity** — linkage atomicity, then razor sync-from-click (split parity).
6. **#10 (persistence slice first) + #7** — Save-a-Copy semantics, menu honesty; browser lifecycle states.
7. **#8 + #4 (+ #10 remainder)** — single-source preset definitions; workspace gating. Coordinate #8 with main WT catalogue work.
One issue at a time per the programme; each lands only with its regression tests and hash gates.

## 7. Production-release acceptance criteria (gates)

- **Gate 1 Source correctness:** root causes fixed at their proven layers; focused tests + typecheck pass.
- **Gate 2 Integration correctness:** frontend/IPC/Rust/rendering agree (incl. TS/Rust reducer parity, preview/export pixel parity).
- **Gate 3 Desktop qualification:** production build (not dev shell alone) + installed executable pass real workflows (the 34-check suite's desktop section) on current RC revision.
- **Gate 4 Release qualification:** full regression suite green, export/playback benchmarks recorded per backend, packaging from the frozen RC revision (new EXE provenance recorded in VERSION.txt with matching commit + hashes), persistence/recovery after relaunch, UAT hashes preserved, no unexplained working-tree changes.
- A build success ≠ release; a unit/native test ≠ desktop workflow; one sample project ≠ qualification.

**Phase 0 stop condition met:** baseline established, defects classified, dependencies mapped,
sequence proposed. No repairs begun. Next step only on user approval.
