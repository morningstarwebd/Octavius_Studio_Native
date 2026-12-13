# Phase 4 — Sequence Settings (Issue #9): Stage A Read-Only Audit + Stage B Repair Proposal

Date: 2026-12-13. Auditor: OpenCode.
Baseline: `0235a0eb2` (codex/phase2b-color-matte, after Phase 3 desktop gate).
HEAD verified at audit start: `0235a0eb2b42f6bf6844980653af9e22d75c63c7`, tracked
tree clean; 780 pre-existing untracked entries (778 `gstreamer-runtime/`
binaries + 2 docs) preserved untouched. UAT `8814C4F0…` and real cache
`2329071A…` verified intact.
**Stage A was strictly read-only: no source edits, no builds, no launches.**
This document is the Stage A evidence map plus the Stage B proposal.
**No repair is implemented. Awaiting approval before any implementation.**

Strict exclusions honoured: hardware encoder selection, preview-renderer
waiting status, workspace source-metadata staleness (noted only where it
bounds a finding), other Phase 3 observations.

## 1. Dependency map

### 1.1 Definitions (two languages, one wire shape)

| Thing | Rust | TypeScript |
| --- | --- | --- |
| Sequence | `rust/engine/crates/octavius-core/src/model.rs:283-301` — `id, name, duration:f64 (req), fps:f64 (req), canvas{width,height:u32} (req), trackIds, background`, optional `timebase{num,den:u32}`, optional `pixelAspect{num,den:u32}` | `apps/editor-ui/src/features/editor/engine/engine-core/types/part_01.ts:135-149` — same fields; `timebase?`/`pixelAspect?` optional |
| Rational type | `SequenceTimebase` `timebase.rs:5-10`; `new` rejects zeros, `canonical` gcd-reduces (`timebase.rs:13-30`); preset derivation `derive_timebase_from_fps` (12 presets, `LegacyAmbiguousRate` otherwise, `timebase.rs:60-84`) | `Rational` in `settings/sequence-settings-model.ts:15-18`; `canonicalRational` gcd (`:93-96`); `rationalFromFpsInput` preset-snap ≤0.0005 else continued-fraction else reject (`:103-144`) |
| FrameRate (distinct) | `time.rs:114-119` i64 pair; `from_f64` preset-snap else millihertz (`time.rs:140-159`); `Default` = 24000/1001 (`time.rs:121-125`) | — (ad-hoc pairs per site, §4) |
| Creation defaults | `Sequence::empty` / `create_empty_project`: 1080×1920 @30fps, timebase 30/1, PAR 1:1, duration 10000 ms (`model.rs:311-327,1185-1204`) | `createEmptyProject`/`createEmptySequence`: identical 1080×1920 @30, 30/1, 1:1, 10000 ms (`factories.ts:25-35,157-170`); `DEFAULT_SEQUENCE_SETTINGS` (`sequence-settings-model.ts:77-82`, no duration field) |

### 1.2 State owners

- **TS in-process owner:** singleton `EngineStore` (`engine-core/store.ts:260,657`);
  reducer cases `SET_CANVAS`/`SET_FPS`/`SET_SEQUENCE_SETTINGS`
  (`engine-core/reducer.ts:1635-1682`). React goes through
  `useEngineDispatch`; some legacy paths dispatch directly.
- **Rust in-process owner:** `octavius-core` `Project` + reducer
  (`reducer/reduce.rs:498-535`, duration helpers `reducer/helpers.rs:205-215`),
  reached via Tauri commands/shims in `octavius-app`.
- **VCS owner:** `SequenceAdapter` (`octavius-vcs/src/adapter/sequence.rs:66-79`,
  factory-registered `adapter/mod.rs:85`), schema `SEQUENCE_SCHEMA`
  (`sequence.rs:21-64`). Registry enforces single ownership per path
  (`adapter/registry.rs:73-99`) — but ownership covers only 7 of 10 fields (§3, D4).
