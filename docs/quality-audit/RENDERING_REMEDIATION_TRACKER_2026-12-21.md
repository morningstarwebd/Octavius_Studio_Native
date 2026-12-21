# Rendering, Preview and Playback Remediation Tracker

**Started:** 2026-12-21
**Contract:** R0.1, SHA-256 `3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`
**Release gate:** `RENDERING_PROGRAMME_STATUS.md` (this file tracks the correction work, not the release verdict).
**Rule:** every row is PASS, FAIL, PARTIAL or UNVERIFIED with evidence. No implicit passes.

---

## 1. Workstream status

| Workstream | State | Evidence | Next action |
|---|---|---|---|
| 1A Decoder-policy enforcement | **PASS (source scope)** | metadata-driven demotion; `DecoderPolicyResult`; `decoder_pipeline_selection_test` 1 passed; `decoder_init_policy_test` 1 passed; policy unit tests 11 passed | default hardware-eligible path still crashes (F2) - policy/decision needed |
| 1B Baked-preview identity | **VERIFIED (read-only), correction NOT implemented** | this document §3 | architecture review, then implement |
| 1C FP16 delivery conversion | NOT STARTED | `preview_pipeline/render.rs:14-22, 229` | fuse conversion, reuse buffer |
| 1D Coordinated memory budget | NOT STARTED - needs measurement | bounds in §4 | measure peak residency first |
| 1E Playhead authority | NOT STARTED - needs transition trace | five gates listed in §4 F5 | add deterministic transition trace |
| 1F Delivery-ring semantics | NOT STARTED | newest-wins at `preview_pipeline/ring.rs:576-597` | define per-operation modes |
| Qualification | UNVERIFIED | runtime rows only | real editor session required |

---

## 2. Group 1A - decoder policy (completed)

- `decoder_policy::apply` returns `DecoderPolicyResult { demoted_factories, permitted_software_factories }`.
- `gstreamer_init` applies `OCTAVIUS_HW_DECODE=force-sw` at the common init boundary.
- `decoder_pipeline_selection_test::force_sw_selects_a_software_decoder_in_a_real_pipeline`:
  builds `filesrc -> decodebin` from `verify/parity/media/clip.mp4`, prerolls, asserts every
  registry H.264 decoder is classified and that the plugged decoder is software with no
  `Hardware` klass.
- Full shell suite under `force-sw`: **1334 passed, 8 failed, 1 ignored, no access violation**.
- Default hardware-eligible suite: **CRASH** `0xC0000005` in `igd12dxva64.dll` (open, F2).

---

## 3. Group 1B - baked-preview identity verification

Read-only. No source modified. Tags: ESTABLISHED / STRONGLY SUPPORTED / HYPOTHESIS.

### 3.1 Call flow

```
edit ─► preview_snapshot.invalidate() ─► revision R+1
transport ─► preview_generation G+1 ─► PresentationDomain fence
PreviewRenderService.sync_context() ─► profile = bake_size(preview) + rendering profile
rebuild_table() ─► ChunkStatusTable { snapshot_revision: R, profile_hash: P, chunks }
worker ─► projection ─► PreviewSegmentKey ─► render ─► probe ─► commit-only-if-current
disk PreviewArtifactStore (persistent content-keyed artifacts)
reader ─► table R == live R? ─► resolve(desired) ─► SegmentSequentialReader ─► ahead queue (stamped G,R)
       ─► publish only if frame_index == desired && stamp == current ─► otherwise FLUSH
PreviewRing (gen/rev monotonic, newest-wins) ─► delivery ─► sidecar ─► ORPV/native ─► ack
```

### 3.2 `PreviewSegmentKey` field analysis

Definition `rust/engine/crates/octavius-preview-cache/src/key.rs:43-54`, construction `81-111`.

