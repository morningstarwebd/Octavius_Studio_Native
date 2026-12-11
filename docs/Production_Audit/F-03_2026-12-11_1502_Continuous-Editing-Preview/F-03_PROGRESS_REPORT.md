# F-03 Progress Report — Preview Responsiveness During Continuous Editing

| Field | Value |
|---|---|
| Implementation | F-03 |
| Date | 2026-12-11 |
| Report created | 2026-12-11 15:02:56 +05:30 (IST) |
| Status | **Source-fixed (one confirmed defect) · Unit-tested: compiled, execution blocked by missing GStreamer DLLs · Not runtime-qualified** |
| Next step | Awaiting review. F-08 not started. |

## 1. Existing implementation inspected (Phase 1 trace)

Edit path: facade dispatch → Rust store apply → `note_preview_content_edit`
→ `preview_snapshot.invalidate()` (revision++ under the cache lock) +
rebuilder wake. Rebuilder thread (`snapshot_rebuilder_main`): on
`rebuild_due()`, sleeps a 40 ms settle window (burst coalescing), then
`ensure_snapshot` clones the project under the store lock and builds off-lock
under `SNAPSHOT_BUDGET`, single-flight via `try_begin_build`. Render loop
serves `preview_snapshot.current()` / reuse slot (stale-while-revalidate),
calling `ensure_snapshot` inline **only when no snapshot has ever been
published** (cold start, documented). Publication was via
`publish_if_current(snap, expected_revision)` — accepted only if the cache
revision had not moved since the build started.

Answers to the Phase-1 questions:

- **Redundant rebuilds per burst?** No — settle window + single-flight +
  `is_fresh`/`rebuild_due` gating (complete+current ⇒ no-op; incomplete ⇒
  8 s retry pacing). One builder thread, no queue ⇒ no unbounded work or
  memory growth (single `Arc` slot replaced atomically).
- **Older rebuild overwriting newer?** No — `publish_if_current` discard +
  invalidate-under-lock stamp protection (pre-existing, correct).
- **Renderer blocks on rebuild?** Only cold-start (no snapshot ever
  published): inline build or bounded 3 s join poll. Warm path never blocks:
  serves last valid snapshot. Scrub/still paths call `ensure_snapshot`
  synchronously but on their own request threads (by design).
- **Last snapshot usable during rebuild?** Yes — kept, served, and reported
  via `render-loop.snapshot-stale-serve`; reuse slot records the snapshot's
  own revision and never re-labels it.
- **Stale detection?** Yes — monotonic snapshot revision vs cache revision
  (`is_fresh`, `snapshot_is_stale`, epoch pair in the reuse slot).
- **Starvation under continuous edits?** **YES — confirmed defect (below).**

## 2. Confirmed defect + exact root cause

**Publication starvation:** `publish_if_current` rejected a build whenever
*any* invalidation landed during the build. `ensure_snapshot` captured
`expected_revision` at entry, cloned the project, built for up to
`SNAPSHOT_BUDGET`, then required the revision to be unchanged. Under
continuous editing (e.g. a slider/drag dispatching render-relevant edits at
frame rate while a build takes longer than the inter-edit gap), every build
overlapped some edit ⇒ every build was discarded
(`render.snapshot.discarded-stale-build`) ⇒ the preview froze on the
pre-gesture snapshot for the entire gesture, publishing only after edits
paused long enough for one full zero-edit build window. The rebuilder also
burned full builds back-to-back discarding each. This is the classic
discard-on-any-change livelock the settle window was meant to avoid, one
level down: coalescing limited *how often* builds start, not whether they
could ever finish publishing.

## 3. Fix (smallest correction, existing contracts preserved)

Clone-consistent stamping + monotonic publication — no scheduling changes,
no new threads/queues, rebuilder/settle/reuse/render paths untouched:

- `ensure_snapshot` now reads `clone_revision` immediately **before** the
  store-locked project clone. Stamp ≤ content always: the clone (under the
  store lock) contains every edit the pre-clone revision accounts for, and
  any edit landing later only makes the stamp honestly older — never newer
  than the content. (Dispatch applies under the store lock and invalidates
  after releasing it, so the stamp can lag content by at most the
  apply→invalidate gap; the safe direction.)