- **Persistence:** `.octavius` file = bare/enveloped `Project` JSON
  (`octavius-format/src/lib.rs:113-122,212-222`; schema const 1, `MIGRATIONS=&[]`);
  TS localStorage autosave `acs_project_v1` verbatim (`layout/editor-storage.ts:96-124,182-347`);
  VCS snapshots = canonical sorted JSON incl. both `fps` and `timebase`
  (`octavius-vcs/src/canonical.rs:68-79`), no normalization before hashing.

### 1.3 Mutation paths (complete inventory)

Canonical (joint, rational-authoritative):
- TS dialog `settings/sequence-settings-dialog.tsx` → `setSequenceSettings`
  (`engine/commands/part_02.ts:182-191`) → reducer writes canvas + derived
  float `fps` + `timebase` + `pixelAspect` (`reducer.ts:1665-1682`).
- Rust mirror `SetSequenceSettings` (`commands.rs:303-315`, factory
  `:1002-1018`, reducer `reduce.rs:512-535`) — same four writes.

Legacy float-only (write `fps` and/or `canvas`, **never** `timebase`/`pixelAspect`):
- Menu-adoption Project Settings dialog confirm
  (`menu-adoption/adoption-dialogs.tsx:71-77`) and New Project/Sequence
  (`:53-62`, via `CLEAR_ALL` which preserves the *previous* root sequence
  settings, `reducer.ts:705-735`).
- Routing: adopted catalogue replaces the Sequence-menu row
  (`menu-adoption/catalog.ts:171-176`); handler `sequence.settings` opens the
  legacy dialog (`menu-adoption/useMenuAdoptions.tsx:246-248`, verified).
  File-menu Project Settings also routes legacy (`:150-152`).
- First-clip upload auto-stamp (`store/upload-store.ts:437-451`); upload-insert
  duration extension (`:736-774`, only TS stored-duration writer);
  AI tools `set_canvas_size`/`set_fps` ints (`ai/tools/sequence-tools.ts:16-42`);
  audio-workspace Frame-grid select (`audio-editor-toolbar.tsx:276-286`);
  navbar Resize popover (`navbar.tsx:707-710`); agenting aspect pick;
  recordly ingest; legacy-state-adapter verbatim import
  (`engine/legacy-state-adapter.ts:154-170,466-503`).
- Rust mirror: `SetFps` writes float only (`reduce.rs:506-511`), factory
  clamps [1,120] (`commands.rs:995-997`), raw command bypasses clamp.
- Duration writers (Rust): add/overwrite clips grow-only `max()`
  (`reduce.rs:128-160`); delete path overwrites via
  `refresh_sequence_duration` (`helpers.rs:205-215`, called `reducer/clips.rs:296`);
  history internal setter (`history.rs:476-481`). TS reducer never maintains
  stored duration.

### 1.4 Consumers (who reads which authority)

| Consumer | Reads | Evidence |
| --- | --- | --- |
| TS timeline/ruler/playhead/timecode/snap/trim | float `fps` via `selectFps` (`selectors/part_01.ts:404-407`, fallback 30) | many sites (§3 D1) |
| Canonical dialogs | rational `timebase` via `selectTimebase` | `sequence-settings-dialog.tsx:65-67` |
| TS export snapshot | `timebase`→pair else millihertz float; frames floor/ceil; wire `durationMs` = **stored** | `render/export/snapshot.ts:62-112,505` |
| Export workspace | config float `frameRate` only; source `fpsNum/den` computed then ignored | `export-client.ts:96-120,128` |
| WS native adapter | float only, `fps = Math.round(snapshot.fps)`; pair dropped in `convertSnapshot` | `native-export-adapter/part_02.ts:55-72,347` (verified) |
| Tauri export boundary | explicit pair > config float-derived > int; sequence timebase only for historical overrides | `commands/export.rs:769-800` (verified) |
| Rust preview clock | rational `select_frame_rate` (fallback `FrameRate::from_f64`, missing→24/1) | `selectors.rs:184-193`, `playback.rs:130-132` |
| Rust scene evaluation | **float only** `scene_fps` (timebase ignored), canvas fallback 1920×1080, duration stored ??10000 | `octavius-playback/src/scene/projection.rs:42-63,314-317` |
| Rust preview render | frame keys rational; evaluation float — divergence documented in-code | `preview_pipeline/render.rs:19-21,98-135` |
| Connector (EDL/FCPXML) | float only; NTSC snap 23.976/29.97 only; PAR hardcoded square; duration from `snapshot.durationMs` | `connector/src/utils/time.ts:3-34`, `writers/xmeml-writer.ts:31-34,196` |
| PAR consumers | dialogs only; preview hardcodes square pixels | `preview-blit-renderers.ts:48` (verified), `preview-geometry.ts:66-83` |

