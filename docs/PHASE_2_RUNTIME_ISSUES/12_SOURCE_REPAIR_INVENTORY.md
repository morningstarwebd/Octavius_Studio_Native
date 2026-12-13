# Source-Level Repair Inventory — Remaining Issues (2026-12-13)

Consolidated inventory per the source-repair directive. Desktop testing is
**suspended** until source repairs complete; nothing in this phase launches
the app or automates UI input.

Verification at inventory start: worktree
`C:\Users\jishu\.codex\worktrees\phase2b-color-matte\Octavius_Studio_Native`,
branch `codex/phase2b-color-matte` @ `27a512126`, clean except pre-existing
untracked items (gstreamer runtime dirs, 2 docs); no app/dev-server process
running; UAT SHA-256 `8814C4F0…FDD0CA5` and real cache `2329071A…E86CCDCA`
(577,996 B) unchanged. Main checkout untouched throughout.

Status vocabulary: NOT INVESTIGATED · INVESTIGATED · ROOT CAUSE CONFIRMED ·
FIX IMPLEMENTED · REGRESSION TESTS PASSED · SOURCE-LEVEL COMPLETE ·
DESKTOP QUALIFICATION PENDING · DESKTOP QUALIFIED · BLOCKED.

## Summary

| ID | Cat | Issue | Status |
|---|---|---|---|
| D5-CORE | C | Duration semantics (Option A grow-only/effective) | SOURCE-LEVEL COMPLETE, desktop pending (partial) |
| D5-EXP | C | Export window clamps to natural end, not effective duration | SOURCE-LEVEL COMPLETE (`c5c67236a`), desktop pending |
| D3-ROUTE | A | Sequence/Project Settings menu routing split-brain | SOURCE-LEVEL COMPLETE (`bb2a2aed7`), desktop pending |
| NAV-01 | B | Save a Copy repoints the current project path | SOURCE-LEVEL COMPLETE (`2b7451757`), desktop pending |
| NAV-02 | A | Previous/Next Marker shortcut labels do not match bindings | SOURCE-LEVEL COMPLETE (`7a8899829`, Batch 2), desktop pending |
| NAV-03 | A | File Properties entry (adopted notice) | INVESTIGATED — works as designed |
| NAV-04 | A | Edit>Preferences two different dialogs (base submenu vs adopted item) | SOURCE-LEVEL COMPLETE (`bb2a2aed7`, with D3-ROUTE), desktop pending |
| TRK-DETECT | A | Audio-only track-height fallback mismatch in hit-testing | SOURCE-LEVEL COMPLETE (`7a8899829`, Batch 2), desktop pending |
| TRK-PAIR | A | `pairedTrackId` dangles after track removal | SOURCE-LEVEL COMPLETE (`7a8899829`, Batch 2), desktop pending |
| COLOR-DUP | A | Duplicate Color Workspace card (user-reported) | INVESTIGATED — BLOCKED on desktop evidence |
| D9-PAR | C | Pixel aspect write-only downstream | SOURCE-LEVEL COMPLETE (`0956c859e`), desktop pending |
| D6-DEFLT | C | Canvas/fps/duration default pluralism | SOURCE-LEVEL COMPLETE (`45a9495f9`, Batch 4), desktop pending |
| D10-LOAD | B/C | Malformed sequence settings accepted at load | SOURCE-LEVEL COMPLETE (`45a9495f9`, Batch 4), desktop pending |
| D4-VCS | B | VCS sequence ownership gaps (canvas/background/PAR, atomic rate) | SOURCE-LEVEL COMPLETE (`a8cb13022`, Batch 5), desktop pending |
| TRK-ORPHAN | D | Orphan classes on track/clip removal | INVESTIGATED |
| PREBAKE | D | Render Previews In-to-Out behaviour | INVESTIGATED |
| RAZOR | D | Razor/split frame precision | INVESTIGATED |
| BROWSER | D | Browser workspace minimize/close lifecycle | INVESTIGATED |
| TXTCAP | D | Text/caption preset behaviour | INVESTIGATED |
| HWENC | D/excluded | Accel/GPU settings stored but never reach encoder | ROOT CAUSE CONFIRMED (Phase 3 limitation, excluded) |

## C — Sequence and export corrections

### D5-CORE — Duration semantics (Option A)

- Defect (pre-fix): four competing duration definitions (audit D5).
- Fix (`f47f3465e`, `27a512126`): persisted grow-only duration; effective =
  `max(stored, contentEnd)` everywhere (Rust core/playback/format, TS
  selectors/reducer/clamps/snapshot). Detail in `10_…md` §9.