- New `SnapshotCache::publish_monotonic(snap)`: stores the snapshot unless
  the cache already holds a **newer-stamped** one. An overlapped build now
  publishes at its clone-era stamp: `is_fresh()` stays false and
  `rebuild_due()` stays true (next pass rebuilds to the newest revision),
  but the preview advances in build-sized steps instead of freezing for
  the whole gesture. Older-over-newer overwrite remains impossible.
- `publish_if_current` kept unchanged (its discard contract + existing test
  remain valid for callers that stamp at publish time; `ensure_snapshot`
  no longer uses it).

Preserved: non-blocking render thread (still serves `current()`), settle
coalescing, single-flight build claim, last-valid-snapshot serving,
monotonic revision correctness (stamps never exceed content era; cache
never regresses), store ownership, cold-start join bound.

## 4. Files changed

| File | Change |
|---|---|
| `apps/desktop/src-tauri/src/preview_pipeline/snapshot.rs` (+22) | `publish_monotonic` + contract docs |
| `apps/desktop/src-tauri/src/preview_loop/warmer_and_rebuilder.rs` (+10/−4) | Clone-era stamp capture; monotonic publish in `ensure_snapshot` |
| `apps/desktop/src-tauri/src/preview_pipeline/tests.rs` (+42) | 2 F-03 tests |

Diffstat: 3 files, +74/−4. F-10/F-11/preroll untouched; no facade/store changes.

## 5. Tests and results (attempt log)

| # | Attempt | Result |
|---|---|---|
| 1 | Trace edit→invalidate→rebuild→publish→serve path; read cache + rebuilder + render consumption | Starvation mechanism confirmed by inspection; other Phase-1 questions answered "already correct" with file evidence |
| 2 | Implement clone-stamp + monotonic publish + 2 tests | Complete |
| 3 | `cargo test -p octavius-tauri-shell publish_monotonic` (single attempt) | **Compiled successfully** (test profile finished, warnings only); binary **failed to start**: `STATUS_DLL_NOT_FOUND (0xc0000135)` — known missing GStreamer runtime DLLs. Not retried further per instruction. |

**Total attempts: 3.** New tests (compiled, not executed):
`publish_monotonic_never_overwrites_newer_snapshot_f03` (older stamp
rejected, newer/equal accepted) and
`publish_monotonic_keeps_build_that_overlapped_invalidation_f03`
(overlapped build publishes at clone stamp, reads stale, rebuild still due).
Existing tests covering the surrounding contracts (single-flight claim,
discard-on-invalidate for `publish_if_current`, incomplete-never-fresh,
ensure-on-timeout keeps previous, reuse-slot era rules) were **not**
modified and remain source-compatible; their execution is blocked by the
same DLL absence.

## 6. Runtime measurements

**None available.** The pipeline already emits the right counters
(`render.snapshot.discarded-stale-build`, `published`, `build.timeout`,
`render-loop.snapshot-stale-serve`, build/clone perf traces), but no live
shell session was run in this task, so no rebuild-frequency, publication
latency, render-thread blocking, or stale-serve measurements exist.
No benchmark launched (per instruction).

## 7. Explicitly unverified runtime behaviour

- Actual preview responsiveness during a sustained slider/drag gesture
  (frame delivery continuity, perceived lag) with the monotonic publish.
- Whether real edit rates vs `SNAPSHOT_BUDGET` build times still produce
  visible publish gaps (expected: bounded by build duration, by design).
- Cold-start join behaviour under load (pre-existing, unchanged).
- Rebuilder CPU burn during continuous edits (builds now publish and are
  followed by settle-gated rebuilds only while edits continue — bounded by
  single thread + settle, but unmeasured).
- Scrub/still synchronous `ensure_snapshot` latency (pre-existing design).

## 8. Residual limitations

1. During continuous editing the preview can still lag edits by up to one
   build duration (inherent stale-while-revalidate); newest revision
   publishes after the gesture settles + one build.
2. Stamp can lag content by the apply→invalidate gap (safe direction:
   pixels newer than stamp; freshness never falsely claimed beyond the
   clone era because `is_fresh` compares stamps).
3. `publish_if_current`'s discard contract remains for its remaining
   callers (`publish()`); two publish policies now coexist by design
   (stamp-at-clone vs stamp-at-publish).

## 9. Qualification status

**Source-fixed · Unit-tested: compiled-not-executed (GStreamer DLL blocker,
precise cause: shell test binary statically imports missing GStreamer
runtime DLLs) · Runtime measurements: none · NOT runtime-qualified.**
No qualification beyond source level is claimed.

**Stopping here. F-08 not started, pending review.**
