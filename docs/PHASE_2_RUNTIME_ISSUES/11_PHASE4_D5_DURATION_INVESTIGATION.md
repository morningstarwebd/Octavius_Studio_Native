# Phase 4 P1 — D5 Duration Semantics Investigation (Issue #9)

Date: 2026-12-13. Investigator: OpenCode.
Baseline: `dee57dc22` (after P1-D7). Branch `codex/phase2b-color-matte`,
tracked tree clean at investigation start; 780 pre-existing untracked
entries preserved. UAT `8814C4F0…` / cache `2329071A…` intact.
**Read-only investigation: no source, schema, project-file, or test changes.
No D9 work. Implementation awaits a duration-model decision.**

Question: what does the persisted `Sequence.duration` field mean today,
who reads/writes it, why is it load-bearing (audit hypothesis H3), and
what canonical semantics should Phase 4 adopt?

## 1. The four duration concepts (as they exist in code today)

| Concept | Representation | Derived/stored |
| --- | --- | --- |
| **Content end** | `max(clip.display.to)` over clips | Derived. TS `selectNaturalEndMs` (`selectors/part_01.ts:486-496`, rounded), Rust `natural_end_ms` (`octavius-playback/src/scene/projection.rs:66-76`, rounded), Rust core `select_duration` (unrounded, `selectors.rs:62-68`). Note: computed over **all project clips**, not scoped to root-sequence tracks. |
| **Persisted sequence duration** | `Sequence.duration: f64` (ms, serde-required) | Stored. `rust/.../octavius-core/src/model.rs:289-290`; TS `Sequence.duration` (`types/part_01.ts:139`). |
| **Work-area / In-Out range** | `project.ui.markIn` / `markOut` (ms, nullable) | Stored user range, independent of both above. Consumers: timeline overlays/loop (`timeline/timeline.tsx:108-186`), export snapshot window (`render/export/snapshot.ts:97-112`), Tauri `resolve_export_window` (`commands/export.rs:443-467`). |
| **Source-media duration** | `clip.sourceDuration` (seconds on snapshot wire), `MediaAsset.duration` (seconds) | Stored per-clip/asset metadata. Never a sequence length; snapshot converts trim ranges against it (`snapshot.ts:161-171`). Must never feed sequence duration (media probe seconds vs timeline ms is a live confusion risk — `media_ops.rs:383-388` documents the unit split). |

## 2. Complete inventory: writers of persisted `Sequence.duration`

### Rust (by algebra)
| Writer | Path | Algebra |
| --- | --- | --- |
| Creation defaults | `model.rs:319,1189` (`Sequence::empty`, `create_empty_project`) | set 10_000 |
| AddClip / OverwriteClip / ResolveOverwrite | `reducer/reduce.rs:129,140,159` | grow-only `max(end)` |
| Delete (remove_clip_everywhere) | `reducer/helpers.rs:205-215` via `reducer/clips.rs:296` | **overwrite** = content end (can shrink; 0.0 when empty) |
| Drop post-step (app layer) | `octavius-app/src/timeline_ops/drop.rs:534-536` | grow-only (`if final_to > seq.duration`) |
| History undo/redo | `history.rs:476-481` (`set_root_duration`), callers `:117,252,367` | restore captured before/after values |
| VCS adapter write | `octavius-vcs/src/adapter/sequence.rs:259` (existing), `:268` new seq `unwrap_or(0.0)` | payload value verbatim |
| VCS merge | `merge/mod.rs:125-128` scalar merge of `sequence.duration` | three-way scalar |
| VCS resolve-scope | `merge/resolve_scope.rs:152` | side choice verbatim |
| Fixtures/tests | e.g. `ripple_delete/tests.rs:95` (120_000), `history.rs:1514,1525` | test-only |

### TypeScript
| Writer | Path | Algebra |
| --- | --- | --- |
| Creation defaults | `engine-core/factories.ts:28,161` | set 10000 |
| Upload-insert extension | `store/upload-store.ts:741-772` | grow-only via local `LOAD_PROJECT` (comment `:753-756` explains the mirror split: Rust ADD_CLIP already grew natively; TS dispatch is local-only) |
| Legacy-state-adapter import | `engine/legacy-state-adapter.ts:166,483` | verbatim payload/patch |
| Load paths | `layout/editor-storage.ts` (verbatim), `LOAD_PROJECT` reducer (no normalization) | verbatim |
| **TS reducer** | — | **no `duration:` writes at all** (verified by grep: zero hits in `engine-core/reducer.ts`) — TS stored duration is frozen at creation/load except upload extension |

History capture (Rust): `history.rs:899-905` `root_duration()` read at delta
capture (`:934,976,1037,1048`); deltas (`ClipDelta`/`PatchDelta`,
`:83-84,175-176,314-315`) carry `duration_before/after`; undo/redo restores
them via `set_root_duration`. App-layer dispatch mirrors this
(`octavius-app/src/dispatch.rs:630-664` batch merging of delta durations).

## 3. Complete inventory: readers of persisted `Sequence.duration`