| Field | Represents | Pixel-affecting | In key | Changes only with input | Finding |
|---|---|---|---|---|---|
| `schema_version` | canonicalization/manifest interpretation | indirect | yes | constant | correct |
| `sequence_id` | artifact scope | no | yes | per sequence | correct |
| `frames` | chunk range | yes | yes | yes | correct |
| `dependency_hash` | renderer build + codec identity + canonical projection | yes | yes | yes | correct |
| `profile_hash` | canonical profile incl. rendering profile | yes | yes | yes | correct |

No snapshot revision and no playback generation. **The artifact key already matches the target architecture.**
Projection fields: `deps.rs:208-226`, canonicalization `565+` (geometry, background, grading, tracks
incl. mute/hidden, clips incl. name/transform/trim/merged interiors/effects/keyframes, transitions,
fonts, assets).

Risks: fps is hashed as `f64` (`deps.rs:569`) rather than a rational timebase (HYPOTHESIS);
`AssetIdentityIndex` content basis not re-read in this task (UNVERIFIED).

### 3.3 `ChunkStatusTable` identity

`table.rs:33-40`: `{ snapshot_revision, profile_hash, chunks: FrameRange -> ChunkStatus { key, state, provenance } }`.
It is a **plan/session index**, not an artifact. Rebuilt by `service.rs::rebuild_table` (maintenance <= 5 Hz);
`sync_context` identity is `(revision, profile_hash)` (`service.rs:722`). Transport changes do not rebuild it.
A Ready chunk stays Ready across pause/seek. Red is `failed`/`cancelled` from bake outcomes
(`preview-render-bar.tsx:40-49`), not a transport mismatch.

### 3.4 Identity ownership

| Identity | Type | Owns | Must not own |
|---|---|---|---|
| Content/artifact | `PreviewSegmentKey` | pixels valid for projection + profile | playback session |
| Plan/index | `ChunkStatusTable.(snapshot_revision, profile_hash)` | freshness of chunk→key mapping | artifact validity |
| Hot-path memo | `ExpectedKeyMemo (revision, profile, frames)` | lookup speed | artifact validity |
| Playback/presentation | `FrameControl(generation, revision)` + ring gen/rev | delivery ordering/staleness | artifact reuse |
| Monitor domain | `PresentationDomain` + sidecar | exact display and ack | render cache |

**Exact conflation:** decoded frames are treated as content-valid only while their
*decode-time presentation stamp* equals the current one (`reader.rs:243-257`), even though
artifact content validity is separately provable by `PreviewSegmentKey`.

### 3.5 Snapshot revision classification

`preview_snapshot.invalidate()` is called from content-changing paths (project, media, mattes, VCS,
dispatch hook), not from `SetPlayhead` (`snapshot.rs:122-123`).

| Source | Class | Artifact validity | Publication freshness |
|---|---|---|---|
| clip/effect/keyframe edit | pixel-affecting | via dependency hash | yes |
| asset import/replacement | pixel-affecting | via dependency hash | yes |
| matte staging | pixel-affecting | via dependency hash | yes |
| project load / VCS | pixel-affecting | via dependency hash | yes |
| play/pause/seek/step | transport generation | no | presentation domain only |
| profile/dimensions | configuration | via profile hash | yes |
| playhead mirror | non-invalidating | no | no |

The revision is a **content-era token**. The defect is using it at the queue boundary as a proxy
for pixel validity when the dependency hash is available.

### 3.6 Worker commit

`worker.rs`: profile gate `239-258`; artifact check `314`; probe/validate `406-422`;
commit-only-if-current `424-447` recomputes the projection from a fresh snapshot and refuses on
hash mismatch; cancellation after the gate `449+`; table invalidation on commit `505`.
**ESTABLISHED:** an obsolete worker cannot publish. Residual: an edit between the fresh check and
`store.commit` leaves an unservable artifact (exact-key lookup) - wasted work/status, not wrong pixels.

### 3.7 Reader rejection conditions