### 1.5 Persistence & restoration

- File load (Rust): serde requires `fps/canvas/duration` (missing → decode
  failure, no fallback); `timebase`/`pixelAspect` optional→`None`;
  `octavius-format` performs **no** sequence migration (transitions only);
  unknown fields ignored. VCS v1→v2 migration materialises timebase from
  preset fps only when absent, else ledger entry `ambiguous_rates`
  (`migration/v1_to_v2.rs:147-158`).
- TS load: localStorage and `LOAD_PROJECT` pass sequence fields **verbatim**
  (no clamp/coerce/finiteness checks); selector fallbacks mask some values
  at read time (canvas →1080×1920, fps→30, timebase legacy→`{round(fps*1000),1000}`
  unreduced, `part_01.ts:404-445`). Export snapshot masks only nullish canvas.
- Save paths: TS never serialises `.octavius`; native owns file write
  (`bridge/native-persistence-client.ts:153-180`).

## 2. Confirmed defects (Stage B input — none fixed yet)

Severity = data-integrity impact first, then visible divergence.

### D1 — Dual frame-rate authority desync (fps float vs timebase rational) · High
Root cause: two persisted representations with independent writers (§1.3).
Legacy writers update float only; `timebase` wins for rational readers,
float wins for timeline/scene readers. Concrete: Sequence-menu “Sequence
Settings…” opens the legacy dialog (`useMenuAdoptions.tsx:246-248` →
`adoption-dialogs.tsx:72-73` setCanvas+setFps); setting 60 fps there leaves
`timebase` at 30/1 — timeline runs 60, export snapshot renders 30/1, and
reopening the canonical dialog shows 30 and Apply would silently revert.
Rust `SetFps` (`reduce.rs:506-511`) has the identical desync. No validation
anywhere checks `fps ≈ num/den`.

### D2 — Canonical write path performs no validation (dead validators) · High
`validate_sequence_settings` (Rust, `settings_validation.rs:13-58`) and
`validateSequenceSettings` (TS, `sequence-settings-model.ts:178-216`) exist
with identical limits (canvas side ≤16384, area ≤33,177,600, fps ≤1000,
PAR 1..1000) — but the Rust validator has **zero production callers**
(verified: definition + tests only), the TS validator gates only the
canonical dialog's Apply, and both reducers accept anything: TS stores
`timebase:{num,0}` verbatim while keeping old fps (`reducer.ts:1676-1677`,
verified); Rust stores `fps=inf` on `fps_den=0` (`reduce.rs:525`), caught
only later by the VCS finite gate. Factory comments claim validation that
the code does not perform (`commands.rs:1000` vs `:1010-1017`).

### D3 — Menu routing split-brain (same labels, different authorities) · Medium
Adopted catalogue replaces Sequence-menu “Sequence Settings…” with the
legacy float dialog (`catalog.ts:171-176`); File menu retains canonical
entry and a second read-only “Project Settings…”, while adopted File
“Project Settings” (no ellipsis) survives dedupe and routes legacy.
Verified routing above. Users cannot predict which authority edits fps.

### D4 — VCS sequence ownership gaps · Medium-High (data integrity)
`SequenceAdapter` owns id/name/fps/duration/track_ids/timebase.{num,den}
only. `canvas` is read into payloads but unowned (whole-object conflicts,
never `sequence.canvas` at adapter level); `background`/`pixelAspect` are
absent from adapter read entirely and reset to black/`None` for newly
written sequences (`adapter/sequence.rs:81-95,234-282`). Adapter write
invents timebase 30/1 from partial payloads (`:249-250`). Project merge
merges `fps` and `timebase` as independent scalars (inconsistent pairs
possible, `merge/mod.rs:125-149`); `resolve_scope` can resolve `fps`
alone (`merge/resolve_scope.rs:151-155`). Duplicated advisory vs
authoritative schemas already diverge on `sequence.duration` temporal typing.