- TS writer inventory (reviewer concern, closed this phase by source
  inspection): every content-extending TS case is grow-wrapped
  (ADD/MOVE/UPDATE/TRIM/TRIM_EDGE/clones); SPLIT/MERGE/UNMERGE/RIPPLE_DELETE
  cannot extend by construction; RESOLVE_OVERWRITE recurses through the
  reducer; paste/drop dispatch ADD_CLIP; load/hydrate funnel through
  `LOAD_PROJECT` normalization; no command except grow/normalize writes
  `seq.duration` (SET_SEQUENCE_SETTINGS has no duration field). No gap found;
  documented asymmetry vs Rust's central post-step remains (effective reads
  are correct regardless).
- Desktop evidence so far (diag, pre-stop): check 1 (delete keeps tail) and
  check 2 (empty preserves 10000) PASSED with persisted file proof
  (`D5GateTail2.octavius`: stored 10000, 0 clips; monitor total 00:00:10:00
  on empty timeline). Check 5 (park+paste) attempted, foreground lost —
  verified no paste/save occurred; NOT completed. Check 4 NOT run.
- Status: SOURCE-LEVEL COMPLETE / DESKTOP QUALIFICATION PENDING.

### D5-EXP — Export window ignores effective duration

- Defect: workspace Duration 00:00:10.00 (stored 10000, content to 5000)
  exported 5.000s/150 frames (ffprobe-verified desktop checkpoint).
- Root cause: `resolve_export_window`
  (`apps/desktop/src-tauri/src/commands/export.rs:423`) clamped both the
  explicit range and marks to scan-all natural end
  (`round(max display.to)`, line 440 pre-fix) — a fourth duration authority
  the D5 sweep missed. Client already sends `rangeOutMs = source.durationMs`
  = `max(stored, natural)` (`source-metadata.ts:52-53`,
  `export-client.ts:162`); the worker clamp discarded it.
- Fix (`c5c67236a`): window bound = floor-less effective duration
  `max(stored_valid, content_end_ms)` (core root-scoped ceiled content
  end); caller fallback only when both are zero. Explicit-range priority
  and marks semantics preserved; empty+stored0 keeps the old fallback path.
- Tests: 7 new cases in export.rs `path_tests` (empty+stored, clips-before-
  stored, content-beyond-stored, explicit clamp, marks work-area, normal
  unchanged, ceil+root-scope). Red pre-fix (checkpoint reproduced:
  (0,150,150) vs (0,300,300); empty (0,0,1)); green post-fix 9/9 incl.
  EA-02; EA-01 queued_export 3/3. One authoring error in the new marks
  expectation was caught and corrected pre-green (start frame preserved).
- Note: two link-step crashes (`0xc0000409`, allocation failure) during
  test builds under memory pressure; retries with `CARGO_BUILD_JOBS=1`
  passed. Not product defects.
- Status: SOURCE-LEVEL COMPLETE / DESKTOP QUALIFICATION PENDING
  (re-export must probe 5.000s→10.000s on the stored-tail fixture).

### D9-PAR — Pixel aspect write-only downstream

- Defect: canonical dialog writes PAR (persisted `Sequence.pixel_aspect`);
  preview hardcodes square (`preview-blit-renderers.ts:48` per audit),
  export snapshot type carries no PAR, connector hardcodes square.
  Non-square PAR affects only dialog display.
- Expected (Decision A, user-approved earlier): preserve and implement
  end-to-end — save/load round-trip, VCS ownership (with D4), preview
  sampling, export geometry; square unchanged.
- Proposed minimal correction: add PAR to export snapshot wire + preview
  blit sampling + connector/board sizing, driven by the one effective-PAR
  read; keep validators/gcd from P0.
- Tests: TS model/dialog round-trip, snapshot PAR field, Rust preview/
  export geometry at PAR 2:1 vs 1:1, VCS adapter PAR round-trip (with D4).
- Risk: medium — touches preview raster path shared with square projects;
  square-path regression tests must stay byte-identical.