| Line (`reader.rs`) | Condition | Action | Protects |
|---|---|---|---|
| 142-152 | disabled | close, clear, marker MAX | resource lifecycle |
| 176-189 | table revision != live | close, clear | content freshness (conservative) |
| 201-225 | rewind/far-behind/far-ahead | close, clear | positioning |
| 243-257 | queued gen/rev != current | close, clear | presentation + freshness |
| 259-278 | queued dimensions != config | close, clear | geometry |
| 366-374 | table revision != live at positioning | retry 200 ms | content freshness |
| 387-397 | artifact dimensions != config | retry | geometry |
| 398-399 | negative chunk start | retry | index validity |
| 409-421 | open failure / no cached segment | clear skip, retry | availability |

The table conditions are bounded waits (table rebuilds); the **queue flush** is the destructive one.

### 3.8 Presentation boundary

Cached pixels are published with the generation/revision current at publish
(`reader.rs:241-242, 299-304`), then the normal path applies: ring gate, `frame_stream` wire sequence
and sidecar registration, ORPV/native send, frontend upload, ack validated by
`acknowledge_on_state` against context/domain/sequence/generation/revision
(`commands/preview_stream.rs:172-213`). **No cache bypass exists. ESTABLISHED.**

### 3.9 Reproduction traces

**A. Bake -> Pause -> Resume:** pause bumps generation (`transport.rs:323`) and fences the domain;
reader table is unchanged; ahead queue frames carry the old generation and are flushed at publish
(`reader.rs:243-257`); resume repositions and re-decodes the **same artifact**. No rebake.

**B. Bake -> Seek -> Return:** identical to A (`transport.rs:462` bumps generation). The seek
invalidates the presentation domain and the decoded queue, not the artifact.

**C. Bake -> Effect edit -> same range:** revision bumps; reader flushes (`176-189`); in-flight bake
fails the commit gate (fresh projection hash differs, `424-447`); `rebuild_table` marks only chunks
whose key changed as missing. Unaffected chunks stay Ready.

**D. Old worker after edit:** refused by the commit gate.

**E. Cached artifact after seek:** current identity attached at publish; sidecar and ack remain exact;
an old-domain ack is fenced out.

### 3.10 Proposed corrected identity model

1. Keep `PreviewSegmentKey` unchanged.
2. Add `dependency_epoch` to `ChunkStatusTable`; the reader compares the epoch, not `snapshot_revision`
   (which stays for diagnostics/freshness).
3. Queue entries carry content identity (`dependency_hash`, profile hash, frame index, dimensions)
   plus a presentation stamp. At publish: discard if the frame index is not desired; discard if the
   current key for that frame differs; otherwise **re-stamp with the current generation/revision and publish**.
4. Keep all R0.1 presentation checks (ring gate, sidecar, exact ack).
5. Unify bake dimensions with live preview dimensions (two independent derivations today:
   `service.rs:633 monitor_bake_size` vs `transport.rs::preview_configure`).
6. Status entries keyed by artifact; distinguish `Cancelled` from `Failed`.

### 3.11 Minimal code changes (not implemented)

| File | Function | Change |
|---|---|---|
| `rust/engine/crates/octavius-preview-cache/src/table.rs` | `ChunkStatusTable` | add `dependency_epoch`; keep `snapshot_revision` |
| `apps/desktop/src-tauri/src/preview_render/service.rs` | `sync_context`, `rebuild_table` | compute epoch; preserve Ready by exact key; unify dimensions |
| `apps/desktop/src-tauri/src/preview_render/reader.rs` | `run`, positioning | epoch check; key-verified re-stamp; keep dimension/profile checks |
| `apps/desktop/src-tauri/src/preview_render/worker.rs` | commit path | keep gate; distinct terminal states |
| `apps/desktop/src-tauri/src/preview_render/status.rs` | state mapping | artifact-keyed status |
| `apps/editor-ui/src/features/editor/timeline/preview-render-bar.tsx` | colour map | Ready artifact must never be red |