### D5 — Duration has four competing definitions · Medium
Stored `seq.duration` (creation 10000; Rust max-grow vs overwrite-shrink to
0 on last-clip delete; TS write-once + upload-extend) vs derived natural
end (max `display.to`: TS `selectDuration`, Rust `select_duration` ignores
stored entirely) vs workspace `max(stored, natural)` vs playback
`stored ?? 10000`. Export snapshot computes frames from derived/marked
range but publishes stored `durationMs`; connector then derives sequence
duration from that stale field. Playhead clamping can obey stale-short
stored duration (`factories.ts:208-222`).

### D6 — Canvas/duration/fps default pluralism · Medium
Missing/zero canvas resolves to 1080×1920 (TS selector, creation defaults),
1920×1080 (Rust playback `scene_canvas`, workspace defaults, legacy
drafts), `(0,0)` (Rust core `select_canvas`), or 16:9 (preview sizing) —
depending on consumer. Missing/invalid rate resolves to 30.0 float,
24/1 rational, 30/1 canonical, or `FrameRate::default()` 24000/1001.
Empty-timeline duration resolves to 10000 ms (TS/playback), 0 (Rust core
selector), or stored value. No single "unknown sequence settings" contract.

### D7 — Export frame-rate derivation diverges per route · Medium-High
Five derivations (§1.4): TS snapshot millihertz without preset snap
(23.976 fps-only → 2997/125, not 24000/1001); workspace float-chain
ignoring exact source pair, invalid→24/1; Tauri adapter frames→ms f64
round-trip; WS adapter drops the pair and `Math.round`s fps (23.976
encodes as 24/1 while frame total was computed at 24000/1001 — verified
`part_02.ts:55-72,347`); connector rounds NTSC to ints and mishandles
59.94. Invalid-rate fallbacks differ (24/1 vs 30/1 vs 30.0). Same
sequence can export at different rates/frame counts by route.

### D8 — Non-canonical rationals persisted · Low-Medium
Neither reducer nor adapter gcd-canonicalises on write (`48/2` persists,
conflicts as divergent vs `24/1`); TS legacy derivation yields unreduced
`{30000,1000}` for 30 fps, breaking exact-equality preset matching.

### D9 — Pixel aspect is write-only downstream · Low-Medium
Canonical dialog writes PAR; preview hardcodes square pixels
(`preview-blit-renderers.ts:48`, verified); export snapshot type has no
PAR; connector hardcodes square. Non-square PAR set today affects only
dialog display. Either wire it through preview+export or remove the
affordance — a product decision, not a silent fix.

### D10 — Load paths accept malformed sequence settings · Medium
TS storage/file load performs zero sequence normalization (fps 0, canvas
0×0, timebase den 0, missing fields load as-is; masked unevenly later).
Rust serde hard-fails on missing required fields (no fixture test pins
this) and accepts zero timebase/PAR until adapter validation. Policy
needed: explicit reject-vs-repair-at-load, never silent masking.

### D11 — Bounds inconsistency for fps · Low
Factory clamp [1,120] (TS+Rust), validator ceiling 1000, raw commands and
VCS adapter unbounded above (fps >0 only; NaN passes adapter `<=0` check,
caught only by finite gate). One value, three behaviours by entry point.

## 3. Hypotheses (not confirmed — require targeted reproduction in Stage B planning)

- **H1 (excluded observation, boundary only):** Phase 3's stale
  1080×1920/10 s workspace metadata plausibly stems from config/source
  initialisation racing project hydration. The 1080×1920/10 s values match
  creation defaults exactly, which supports — but does not prove — the
  pre-hydration-read explanation. Out of Phase 4 scope; recorded so the
  default-pluralism fix (D6) is not mistaken for its cure.
- **H2:** `Sequence::fps_f64()` (`model.rs:351-358`) is dead code
  (no callers found in rust/engine). Confirm across the full workspace
  before removal in any repair.