Direct field readers (stored semantics):
- Rust playback `select_duration_ms` (`projection.rs:59-63`): stored ?? 10000 —
  the **only** "selectDuration" that reads the field. Feeds
  `computed_duration_ms` fallback (`:80-91`) and audio snapshot total
  (`audio_export.rs:221`).
- TS `clampPlayheadToContent` (`factories.ts:208-222`): upper bound
  `min(seq.duration ?? 10000, naturalEnd)` when clips exist.
- TS ripple-delete (`engine/ripple-delete/apply.ts:13-14`): `seq?.duration ?? 10000`.
- TS legacy adapter read-back (`legacy-state-adapter.ts:198,231,369`).
- History capture `root_duration` (above, Rust).
- TS export snapshot wire: `durationMs: rootSeq.duration` (`snapshot.ts:513`)
  and frame-window fallback `endMs = … : rootSeq.duration` (`:115`) —
  note line numbers shifted +8 by D7 import; semantics unchanged.
- VCS: finite gate (`operations/finite_gate.rs:71`), adapter validate
  (`adapter/sequence.rs:295-302`, negative → Fatal), schema registration
  (below), merge/resolve (above).
- Connector: `msToFrames(snapshot.durationMs, fps)` (`xmeml-writer.ts:34`) —
  consumes the *wire* field, i.e. the stored value relayed by the snapshot.