- Implemented in `0956c859e` (36 files, +442/−12) per Decision A:
  VCS SequenceAdapter now owns `pixel_aspect.{num,den}` (schema rows,
  payload read/write with the D4-lite no-invent rule, `ZERO_PIXEL_ASPECT`
  fatal validation mirroring timebase); TS preview threads the real PAR
  through the single `squarePixels` funnel (geometry math was already
  PAR-aware) including `displayModeZoom`; export snapshot carries
  `pixelAspect` (TS type+writer canonicalized, Rust protocol
  `PixelAspect` additive-optional field — absent = square, no version
  bump per the snapshot compat rule — desktop/audio builders set it);
  connector XMEML declares anamorphic/PAR; muxer signals SAR
  (`setsar`) via the single `push_video_args` funnel, wired in both
  runtime pipelines **only for storage-faithful exports** (output dims ==
  snapshot dims) — resampled exports already map storage anisotropically
  onto the chosen display dims, so their pixels correctly stay
  square-signalled. Tests: preview-geometry PAR cases, snapshot carry,
  connector XMEML PAR/square, protocol canonicalization + legacy
  deserialization, VCS round-trip/legacy-untouched/zero-validation,
  muxer real-encode SAR probe (8:9 signalled, square cleared). Suites:
  TS 63/63 + connector 5/5, protocol 57/57, VCS adapter/schema suites,
  muxer SAR test, core 309/309 (Batch 2), typechecks clean (editor-ui +
  connector via editor-ui tsc), `cargo check` clean for ner-runtime/
  ner-snapshot/ner-evaluation/ner-preflight/ner-audio/octavius-playback/
  octavius-tauri-shell libs+tests.
- Remaining limitations (honest): (1) the native HWND presenter path
  (when the swapchain is live instead of the WebGPU canvas) has no
  PAR-aware letterbox source-side — its geometry is computed in Rust
  elsewhere and was not found to funnel through TS `preview-geometry`;
  desktop qualification must confirm which presenter is live for a
  non-square sequence. (2) Picture-sequence image2 exports and the
  native elementary-stream-copy mux path do not signal SAR (no container
  SAR to write / stream-copy cannot insert filters). (3) Stage box
  remains storage-sized, so >1 PAR preview letterboxes inside it
  (geometrically correct, cosmetic chrome) — display-sized stage layout
  is a desktop-phase polish decision.

### D6-DEFLT — Default pluralism for missing sequence settings

- Defect (audit D6, spot-reverified): missing canvas resolves 1080×1920
  (TS/create) vs 1920×1080 (Rust playback `DEFAULT_CANVAS_W/H`,
  `projection.rs:26-27`) vs (0,0) (core `select_canvas`); missing rate
  resolves 30.0 / 24/1 / 30/1 / 24000/1001 by consumer; empty duration
  10000 / 0 / stored by consumer.
- Partially mitigated: D5 (duration floor semantics), D7 (invalid-rate
  fallback unified to 30/1 on unified routes), P0 (bounds).
- Proposed: one documented fallback table applied at load + selectors
  (shared with D10-LOAD policy decision). No silent masking.
- Implemented in `45a9495f9` (Batch 4, 20 files, +1401/−78) per the
  user-approved policy: canonical canvas fallback is **1080×1920 applied
  as a pair** (valid landscape/square/custom preserved verbatim); playback
  fallback unified from 1920×1080, core `select_canvas` `(0,0)` sentinel
  retired in favour of the same pair fallback; `select_fps`/`scene_fps`
  derive from a valid timebase when fps is invalid; `select_frame_rate`
  last resort unified FPS_24 → FPS_30. Duration pluralism had already
  been closed by D5 (effective semantics); unchanged here.

### D10-LOAD — Load paths accept malformed sequence settings

- Defect (audit D10): TS load performs no fps/canvas/timebase
  normalization (0/negative/huge values load as-is, masked unevenly
  later); Rust serde hard-fails only on missing required fields and
  accepts zero timebase/PAR until adapter validation.
- Since audit: D5 added explicit duration normalization at Rust decode
  (all 3 paths) and TS LOAD_PROJECT — one repair-at-load instance,
  grow-only, documented. Remaining: fps/timebase/canvas/PAR policy
  (reject-by-name vs repair-with-ledger) — decision needed before coding.
- Tests when implemented: malformed fixtures (den=0, fps=0/NaN, canvas
  0×0/huge) load per policy in TS+Rust; valid projects byte-preserved.