- **H3:** Stored `seq.duration` may be load-bearing for VCS temporal
  semantics (`core_schema.rs:130-134` Duration/CommonTimeline), so
  retiring it (D5 fix) may need a migration-aware design rather than a
  plain deletion.

## 4. Existing test coverage (summary) and gaps

Covered well: canonical dialog validation/presets/Apply (TS
`settings-system.test.ts`), rational preset derivation + persistence
round-trips (Rust `timebase_persistence.rs`, `settings_validation.rs`
tests), v1→v2 migration incl. ambiguous-rate ledger, merge conflicts for
canvas/timebase divergence, subscription/wire shape of
`SET_SEQUENCE_SETTINGS`, frame-time exactness at fractional rates in
export/playback units.

Missing (each maps to a defect above):
- No test that legacy `setFps`/`SetFps` desyncs `timebase` (existing
  clear-all/project-name tests assert fps only — they entrench D1).
- No reducer-level hostile-value tests (den=0, canvas 0/huge, PAR 0,
  fps inf/NaN) in TS or Rust; hostile tests hit only the dead validators.
- No fps↔timebase consistency test anywhere (core, adapter, merge).
- No menu-routing test distinguishing canonical vs legacy dialog targets.
- No load-normalization tests for malformed/legacy sequence JSON (TS
  storage load; Rust missing-required-field behaviour unpinned).
- No cross-route export-rate tests (snapshot millihertz vs workspace vs
  WS-adapter rounding vs connector NTSC), no 59.94 connector case, no
  snapshot-independence test for fps pair through WS adapter.
- No PAR round-trip through VCS adapter; no background adapter round-trip.
- No unified missing/empty-sequence contract test (defaults pluralism D6);
  no duration-semantics pinning test (stored vs derived across consumers).

## 5. Proposed repair plan (Stage B — for approval, NOT implemented)

Order respects data-integrity first; each step lands with its regression
tests, desktop-verified in the diag build.

- **P0-1 (D1+D3) Single writer authority.** Route every legacy writer
  (menu-adoption dialogs, upload auto-stamp, AI tools, audio toolbar,
  navbar/agenting/recordly canvas writes, legacy-state-adapter) through a
  joint update that derives the counterpart representation (float→rational
  via the existing preset/continued-fraction derivation, rejecting
  unrepresentable rates explicitly). Retire or repoint the legacy
  Sequence-menu dialog to the canonical one. Rust `SetFps` either derives
  timebase or is removed in favour of `SetSequenceSettings`.
  Tests: per-writer desync regressions (set 23.976/59.94 via each path →
  dialog, timeline, snapshot, and export all agree).
- **P0-2 (D2+D11) Wire validation at the reducers.** Call the existing
  validators inside TS+Rust `SET_SEQUENCE_SETTINGS` handling and fail
  closed (reject command, state untouched, named error surfaced).
  Unify fps bounds (choose one ceiling; factory clamp removed or made
  identical). Tests: hostile payloads at reducer level (den=0, num=0,
  canvas 0/huge/overflow, PAR 0/huge, fps inf/NaN) in both languages.
- **P1-1 (D7) One export rate derivation.** Honour the exact pair
  end-to-end: workspace uses source `fpsNum/fpsDen` (not float chain);
  WS adapter carries the pair (snapshot type + submit), connector
  gains rational timebase incl. 59.94; single invalid-rate fallback.
  Tests: fps-only 23.976 and timebase 24000/1001 produce identical frame
  counts/rates on every route; ffprobe r_frame_rate on desktop exports.
- **P1-2 (D5) Duration authority decision.** Adopt derived natural-end
  as the single duration authority (stored field becomes derived-on-write
  cache or is removed with migration care per H3). Align snapshot
  `durationMs`, workspace range, playhead clamp, connector.
  Tests: trim/delete/extend sequences keep one duration everywhere.
- **P2-1 (D4) VCS ownership completion.** Add `canvas`/`background`/
  `pixelAspect` to adapter schema+read+write; stop inventing timebase on
  partial payloads; make merge/resolve treat fps+timebase as one atomic
  rate value. Tests: PAR/background round-trip, partial-payload rejection,
  atomic rate resolution.