### 3.12 Regression-test specification

| # | Test | Operation | Expected | Old defect detected |
|---|---|---|---|---|
| 1 | `baked_artifact_survives_pause_resume` | bake, pause, resume, resolve | same key Cached | queue flush discards decoded work |
| 2 | `baked_artifact_survives_seek_and_return` | bake, seek away/back | same key Cached | seek treated as artifact invalidation |
| 3 | `effect_edit_changes_dependency_hash` | edit one effect param | only affected keys change | stale projection reuse |
| 4 | `unrelated_edit_preserves_independent_chunk` | edit outside footprint | key unchanged | whole-sequence invalidation |
| 5 | `old_worker_cannot_commit_after_edit` | start bake, edit, finish | Stale, no commit | obsolete publication |
| 6 | `cached_frame_receives_current_presentation_identity` | cached frame after seek | current stamp; exact sidecar sequence | old identity reuse |
| 7 | `ahead_queue_frame_rejected_for_other_frame_index` | queue N, seek N+5 | N discarded | newest-wins without index check |
| 8 | `old_ack_cannot_confirm_new_frame` | ack old sequence | Stale | ack confusion |
| 9 | `profile_change_invalidates_incompatible_artifacts` | RGBA8 -> FP16 | miss | cross-profile reuse |
| 10 | `dimension_change_invalidates_incompatible_artifacts` | bake WxH, configure W/2 | miss or explicit scaling policy | dimension-blind reuse |
| 11 | `status_bar_reflects_artifact_key` | unrelated edit | unaffected chunk green | session-revision status |
| 12 | `cancelled_and_failed_are_distinct` | cancel vs fail | distinct states | ambiguous red |

Tests that only exercise mocks must not be described as GStreamer or WebView qualification.

### 3.13 Cross-contract risks

- **R0.1 presentation:** re-stamping must still pass sidecar/domain/exact ack. Validators:
  `monitor_presentation` (33 passed) and `webgpu-preview-contract` (13 passed).
- **Ring generation gate:** re-stamping is safe only with the content-key proof; otherwise it weakens
  stale-frame rejection. Required test: a queued frame for another frame index cannot publish.
- **Cache schema:** the table field is not a `PreviewSegmentKey` change; schema v3 unchanged.
  Validators: `octavius-preview-cache --lib` (74) and `bake_roundtrip` (1).
- **Geometry:** unifying dimensions must not silently change delivered resolution.
- **Memory:** retaining queue entries keeps the 192 MiB bound.

### 3.14 Uncertainties

- Whether bake and live dimensions actually differ in practice: **UNVERIFIED** (needs a runtime trace).
- Exact mapping of a superseded bake to red vs sky: **PARTIALLY VERIFIED**.
- `AssetIdentityIndex` content basis: **UNVERIFIED**.
- Rational timebase in the projection hash: **HYPOTHESIS**.

### 3.15 Completion-gate answers

1. Artifacts become unavailable because decoded frames carry decode-time presentation stamps that are
   flushed on transport changes (`reader.rs:243-257`; `transport.rs` generation bumps).
2. The field is `FrameControl.generation` (plus revision) at the queue boundary; table revision at positioning.
3. Pixel correctness: `PreviewSegmentKey` dependency/profile hashes, manifest/probe validation, commit gate.
4. Presentation correctness: ring gen/rev gate, presentation-domain fence, sidecar, exact ack.
5. Misplaced: presentation generation as a content test; session revision as artifact availability;
   duplicate geometry derivations.
6. Minimum correction: key-verified re-stamping, plan dependency epoch, unified geometry, unchanged R0.1 checks.
7. R0.1 preserved because no sidecar/ring/wire/ack contract changes.
8. The twelve tests above.
9. Files/owners in §3.11; O3 reviews any delivery-boundary change.

---