- Implemented in `45a9495f9` (Batch 4): one repair-with-ledger policy in
  both languages. FPS/timebase table — both valid+consistent preserved
  (non-canonical gcd-reduced, ledgered); fps-only valid derives timebase
  (preset snap / continued fraction / millihertz, canonicalized);
  timebase-only valid derives fps; **both invalid → reject by name;
  both valid but contradictory (|Δ| > 0.0005) → reject, never guess**.
  No silent 30/1 for malformed persisted values. Invalid PAR repairs to
  square 1:1 (absent stays absent). Rust: raw-JSON normalization in
  `octavius-format` (`load_repair.rs`) on all three decode paths before
  typed deserialization, `FormatError::InvalidSequenceSettings` precise
  errors, `LoadedProject.repairs` ledger; file-decode only, VCS snapshot
  bytes untouched (D5 precedent). TS: `settings/load-sequence-repair.ts`
  mirrors the table; `LOAD_PROJECT` applies it fail-closed (rejection
  returns the live state untouched); boot restore pre-checks so the
  notice/rejection surfaces instead of selector masking. Observability:
  the ledger rides the Tauri load/hydrate `{project, repairs}` envelope
  (client unwraps, tolerates legacy bare projects) and File Open shows
  "Repairs applied on load: …" via `showEditorNotice`; boot shows the
  same. Selectors (TS canvas/fps/timebase, Rust core + playback scene,
  TS export snapshot canvas) share the one validity table. Tests: TS
  `load-sequence-repair.test.ts` (every table row + reducer fail-closed +
  selector alignment) and persistence-envelope contract; Rust
  `octavius-format` decode tests (every row incl. malformed JSON and both
  envelope paths), core selector tests. Suites: TS 102/102 focused +
  typecheck clean; format 22/22 lib, core 311/311, app 280/280, shell
  project_io 16/16. Pre-existing playback GPU-policy trio fails with its
  recorded baseline signature (rendered 1080×1920 vs requested 64×36) —
  unchanged, not chased.

## A — Small functional/UI corrections

### D3-ROUTE — Sequence/Project Settings routing split-brain

- Defect: File > "Sequence Settings…" opens the canonical dialog
  (`settings/sequence-settings-dialog.tsx`, joint `SET_SEQUENCE_SETTINGS`);
  Sequence > "Sequence Settings…" opens the legacy adoption dialog
  (`menu-adoption/dialogs.tsx` ProjectSettingsDialog: name+canvas+fps via
  separate setCanvas/setFps). File menu shows BOTH "Project Settings"
  (adopted, legacy, no ellipsis) and "Project Settings…" (base, canonical
  name/info-only dialog) — near-identical labels, different authorities.
  Edit > Preferences… (adopted) opens a third preferences surface whose
  "Project Settings" button routes back to the legacy dialog.
- Root cause (verified): catalogue Sequence section `replace:true`
  (`catalog.ts:171-197`) swaps the base item for adopted `sequence.settings`
  → `setDialog({kind:"settings"})` (`useMenuAdoptions.tsx:246-248`) →
  legacy dialog (`adoption-dialogs.tsx:65-79`). File-menu `file.projectSettings`
  (`catalog.ts:98`) → same legacy dialog. Dedupe in `plan.ts:98-99` matches
  exact labels only, so "Project Settings" and "Project Settings…" coexist.
  Post-P0 the legacy writes are atomic/validated, so this is now a routing/
  consistency defect, not a desync defect. Legacy dialog also clamps fps
  input to 120 in its UI (`dialogs.tsx:110`), below the unified ≤1000 bound.
- Expected: one authority per label. Sequence Settings (both menus) →
  canonical dialog. Project Settings (File) → canonical name/info dialog.
  Preferences → canonical PreferencesDialog.
- Proposed minimal correction: repoint adopted handlers
  (`sequence.settings`, `file.projectSettings`, PreferencesDialog's
  Project Settings button) to the canonical openers already owned by
  `menu-bar.tsx` (`setSequenceSettingsOpen`/`setProjectSettingsOpen`,
  lines 1150-1151) via new `useMenuAdoptions` options; retire the adoption
  "settings" dialog kind. Keep catalogue rows/labels for order stability;
  remove the duplicate legacy row by routing (not deleting) — both
  "Project Settings" rows then open the same canonical dialog, or drop the
  adopted row entirely. Decide at implementation; routing-to-canonical is
  the smaller diff.
- Tests: menu-adoption catalogue/routing contract (both entry points
  resolve to the same dialog kind; no legacy `setCanvas`+`setFps` pair
  remains on settings paths); existing `menu-adoption*.test.ts` suites.