- **P2-2 (D6+D10) Defaults + load policy.** One documented fallback
  table for missing sequence/settings at load (reject vs repair-with-
  ledger, never silent); apply identically in TS load, Rust decode,
  selectors, playback, workspace. Tests: malformed/legacy fixtures.
- **P2-3 (D8) Canonicalise rationals on write** (gcd at reducer/adapter
  boundaries). Tests: 48/2 ≡ 24/1 merge-equality, preset display.
- **Decision needed (D9):** wire PAR through preview+export, or remove
  the PAR affordance from the canonical dialog until supported. No
  silent middle state.

**Desktop acceptance criteria (per repair, diag build):** set 23.976 via
Sequence menu → canonical dialog reopens showing 24000/1001, timeline
timecode/snapping at 23.976, export file probes `avg_frame_rate=24000/1001`
with exact frame count; canvas change via any path reflects identically in
preview, timeline, and export output geometry; malformed fixture
(den=0) is rejected by name with the open project unchanged (hash-verified);
empty project shows one consistent default canvas/fps/duration in every
consumer.

## 6. Exclusions & preservation statement

No hardware-encoder, preview-status, source-metadata-staleness, or other
Phase 3 observation work is proposed above. This stage made no source
edits, builds, or launches; tracked state remains exactly the verified
baseline. Implementation awaits explicit approval of D1–D11 dispositions
(including the D5/D9 product decisions).

## 7. P0 implementation record (D1/D2/D8/D11) — 2026-12-13

Approved with amendments (PAR preserved end-to-end (Decision A); duration
schema decision deferred pending H3/consumer investigation (Decision B);
D4 designed alongside D1; order P0→P1→P2 with stop after each group).
Discrepancy check vs the audit: none blocking — D3 routing moves to P2 per
the approved order; load-boundary validation (D10) remains P2, so P0 wires
validation at reducers/factories only.

Implemented in `382a14d9f` (`fix(sequence): atomic validated fps/timebase
writes with unified bounds`, 8 files, +254/−27):

- **D1 joint boundary.** TS `SET_FPS` now derives the exact rational
  (`rationalFromFpsInput`: preset snap, else continued fraction) and writes
  `fps`+`timebase` atomically; invalid input leaves state untouched.
  Rust `SetFps` mirrors this via `FrameRate::from_f64` (pre-validated, so
  its invalid-input fallback is unreachable) + gcd canonicalisation.
  Both factories (`setFps`/`set_fps`) no longer clamp.
- **D2 production validation.** TS reducer validates `SET_CANVAS`
  (positive ints, side ≤16384, area ≤33,177,600) and
  `SET_SEQUENCE_SETTINGS` via the existing `validateSequenceSettings`
  before any mutation. Rust reducer calls the previously dead
  `validate_sequence_settings`; `SetCanvas` enforces the same limits.
  Fail-closed: invalid commands return unchanged state / `false`.
- **D8 canonicalisation.** Both reducers gcd-reduce fps and PAR rationals
  on write (48/2 persists as 24/1).
- **D11 unified bounds.** One policy everywhere now: fps finite, >0,
  ≤1000 (factory 120-clamp removed in both languages; the pre-existing
  Rust clamp test expectation was updated to the new policy).
- **D4-lite (designed alongside D1).** VCS adapter `write` no longer
  invents timebase 30/1 from partial payloads — missing/out-of-range
  components yield `None` (no fabricated authority). Full ownership
  completion remains P2.

Red→green evidence: new TS tests failed 6/6 pre-fix (18 pre-existing
already passed from the correct cwd) and pass post-fix; new Rust tests
failed 5/5 pre-fix. Post-fix: TS `settings-system` +
`clear-all-root-sequence` + `project-name-repair` + `selector-parity`
**40/40 pass**; `pnpm typecheck` pass; Rust `settings_tests` 10/10,
`state_tests` 11/11, full `octavius-core` suite **305 passed**;
VCS adapter test + all `timebase`-filtered tests pass.