Derived-or-fallback readers (content-end semantics, stored only as fallback):
- TS `selectDuration` (`part_01.ts:388-402`): max clip end if >0 else stored ?? 10000.
- Rust core `select_duration` (`selectors.rs:62-68`): max clip end, 0 when
  empty — **stored field never read** (name collision with playback's).
- TS timeline geometry: `max(natural || seqDuration || 10000, 10000)`
  (`timeline-geometry-hook.ts:82-89`); ruler clamp `max(seq, natural)`
  (`ruler.tsx:256`); playhead drag `max(natural, selectDuration)`
  (`playhead.tsx:257,278`); header `natural || sequenceDuration`
  (`header.tsx:169`); preview transport total (`preview-transport.tsx:100-102`).
- Rust desktop playback upper bound: core `select_duration` (derived, 0 on
  empty → play refusal) via `commands/playback.rs:118-120`.
- Workspace source metadata: `max(stored, naturalEnd)` (`source-metadata.ts:47-53`)
  — a **fourth** combination formula seen nowhere else.
- Tauri export window fallback: `computed_duration_ms` (natural → stored →
  10000) only when no clips (`export.rs:446-450`); pipeline timing trusts
  `total_frames` (snapshot `duration_ms` is carried, not timed from).

## 4. H3 explained: why the persisted field is load-bearing today

H3 (audit §3) hypothesized stored duration might be VCS-load-bearing.
Confirmed — in four distinct ways, which is exactly why it cannot simply
be deleted or redefined casually:

1. **Registered VCS property.** `sequence.duration` is in the advisory
   `CORE_PROPERTIES` registry with temporal typing
   `Duration/CommonTimeline` (`schema/core_schema.rs:127-141`, since
   schema 1) and in the adapter schema as a merged scalar. The
   temporal-validation machinery (`tests/schema/temporal_validation.rs:51-64`)
   looks this path up by name; renaming/removing it is a schema migration,
   not a code cleanup.
2. **Merge/resolve/finite-gate participant.** Three-way merge
   (`merge/mod.rs:125-128`), scope resolution (`resolve_scope.rs:152`),
   adapter validation (negative → Fatal), finite gate (non-finite →
   publication blocked). Any semantics change must keep merged values
   meaningful or migrate them.
3. **Undo history payload.** Rust clip-history deltas capture and restore
   the exact stored value across add/delete/trim undo (`history.rs`
   above). Removing the field removes the ability to restore the exact
   prior bound — undo would need recomputation instead.
4. **Serde-required + hashed.** `duration` has no serde default: old
   files/snapshots lacking it fail decode today, and canonical VCS hashes
   include the stored value verbatim. Deleting the field changes every
   snapshot hash and breaks decode of existing repositories without a
   migration (the format crate has no migration chain at all,
   `octavius-format/src/lib.rs:33-40`).

The underlying problem H3 represents: the field accumulated **five jobs**
(creation placeholder 10000, grow-only extension record, delete-shrink
recompute, undo-restorable state, VCS-merged scalar) while TS and Rust
maintain **different subsets** of those jobs. Any fix must first decide
which jobs the field legitimately owns.

## 5. Conflicting behaviour — concrete divergences (traced in current code)

1. **Delete-last-clip:** Rust shrinks stored duration to 0.0
   (`helpers.rs:213` fold over empty); TS keeps its frozen value (usually
   10000). Same project then reports different stored durations per
   language; VCS merge sees a divergence on `sequence.duration` that no
   user action caused.
2. **Trim/move beyond stored:** TS playhead clamp uses
   `min(stored, naturalEnd)` (`factories.ts:220`) — a stale-short stored
   value (e.g. creation default 10000 after loading a 60 s project whose
   stored field was never extended in TS) caps scrubbing below real
   content. Rust playback `computed_duration_ms` uses natural end first
   and plays to content end. Timeline header/ruler use max() forms and
   disagree with the clamp in the same UI.
3. **Empty timeline:** TS `selectDuration` → stored ?? 10000 (playhead free
   via clamp's empty special-case); Rust core `select_duration` → 0
   (desktop playback refuses to play: upper bound 0); Rust playback
   `computed_duration_ms` → stored-if-positive else 10000. Three answers.
4. **Export:** snapshot frames derive from marks/natural-end (correct
   window), but wire `durationMs` republishes the stored field; the
   connector derives sequence length from that stale field
   (`xmeml-writer.ts:34`) ignoring `totalFrames`; the Tauri worker
   overwrites frame fields but not `snapshot.duration_ms`
   (`export.rs:991-996`), so the two export routes carry different
   duration truths for one render.
5. **Undo:** restoring a clip deletion restores the *stored* duration
   captured before the edit (Rust deltas), which may itself be stale
   relative to content — undo can reintroduce a bound that current
   content exceeds, re-triggering divergence 2.

Prior fidelity audits in-repo (`rust/engine/tools/audit/*.json`,
`docs/native/N0_N13_FIDELITY_AUDIT.json`) recorded the same class of
divergence (delete-shrink, selector name collision, snapshot
mark-blindness then since fixed on the Tauri route). Current-code
verification above supersedes their stale line numbers.

## 6. Recommended canonical semantics (decision required before implementation)

Concepts (§1) stay separate; exactly one meaning per name:

- **Content end** — derived, never stored: `max(display.to)` over the
  **root sequence's tracks' clips** (today's implementations scan *all*
  project clips; scoping is a small correctness fix to decide explicitly).
  Single helper per language, rounded identically (decide rounding once:
  TS `selectNaturalEndMs` rounds; Rust core doesn't).
- **Sequence duration (persisted field, redefined)** — the sequence's
  effective declared length in ms, with invariant
  `stored >= contentEnd` (or stored == 0/unset-on-legacy meaning "derive").
  Writers: creation (explicit preset, D6), grow-only extension on
  add/overwrite/resolve/drop/upload in **both** languages identically,
  VCS merge/resolve, undo capture/restore. **Delete-shrink writer is
  removed** — deleting content never shrinks the declared length; only an
  explicit user edit (future) or undo may. This preserves the field, all
  VCS registrations, hashes’ meaning, and undo payloads.
- **Effective duration** (derived at read, one formula everywhere):
  `max(contentEnd, stored)` when content exists; stored (creation
  default 10000) when empty. Replaces today's four formulas
  (min-clamp, max, natural-first, stored-only) with one.
- **Work-area** (`ui.markIn/markOut`) — unchanged, independent; export
  window = work-area ∩ [0, effectiveDuration], frames from exact rational.
- **Source-media duration** — unchanged; never feeds sequence duration.
- **Snapshot wire `durationMs`** — becomes the effective duration (or is
  derived from `totalFrames`); connector uses frames, not the relayed
  stored field.

Migration (load, explicit + ledgered, per D10): legacy projects get
`stored := max(stored, contentEnd)` on load with the repair recorded —
never silent. Empty projects keep the creation default as their stored
value (explicit preset, D6), so empty-timeline behaviour stops depending
on three different fallbacks.

## 7. Risks & compatibility implications

- **Serde/VCS:** field cannot be removed/renamed without a schema
  migration across `octavius-format` (currently no migration chain),
  VCS schema registry, and every existing repository/file. Option A
  (redefine semantics, keep field) avoids all of that; Option B
  (derived-only) requires it. This is the main reason A is recommended.
- **Hash churn:** redefining writes changes canonical hashes for projects
  whose stored value gets normalized at load — acceptable if ledgered,
  but merge bases spanning the change will conflict on
  `sequence.duration` more often until repositories are re-saved.
- **Undo:** keep delta capture/restore as-is under Option A (values only
  grow or restore); under any option, existing in-memory histories are
  unaffected (deltas are not persisted in snapshots).
- **Behaviour change:** removing delete-shrink means timelines keep their
  declared length after deleting trailing clips (playhead/ruler extent
  stays) — visible product change to confirm. TS upload-extension hack
  (`upload-store.ts:753-756` comment) depends on today's TS/Rust writer
  split and must be revisited when TS reducer gains grow-only maintenance.
- **Content-end scoping:** switching from all-clips to root-track clips
  changes derived ends for multi-sequence projects (currently latent —
  only root sequence is ever mutated, audit §9-F equivalent in TS).
- **Tests pinning old behaviour** exist on both sides (Rust grow-only
  `edit_ops` duration test; delete-path expectations; TS
  `selector-parity` stored-fallback case) and must be updated deliberately
  with the semantics decision, not silently.

## 8. Decision requested

Approve (a) Option A semantics above (field preserved, redefined,
delete-shrink removed, load normalization ledgered), or (b) Option B
(derived-only, full migration), including the content-end scoping and
rounding choices. No implementation until decided.