- Risk: low. Writers unchanged (canonical joint command already tested).
- Implemented in `bb2a2aed7` (7 files, +55/−134) per reviewer safeguard A
  (semantics established first, no blind repointing): Preferences is
  application-wide (canonical dialog docstring: "never reads or writes
  project/sequence state"), so adopted `edit.preferences` now calls the
  canonical opener; adopted `sequence.settings` calls the canonical
  Sequence Settings opener; adopted legacy "Project Settings" row removed
  (its combined name+canvas+fps editing has no distinct purpose — canvas/
  fps belong to Sequence Settings, name to canonical Project Settings…,
  which remains the sole File-menu Project Settings entry). Legacy
  adoption settings/preferences dialogs deleted; New Project dialog
  (atomic post-P0 writers) retained. Tests: 2 new routing contracts in
  `menu-adoption.test.ts`; `project-name-repair` whitespace guard
  retargeted to the canonical dialog (Radix portal cannot SSR-render, so
  the guard is pinned at source level). Suites: menu-adoption +
  surfaces + project-name-repair + settings-system **56/56**; typecheck
  clean. One false start: the retargeted render test produced empty SSR
  markup (portal), replaced by the source-level guard pin — recorded here
  for honesty. Status: SOURCE-LEVEL COMPLETE / DESKTOP QUALIFICATION
  PENDING.

### NAV-01 — Save a Copy repoints the current path

- Defect: File > Save a Copy… picks a path and saves — then Rust retains
  that path as current (`save_project_to_path_async` sets
  `current_project_path`, `project.rs:169`), so subsequent Ctrl+S writes to
  the copy, not the original. Donor-designed intent (`MISSING_PIECE.md:93`):
  "saves without changing the current path".
- Root cause: one shared dialog-save operation
  (`ProjectIoOperation::Save`) for both Save As and Save a Copy
  (`useMenuAdoptions.tsx:132-142` mirrors navbar `handleSaveAs`).
- Proposed minimal correction: add `SaveCopy` operation end-to-end —
  `ProjectIoOperation::SaveCopy` ("saveCopy" command string), dialog save
  picker, capability consume for SaveCopy, `retain_current=false` in the
  save helper (still invalidates recovery-first-dirty? No: a copy must not
  clear the original's dirty/recovery state either — keep recovery flag
  untouched on copy saves). TS: `ProjectPickerKind` += "saveCopy";
  `file.saveCopy` handler uses it. Native save_current untouched.
- Tests: Rust capability/op tests (wrong-op consumption, copy token saves
  without updating `current_project_path`, recovery flag preserved);
  TS handler contract (begin kind = saveCopy). Existing
  `project_io_capability_tests.rs` harness applies.
- Risk: medium-low (persistence path; covered by capability tests +
  native-save-ordering TS contract). Category B by coordination, small diff.
- Implemented in `2b7451757` (8 files, +209/−13) per reviewer safeguard B
  (complete path verified): new `ProjectIoOperation::SaveCopy` ("saveCopy")
  capability + `octavius_project_save_copy` command; shared writer gained
  `retain_as_current` — copy saves write the file but do not touch
  `current_project_path`, the recovery-dirty marker, or the cached VCS
  engine. Destination validation is the existing save-target validation
  (canonical parent, safe name); overwrite replaces the destination file
  via the existing atomic writer, with the native dialog's own overwrite
  confirmation. Copy identity: project `id` is intentionally preserved
  (assets resolve by id — minting a new id without copying assets would
  trip the cross-project drift guard on reopen); independence is the
  working path/save-target, proven by the critical-scenario Rust test
  (Save As A → edit → Save a Copy B → edit → ordinary Save: A updated,
  B untouched snapshot, current path still A, recovery marker preserved).
  Wrong-operation (both directions) and bogus tokens fail closed with no
  write. TS: `saveCopy` picker kind + `saveCopyProject` client method;
  Save/Save As paths unchanged. Tests: Rust capability module 11/11
  (3 new NAV-01), TS persistence/menu suites 39/39 (2 new), typecheck
  clean. One compile OOM + one link crash under memory pressure retried
  successfully with `CARGO_BUILD_JOBS=1` (environment, not product).
  Status: SOURCE-LEVEL COMPLETE / DESKTOP QUALIFICATION PENDING
  (critical scenario must be re-run on desktop: open A, copy to B, edit,
  Save, reopen both).

### NAV-02 — Previous/Next Marker shortcut labels mismatch bindings

- Defect: Markers menu labels Go To Next Marker `Shift+M` and Go To
  Previous Marker `Ctrl+Shift+M`, but the only bound keys are `M` (add at
  playhead) and `Shift+M` (add + open editor)
  (`panels/timeline-markers.tsx:510-521`, `useMarkerShortcuts`). Previous
  has no binding; Next's label actually triggers add+open-editor. Adopted
  "Add Range Marker" also displays `Ctrl+Shift+M`, colliding with the
  Previous label.
- Navigation logic itself is correct (`goToPreviousMarker`, line 541:
  strictly-before with 0.5ms epsilon, desc sort, SET_PLAYHEAD; symmetric
  next). No wrap-around — matches donor behaviour expectation.
- Proposed minimal correction: remove the incorrect shortcut labels from
  Next/Previous items (honest labelling), and change Add Range Marker's
  displayed shortcut to none/`Ctrl+Alt+M` only if a binding is added.
  Optionally bind Ctrl+Shift+M→previous, Shift+M→next and move
  add+open-editor to double-click/pin affordance — product-visible change,
  decide explicitly; labelling fix recommended first.
- Tests: menu contract (labels match registered bindings); marker
  navigation unit (exists? verify `goToPrevious/NextMarker` coverage —
  add if absent).
- Implemented in `7a8899829` (Batch 2): bindings now match donor labels —
  `M` add, `Shift+M` next, `Ctrl+Shift+M` previous — via a pure, unit-tested
  decision function (`panels/marker-shortcut-action.ts`); the previous
  Shift+M add+open-editor behaviour is retired (editor opens from the pin
  or Edit Marker menu). The Ctrl chord replicates the surface guard's
  text-target/repeat/surface rules instead of bypassing arbitration.
  Unbound adopted labels (`X`, `/`, `Ctrl+Shift+M` on Add Range Marker)
  removed from the catalogue. Tests: `marker-shortcut-action.test.ts`
  (binding table incl. null chords). Status: SOURCE-LEVEL COMPLETE /
  DESKTOP QUALIFICATION PENDING.

### NAV-03 — File Properties (Get Media File Properties for Selection…)

- INVESTIGATED, works as designed: base item replaced by adopted row
  (`catalog.ts:92-97`), disabled without clip selection with reason
  tooltip; handler shows notice with name/type/track/duration
  (`useMenuAdoptions.tsx:147-149`, donor spec `MISSING_PIECE.md:94`).
  Minor notes only: shows raw `trackId` (not track name); `Ctrl+Shift+H`
  display exists but no binding verified — check at repair time; if
  unbound, drop label or bind (same class as NAV-02).

### NAV-04 — Preferences surfaces (see D3-ROUTE)

Base Edit > Preferences submenu (10 category items → canonical
`PreferencesDialog` with category) is replaced by adopted single
"Preferences…" → adoption `PreferencesDialog` (guides/quality/auto-keyframe/
perf toggles + legacy Project Settings button). Writer surfaces differ.
Fold into D3-ROUTE correction (route to canonical).

### TRK-DETECT — Audio-only track-height fallback mismatch

- Defect: timeline renders audio-only lanes at 64px default
  (`timeline.tsx:142` `getTrackHeight` fallback `audioOnly ? 64 : 36`;
  `minSegmentHeight` 64 at line 688), but geometry hit-testing defaults to
  36 (`timeline-drop-helpers.ts:152`, `new-track-drop-resolver.ts:82,131`)
  whenever `segmentHeights[group]` is unset (initial state `{}`,
  `timeline.tsx:123`; only resize sets it). Before any resize in the
  audio workspace, drag/drop lane detection and new-track preview zones
  drift one lane per track downward.
- Expected: one default-height source for render and detection.
- Proposed minimal correction: initialize `segmentHeights` with the
  audio-only default at mount (`{ audio: 64 }` when `audioOnly`), or thread
  a `defaultTrackHeight` through detection helpers. State-init is the
  smaller diff; helpers then agree for every consumer.
- Tests: pure hit-test cases (stub element rects) for audio-only geometry
  with unset heights; existing geometry/drop-resolver suites.
- Risk: low (initial-state only; resized heights unaffected).
- Implemented in `7a8899829` (Batch 2) as the state-init option
  (`timeline.tsx` seeds `{ audio: 64 }` in audio-only mode), making the
  segment-heights map the single source every consumer reads (render,
  geometry totals, detection, resolver, headers). Tests:
  `new-track-drop-resolver.test.ts` geometry at the initialized map +
  source pin for the seed. Status: SOURCE-LEVEL COMPLETE / DESKTOP
  QUALIFICATION PENDING.

### TRK-PAIR — Paired-track pointer dangles after track removal

- Defect: factories pair cold-open V1/A1 (`factories.ts:22-23`);
  REMOVE_TRACK in both reducers deletes track+clips+keyframes+transitions
  but never clears the partner's `pairedTrackId`. Partner lookups guard
  with optional access today, so impact is latent (stale pairing metadata
  persists to disk and can mis-pair after later edits).
- Proposed minimal correction: on REMOVE_TRACK (TS + Rust), clear
  `pairedTrackId` on any remaining track pointing at the removed id.
- Tests: reducer remove-track cases both languages (paired partner
  cleared; unrelated pairings untouched).
- Implemented in `7a8899829` (Batch 2) in both reducers; tests in
  `settings-system.test.ts` (TS) and `edit_ops_tests.rs` (Rust, cold-open
  pair). Status: SOURCE-LEVEL COMPLETE / DESKTOP QUALIFICATION PENDING.

### COLOR-DUP — Duplicate Color Workspace card (user-reported)

- INVESTIGATED: `ColorWorkspace` mounts `HorizontalToolStrip` exactly once
  (`panels/color-workspace.tsx:180`); strip renders each of its 7 cards
  once (`tools/horizontal-tool-strip.tsx:22-40`); standalone section files
  (`basic-correction.tsx`, `color-wheels.tsx`, `curves.tsx`,
  `qualifier.tsx`) have no importers (dead files, cf.
  `REACT_CODEBASE_ANALYSIS.md` color-workspace dead-file list). No
  duplicate mount found in source composition.
- Candidates requiring desktop evidence: (a) lumetri wheels-section
  double heading (`panels/components/lumetri-color/wheels-section.tsx:28`
  section title + `:62` inner "Color Wheels" label in the Edit-workspace
  panel), (b) a stale frontend bundle in the diag build, (c) ToolRail
  (state set but never rendered per-tool — dead affordance, not a card).
- Status: BLOCKED on a desktop screenshot identifying the duplicated card
  in the qualification phase; do not delete dead files blindly (separate
  cleanup decision).

## B — Medium repairs (not yet root-caused beyond audit)

- **D10-LOAD** (above, §C): DONE in Batch 4 (`45a9495f9`) — repair-with-
  ledger, reject only unrepresentable pairs.
- **D4-VCS**: adapter lacks canvas ownership (whole-object conflicts),
  background/PAR absent from reads and reset on write
  (`adapter/sequence.rs` per audit), project merge resolves fps/timebase
  independently (`merge/mod.rs`, `resolve_scope.rs` per audit). D4-lite
  (no invented timebase) landed in P0. Full completion = P2-1 in audit §5.
  Tests exist for adapter round-trips; extend per-field as implemented.
- Implemented in `a8cb13022` (Batch 5, 8 files, +485/−64):
  SequenceAdapter now owns `sequence.canvas.{width,height}` and
  `sequence.background.{type,value}` alongside the D9 `pixel_aspect` slice
  (schema rows, payload read, write with pair-atomic no-invent rules —
  absent/partial payload components leave the candidate untouched, new
  sequences take the payload pairs instead of defaults, `INVALID_CANVAS`
  fatal at the publication gate mirroring `settings_validation`; fps
  validation extended to non-finite/>1000, PAR to >1000). Validation was
  extracted to `adapter/sequence_validation.rs` so `sequence.rs` stays at
  the 400-line warning bound (new module 80 lines compliant). Domain
  merge now treats fps+timebase as ONE atomic rate (`merge/mod.rs`):
  one-sided pair edits merge cleanly wholesale; cross-aspect edits
  (ours fps-only vs theirs timebase-only) conflict at both historical
  paths instead of Frankensteining a clean-but-inconsistent pair;
  resolution (`resolve_scope.rs`) applies the chosen side's WHOLE pair
  for either path (mixed choices can never mix), and canvas/background/
  pixel_aspect conflicts gained resolution arms (previously Unsupported).
  Advisory `core_schema` aligned (canvas/background/PAR rows added;
  adapter `sequence.duration` now carries the Duration/CommonTimeline
  temporal semantics the advisory schema always declared). Tests:
  `core_adapters_test` canvas/background round-trip incl. partial-payload
  no-op, creation-from-payload, INVALID_CANVAS gate; `legacy_fail_closed`
  cross-aspect conflict, one-sided clean pair merge, mixed-choice atomic
  resolution, canvas resolution. Suites: core_adapters 7/7,
  legacy_fail_closed 12/12, resolution_scope/inner/schema/contract green,
  full octavius-vcs package green except `three_representation_test`
  (4 tests) — proven identical on baseline `3666d1581` (pre-existing
  D5 decode-duration hash divergence, not Batch 4/5, not chased).
  Line-limit checker: 18 grandfathered violations (unchanged count; no
  new violation introduced).
- **NAV-01** is listed in §A above but is Category B by coordination
  (TS+Rust persistence); grouped with D3-ROUTE for menu-adjacent review,
  committed separately.

## D — Larger / architectural (investigate, do not rush)

- **TRK-ORPHAN**: reducer-level cascade on REMOVE_TRACK/DELETE_CLIP covers
  clips/keyframes/transitions in both languages (parity verified by source
  read). Two residual classes: (1) clip-linked markers are deliberately
  NOT cascaded — VCS Item 13 decision: fail-closed `MARKER_REFERENCE_DANGLING`
  with explicit user cleanup, no silent cascade (recorded in
  `PHASE_3_ITEM_13_IMPLEMENTATION_REPORT.md`); any change is a product
  decision, not a bugfix. (2) Stray clips whose `trackId` names a removed
  track but are absent from `track.clipIds` survive removal in both
  reducers (parity); post-D5 they are excluded from content-end but persist
  in the file. Candidate: sweep strays on track removal — needs decision.
- **PREBAKE**: Sequence > Render Previews In-to-Out / Cancel dispatch
  window events (`menu-bar.tsx:538-546`) consumed by
  `hooks/use-preview-render-status.ts` (exists). Source-complete;
  behaviour qualification is desktop-phase work.
- **RAZOR**: split boundary uses source-time conversion (F-01,
  reducer SPLIT_CLIP) with existing tests
  (`f01-split-trim-source-time.test.ts`); Rust `js_round` parity landed
  earlier per conversion ledger. No confirmed precision defect found by
  source read today; frame-exactness is a desktop-qualification item.
- **BROWSER**: minimize/close/restore implemented in
  `browser-agent/workspace-visibility` and wired in Window menu
  (`menu-bar.tsx:665`); lifecycle behaviour is desktop-pending.
- **TXTCAP**: text/caption preset code and contract tests exist
  (`caption-preset-plan.test.ts`, `text-template-contract.test.ts`, etc.);
  no defect confirmed by source read today.
- **HWENC** (excluded, documented): accel/gpu stored but never consulted
  by the encoder (`09_PHASE3_EXPORT_REPAIR.md` Limitations 1). Honest-UI
  gating is a possible small A-item; encoder-selection wiring is a design
  decision (Phase 3). Not scheduled here.

## Proposed implementation order

1. **D5-EXP — done** (`c5c67236a`). Desktop re-export verification is in
   the qualification checklist, not a reason to reopen source work.
2. **D3-ROUTE (+NAV-04)** — routing-only, highest user confusion per line
   changed; existing menu contracts cover the catalogue.
3. **NAV-01 Save a Copy** — same menu area, separate commit; persistence
   capability tests exist to extend.
4. **TRK-DETECT + TRK-PAIR** — small, independent TS (+Rust parity for
   pair clearing); pure-function tests.
5. **NAV-02 shortcut labels** — tiny labelling honesty fix (fold into
   D3-ROUTE commit only if it stays reviewable; otherwise its own).
6. **D9-PAR** — Decision A approved; medium wiring (preview/export/
   connector) with square-path regression gates.
7. **D6-DEFLT + D10-LOAD — done** (`45a9495f9`, Batch 4): user policy =
   1080×1920 pair fallback, counterpart fps/timebase repair, reject
   both-invalid/contradictory, repair-with-ledger + user notice.
8. **D4-VCS — done** (`a8cb13022`, Batch 5): canvas/background ownership,
   atomic fps+timebase merge/resolve, schema alignment.
9. **COLOR-DUP** — only with desktop screenshot evidence (qualification).
10. **Category D items** — decisions/evidence first; no speculative fixes.

Dependencies: D9-PAR ← after D4-VCS design (PAR ownership) but preview/
export wiring can precede it; D6/D10 share the load-policy decision;
NAV-01 independent of D3 (different code paths, same menu review surface).

## Deferred desktop qualification checklist (not run in this phase)

Per directive §9, after source repairs: track detection/operations;
Color card duplication evidence (screenshot first); every navbar menu
command; Save a Copy path behaviour; Previous Marker navigation;
File Properties; Sequence Settings from all entry points; duration
save/reload normalization (checks 4–5 outstanding from the D5 session:
Norm-variant save/reload, park+paste in stored tail — foreground-safe
manual operation only); D5 export duration ffprobe (10.000s expected on
stored-tail fixture post-fix); each repaired item's regression scenario.