Remaining concerns carried to P1/P2: legacy writers now produce atomic
pairs but still route through float input (derivation tolerance applies);
`SetFps` on missing root now returns `false` (was `true`) — no caller
relied on the old value in focused tests; PAR still not wired downstream
(D9/P1); duration semantics untouched (D5 investigation next group);
edited reducer files are pre-existing oversized legacy files (no new
line-limit debt introduced beyond the focused changes).

## 8. P1-D7 implementation record — unified export-rate derivation (2026-12-13)

Implemented in `fd77c8cbc` (10 files, +123/−11), one issue, stopped for review:

- TS export snapshot (`sequenceFrameRate`): fps-only fallback now snaps
  standard rates via `rationalFromFpsInput` (23.976 → 24000/1001) before
  millihertz fallback — no more 2997/125 divergence vs Rust.
- Export workspace (`startArgsFromConfig`): exact source pair preserved
  (gcd-canonicalized) whenever the config rate still mirrors it within
  0.0005; explicitly changed config rates still win. Invalid-rate fallback
  unified to 30/1.
- WS native adapter: submit now carries `fps_num`/`fps_den` (0 = unset
  legacy derivation) instead of only the rounded integer mirror; Rust
  `ExportSettings.frame_rate_rational` already prefers the pair.
- Tauri adapter `rateOf`: both branches gcd-canonicalized.
- Rust protocol `rational_from_f64`: invalid/overflow fallback unified
  24/1 → 30/1 (matches `canonical_frame_rate`); presets unchanged.
- Connector: `isNtscFps`/`xmemlTimebase` now cover 59.94 (→60/TRUE);
  XMEML integer timebase + NTSC flag remains the format's representation.

Red→green: new TS tests (invalid fallback, exact-pair preservation,
changed-rate override, WS pair source-pattern, snapshot NTSC snap),
connector 59.94 case, and Rust protocol fallback test all failed pre-fix.
Post-fix: TS focused suites 45/45 + adjacent 15/15, connector 40/40,
`ner-protocol` lib 55/55, typecheck clean. Two `resource_pressure` tests
failed once under full-parallel load and pass isolated (14/14) —
pre-existing load flake in an unrelated module, documented not chased.

Next per approved order: D5 duration-semantics investigation (report
before any change), then D9 PAR. Neither started.

## 9. P1-D5 implementation record — grow-only persisted duration, effective-length semantics (Option A) — 2026-12-13

Implemented in `f47f3465e` (23 files, +600/−204), one issue, stopped for
review. Investigation: `11_PHASE4_D5_DURATION_INVESTIGATION.md`
(`58a3bf537`). User-approved Option A: keep the persisted
`Sequence.duration`; invariant `storedDuration >= contentEnd`;
`effectiveDuration = max(storedDuration, contentEnd)`; empty timeline
preserves stored; content end = exact max `display.to` over clips on the
root sequence's tracks, then ceil to ms (nested internal clips excluded,
a nested-sequence clip counts as one instance); work-area and
source-media durations stay independent.

- Rust core (`octavius-core`): `selectors::{content_end_ms,
  effective_duration_ms}` are the single authority (`select_duration` =
  effective; 10000 floor only when stored and content are both
  absent/zero); `grow_sequence_duration` replaces the delete-shrink
  `refresh_sequence_duration` (call removed from clip delete);
  `reduce()` runs a grow-only post-step after any successful command;
  playhead clamps (reducer + ripple-delete candidate clamp) use the
  effective bound.
- Rust playback (`octavius-playback`): `select_duration_ms` /
  `natural_end_ms` / `computed_duration_ms` delegate to core;
  `project_to_audio_snapshot` duration = effective (was natural-first).
- Rust format (`octavius-format`): explicit decode normalization on all
  three decode paths (envelope/legacy/bare) — raise stored to ceiled
  content end, never shrink. File decode only; VCS snapshot bytes are
  never rewritten.