## 4. Whole-pipeline audit findings (from the earlier deep audit)

| ID | Finding | Confidence | State |
|---|---|---|---|
| F1 | Hardware decoder selection bypassed the safety policy (device1/NV/QSV missing) | ESTABLISHED | fixed in source; default path crash open |
| F2 | FP16 delivery does two full-frame conversions per frame (`render.rs:14-22, 229`) | ESTABLISHED | open |
| F3 | Baked reader invalidated by every transport transition/edit | ESTABLISHED | correction specified in §3 |
| F4 | In/Out bar non-determinism is structural (revision-keyed table, bake churn) | ESTABLISHED | open |
| F5 | Playhead has five interacting writers/gates | STRONG (complexity), HYPOTHESIS (exact snap) | trace needed |
| F6 | Newest-wins ring deliberately drops intermediate frames | ESTABLISHED | design tradeoff, per-mode policy needed |
| F7 | Memory amplification across independent caches | ESTABLISHED bounds, STRONG pressure | measurement needed |
| F8 | Non-separable 31x31 blur | ESTABLISHED | fixed in source today |
| F9 | >8-bit still acquisition blocks one worker up to 5 s | STRONG | open |
| F10 | Tests and production diverge on decoder policy | ESTABLISHED | force-sw mitigation in place |
| F11 | Allocation failures -> preroll timeout -> seek failure chain | ESTABLISHED from trace | needs post-fix runtime re-test |
| F12 | Full shell suite crashes in `igd12dxva64.dll` | ESTABLISHED (WER) | open default path |

---

## 5. Evidence log (this session)

| Command | Result |
|---|---|
| `cargo test -p ner-decoder decoder_policy --lib` | 11 passed |
| `cargo test --test decoder_init_policy_test` | 1 passed |
| `cargo test --test decoder_pipeline_selection_test` | 1 passed |
| `cargo test -p ner-color` | 65 passed |
| `cargo test -p ner-gpu --test executor_test` | 74 passed, 2 KI-30 flakes (serial: 2 passed) |
| `cargo test -p ner-renderer --lib` | 473 passed |
| `cargo test -p octavius-playback frame_cache` | 24 passed |
| `cargo test -p octavius-preview-cache --lib` | 74 passed |
| `cargo test -p octavius-preview-cache --test bake_roundtrip` | 1 passed (ffmpeg on PATH) |
| `cargo test -p octavius-tauri-shell --lib monitor_presentation` | 33 passed |
| `cargo test -p octavius-tauri-shell --lib` (default) | CRASH 0xC0000005 `igd12dxva64.dll` |
| `cargo test -p octavius-tauri-shell --lib` (`force-sw`) | 1334 passed, 8 failed, 1 ignored |
| `node --test` presentation contracts | 175 passed |
| `git diff --check` | clean (CRLF warnings only) |

Pre-existing failures observed under `force-sw`: cross-dissolve blend law (deterministic),
scene-fps projection, decoder instrumentation source grep, three empty-timeline duration tests,
perception timing (load), same-target resupersession (concurrency; passes alone).

---

## 6. Next steps, in approved order

1. Architecture review of §3.10-3.11 (Group 1B correction).
2. Implement 1B with the twelve regression tests; one owner per shared interface.
3. Fuse the FP16 delivery conversion (1C) with buffer reuse and fixture comparison.
4. Add the playhead transition trace and establish the single-authority contract (1E).
5. Measure actual peak residency, then design the coordinated memory budget (1D).
6. Define per-operation delivery modes for the ring (1F).
7. Re-run qualification: RGB8/FP16 playback, cache reuse after transport, memory plateau,
   playhead consistency, performance comparison.
8. Decide F1 golden re-lock (after visual review) and the default decoder-policy question.

---

## 7. Working-tree preservation

No commits, staging, pushes, resets, stashes or cleanup. All pre-existing modified and untracked
files are preserved. This document is a new untracked file.