- TS (`editor-ui`): `selectContentEndMs` (new, exported), `selectDuration`
  = effective, `selectNaturalEndMs` = content end (ceil; was round over
  all clips); `clampPlayheadToContent` + ripple-delete local clamp =
  effective bound; reducer `growRootDuration` wraps ADD_CLIP / MOVE_CLIP /
  UPDATE_CLIP / TRIM_CLIP / TRIM_CLIP_EDGE and both clone paths;
  `LOAD_PROJECT` normalization via `normalizeLoadedDuration`; export
  snapshot wire `durationMs` = effective.
- Asymmetry (documented, accepted): Rust grows centrally after every
  successful command; TS grows on the content-extending paths above
  (split/merge/unmerge/ripple-delete cannot extend content end; paste
  enters via ADD_CLIP). Effective reads are correct on both sides
  regardless; load normalization repairs any persisted lag.

Red→green: new Rust selector/settings/format tests and TS
selector/settings tests failed pre-fix (TS 4, Rust 4). Post-fix
verification (sequential, isolated target dir): `octavius-core` lib
308/308; `octavius-format` all suites pass incl. new
`decode_normalizes_duration_up_to_content_end_d5`; `octavius-app` lib
280/280 (1 ignored); `octavius-vcs` lib 47/47; workspace `cargo check`
clean (2 pre-existing unused-import warnings in untouched files);
`octavius-playback` lib 247 passed / 1 ignored / 1 failed (below), 4
skipped (below); playback integration targets 21/21
(no-project-rerender, track-chain, project-compatibility, scene-parity,
export-mp4-audio-validation, export-parity — bench harness not run);
TS focused suites 106/106 (selector-parity, settings-system,
clear-all-root-sequence, project-name-repair, export-workspace-contract,
engine-store, integrated-four-panel-workflow, ripple-delete); TS
typecheck clean.

Deliberate expectation changes (superseded pre-Option-A semantics,
flagged for review): Rust selector duration test (stored 10000 wins);
playback scene duration/bridge expectations 3000→10000; Rust
`SetPlayhead` clamp expectation 1000→5000; TS engine-store clamp tests
(4) min-bound→effective-bound; octavius-app copy/paste now lands at
5000/7000 (was 3000/5000) because the playhead parks in the stored tail
— the most user-visible consequence. Fixture repairs (register lanes on
the root sequence, as real projects do): playback `project_with_clip`,
`project_with_audio_clip`, TS settings LOAD fixture.

Pre-existing failures proven on clean baseline `58a3bf537` (detached
worktree, removed after; values bit-identical with/without this change,
not chased): `deterministic_batch_7_preview_and_export_acceptance`
(compressor peak-diff assertion); scene GPU-policy trio
(rendered 1080×1920 vs requested 64×36 in this environment);
`stage_e_seek_to_destination_matches_continuous_playback_across_chains`
(fft-filter seek diff 0.019479126 vs tol 1e-4).

Compatibility: no schema change; no VCS snapshot-byte changes (merge
tests green; normalization at file decode / TS load only); undo/redo
preserved (growth happens inside `reduce`, so history snapshots carry
it); save/load round-trips the raised value; legacy files with
stored < contentEnd are raised on load, stored ≥ contentEnd preserved
verbatim. Export wire duration may differ from the raw stored field for
legacy projects — intended (effective is the wire value).

Behavioral consequences for reviewer attention: (1) playhead may park
beyond the last clip up to the stored tail, and paste-at-playhead
follows it; (2) a fresh project (stored 10000) with short content
exports at effective length — this matches the prior TS stored-based
wire and unifies the Rust audio-export natural-first outlier; (3) the
stored tail after deleting tail clips persists by design (grow-only).

Isolation after all runs: UAT project SHA-256 `8814C4F0…FDD0CA5`
unchanged; real shared preview-cache index `2329071A…E86CCDCA`
(577,996 B, mtime 2026-12-12 23:33:51) unchanged. The app was never
launched in this phase — desktop verification NOT performed. Required
before release qualification (diag build): trim/delete beyond stored
keeps tail length; empty project preserves 10000; export duration
(ffprobe) equals effective; save/load preserves the raised duration;
playhead park + paste inside the stored tail.

Next: STOP for D5 review. D9 (PAR, Decision A approved) not started —
requires separate authorization after D5 review.
