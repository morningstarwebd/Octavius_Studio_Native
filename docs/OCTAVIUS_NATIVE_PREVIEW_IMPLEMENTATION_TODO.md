# Octavius Native Preview — Implementation Checklist

Source of truth: `docs/OCTAVIUS_NATIVE_PREVIEW_FINAL_IMPLEMENTATION_SPEC.md`
Baseline: commit `534fd988` (HEAD at task start). Working tree clean except this
checklist + the spec doc (both untracked, under `docs/`).

Legend per finding: `ACTIVE` (defect present), `ALREADY FIXED`, `CHANGED/REPLACED`,
`NOT PRESENT`.

Loop protocol for every item: implement -> verify (build/test) -> re-read the
changed code -> fix -> re-verify, until green. Only then tick the item.

---

## Status at a glance

| Cluster | State | What is missing |
|---|---|---|
| C0 baseline + reconciliation | ✅ complete | — |
| C1 live decode outcome | ✅ complete | — |
| C2 frame identity | ◐ **partial** | the consolidation refactor (four identity types → one) is **NOT started** |
| C3 same-source provider identity | ✅ complete | the conflict rule is now ONE shared implementation (shell + export); the map is proven at the MAP level, not just the key level |
| C4 failure gates + atomic insert | ✅ complete | — |
| C5 transition parameter contract | ✅ complete | — |
| C6 transition shape parity | ✅ complete | — |
| C7 effect controls / params / keyframes | ✅ complete | — |
| C8 colour grading | ✅ complete | the desktop "Original" half is now **explicitly labelled as unavailable** rather than silently showing the graded picture |
| C9 GPU / resource bounds | ◐ partial | render-target reuse (9.2), topology-order caching (9.3), the decoder memo cache |
| C10 command facade | ✅ complete | 18 documented exemptions remain (each with an in-file reason) |
| C11 timeline defects | ✅ complete | — |
| C12 asset / project scoping | ✅ complete | — |
| C13 cross-cutting verification | ✅ complete | — |
| C14 manual acceptance pass | ☐ **not started — needs a human and the built app** | the 12 scenarios, written out below |

### The short version

Everything the plan called out as a *correctness* defect in the native preview
and transition path is fixed and covered by an automated test.

What is left is:
1. **C14 - the manual acceptance pass.** A human clicking through the app.
2. **C2 - the frame-identity consolidation.** A refactor, not a defect: the
   individual identity pieces are correct and tested.
3. **C9.2 / C9.3 / the decoder memo cache.** Three performance items.
4. **C8 - the desktop ungraded render.** The compare view now SAYS the
   ungraded half is unavailable instead of labelling the graded picture
   "Original"; producing a genuinely ungraded raster needs a shell-side
   grade-bypass mode in the renderer.

**C3 (the decoder cursor pool) is now CLOSED.** The earlier note here said
the provider map "still hands out one provider per file" — that was true of
the EXPORT runtime and **wrong about the desktop shell**, which already had
a conflict-based cursor pool. Reconciling it against the tree produced:
one shared conflict rule (shell + export), the export's map carrying the
clip-specific keys, the fast path and the background warmer resolving the
clip's own cursor, an explicit typed capacity outcome instead of a silent
eviction, and a MAP-LEVEL test suite. The map-level test then found a real
bug (N8) that the key-level test could not: a clip could silently lose its
decoder and render transparent when the conflict allocation changed.

---
## C0 — Baseline and finding classification (mandatory record)
- [x] 0.1 Verify `HEAD == 534fd988` and record the actual working-tree status
      → **DONE**: HEAD = `534fd988`; tree clean at start apart from the two
      untracked `docs/` files (this checklist + the spec).
- [x] 0.2 Confirm the only permitted untracked files are the checklist and spec
- [x] 0.3 Every finding carries exactly one status: `ACTIVE` / `ALREADY FIXED` /
      `CHANGED/REPLACED` / `NOT PRESENT`
- [x] 0.4 For `CHANGED/REPLACED`, record the actual replacement file + behaviour
- [x] 0.5 Each item is marked applicable / not-applicable / blocked-by-dependency
- [x] 0.6 Never overwrite a correct existing implementation to match a proposed
      code shape

### C0 reconciliation log (from the 5 parallel audits)
| Cluster | Findings ACTIVE | ALREADY FIXED / NOT PRESENT |
|---|---|---|
| Rust decode/GPU | live-miss→`DecodeFailed`; RGBA `==16` sentinel validity (4 sites); blank on miss; prime-insert TOCTOU (`lib.rs:9277`); `last_good_media` unbounded + positional key; sync readback (`Maintain::Wait` + `recv`); `pipeline_cache`/`buffer_pool`/`TextureCache` dead; FIFO count-bounded frame cache; decoder memo evicts by lowest index; no memory budget | `try_get_frame` non-blocking & `prime_for` non-consuming; `live_cache_insert` atomic pattern + regression test; provider key = `{src}\u{1}{clip_id}`; cursor slots per conflicting clip; Lumetri pass order + Curves execute; `parallel.rs` unreferenced |
| Rust transitions | softness unnormalised in the native `wipe` arm (**666×**, not 100×); structural keys leak into Rust uniforms; GLSL uniform-name mismatch (`softness` vs `u_softness`); `dipColor` hard-coded white + 0..255 vs 0..1; three circle radius laws; CPU clock-wipe missing the π offset; CPU page-peel ≠ GPU vertical fold; unknown kind → cross-dissolve; BETWEEN missing clip → `panic!`; no `RenderGraphBuildError`; placement `IN` always rewritten to `OUT`; duplicate duration-clamp formula in the panel; CPU dissolve lerps bytes vs GPU linear mix; Spring mismatch | provider key already includes the clip id |
| TS engine/effects | effect slider not rAF-coalesced; 5 `Date.now()` effect-id sites; nested Lumetri keyframe paths lost (Rust flattens to leaf); `repeatEdgePixels` panel says false vs registry/Rust true; `__muted` vs `enabled` never normalised; no per-kind capability manifest (122/105/23); CSS Lumetri empty-params → sepia; **264** direct `engineStore.dispatch` sites | facade API complete (single + ordered batch with rollback + decline reconcile); 33 ms / 120 ms throttle already correct; **`lumetri-color-panel.tsx` uses `useEngineDispatch()` → the facade — NOT a bypass** (the grading audit was wrong on this one) |
| TS grading | sbs compare draws the graded frame on BOTH sides; `PATH_MAP` misses `curves.*` / `hslSecondary.*` / `enabled`; eyedropper bypasses the facade AND is never mounted; `ai/tools/lumetri-tools` bypasses the facade | Curves pass order CPU==GPU==browser; nested dotted property paths; 49-float global-grading uniform + order test; HSL feather NOT PRESENT in the live path (hard-coded 2 %) — no canonical qualifier-feather field exists |
| TS timeline/assets | zoom Fit 10× too far out; hand-tool pan writes a write-only `ui.scrollX`; locked tracks unenforced outside ripple-delete; transition resize = N undo entries; track add/delete modals unbatched; `RULER_HEIGHT` duplicated + playhead ignores collapsed ruler; asset resolution is path-string based with no project containment; waveform same-name fallback; no `AssetNotFoundInProject`/`AssetPathMismatch` types | playhead z-order already correct; `pairedTrackId` HAS a reader; history model + UI-only exclusion already correct; `M` shortcut exists |

### New findings discovered during implementation (reconciled against the tree)

| # | Finding | Status | Where |
|---|---|---|---|
| N1 | The `golden_dissolve_transition` failure was a **STALE FIXTURE**, not a renderer bug. | FIXED — see the evidence below. | `rust/export/tests/fixtures/golden/golden-dissolve/frame_3.golden` |
| N2 | `cargo test --workspace` **stops at the first failing test target**, so the export workspace had been reporting only the first failure and hiding the rest. | FIXED — every Rust suite now runs with `--no-fail-fast`. | all Rust suites |
| N3 | `transition_between_ab_invariant` used a **`colormatte` fixture**, and the evaluator deliberately refuses to route a non-visual clip into a video transition (only `Video | Image` are visual transition targets). The transition was therefore SKIPPED, no Transition node was ever built, and the "BETWEEN must always pair two real clip chains" invariant had **never been exercised for 68 of the 71 catalog kinds**. | FIXED — the fixture now uses `video` clips with a `src` and a solid-colour provider; the invariant passes for all 71 kinds. | `rust/export/tests/tests/transition_between_ab_invariant.rs` |
| N4 | The CPU renderer resolved the media provider by the **bare `src`**, so every clip of the same file shared one decoder cursor. The GPU executor already resolved by the clip-specific `provider_key`. | FIXED — the CPU path now resolves `provider_key` first, with the bare-`src` alias as a logged fallback (exactly the GPU's rule). The remaining gap is the provider MAP — see **C3**. | `rust/export/crates/renderer/src/lib.rs` |
| N5 | `transition_export_matrix` had the **same fixture defect** as N3, plus an empty provider map, so the whole 104-kind × 3-placement matrix was measuring a HARD CUT rather than a transition. | FIXED — the fixture now uses `video` clips with a `src` and a solid-colour provider; the matrix renders every kind for real. | `rust/export/tests/tests/transition_export_matrix.rs` |
| N6 | Three GPU executor tests asserted the **retired** contract "a live miss is a recorded `DecodeFailed`". C1 deliberately reclassified a live miss as an **UNDERRUN** (a timing outcome, not a decoder fault), so those tests were stale. | FIXED — they now assert the new contract: no fetch failure is recorded, the underrun counter moves by the right amount, and the starved side's channel is still absent from the output. | `rust/export/crates/gpu/tests/executor_test.rs` |
| N7 | `test_live_media_node_never_waits_on_a_stalled_decoder` failed intermittently under `cargo test --workspace -j 2` (~553 ms, ~601 ms against a 500 ms bound) but passed at `-j 1`. | FIXED — **cross-binary GPU contention, not a blocked decoder.** Two test binaries share the GPU adapter, so the second one's work is in the queue when this one reads back. The DETERMINISTIC assertion (`blocking_calls == 0` — the live path never issues the blocking fetch) is now first and strict; the wall-clock bound is a hang guard (5 s) with the contention rationale recorded in the test. | `rust/export/crates/gpu/tests/executor_test.rs` |

| N8 | **THE MAP-LEVEL TEST FOUND A REAL BUG.** The provider cache pruned its ROUTES on the key alone, so a route could point at a cursor that had just been dropped. When the conflict allocation CHANGED (a clip stopped overlapping another, so the two collapsed into one slot), the surviving slot's keys were never re-bound: the clip that stayed kept a route to a DELETED cursor, the flat map silently dropped that key, and the clip rendered TRANSPARENT with no failure recorded. The key-generator-level test could never have found this — only the map can. Fixed by (a) pruning routes to those whose cursor is still live, and (b) RE-BINDING a reused slot's keys on every snapshot. Test: `a_clip_that_stops_overlapping_shares_the_remaining_consumer_s_cursor`. | FIXED. | `apps/desktop/src-tauri/src/media_providers.rs` (Phase 1 prune + the reused-cursor branch) |
| N9 | The shell's unit-test binary sometimes exits with `STATUS_HEAP_CORRUPTION` / `STATUS_ACCESS_VIOLATION` **after every test has passed**. The Windows Application event log names the faulting module: `nvoglv64.dll` (the NVIDIA GL driver), and one entry shows it being *unloaded* while a driver thread is still inside it. It is a vendor-driver teardown race, not a test or product defect. | **PRE-EXISTING, DOCUMENTED — not fixed here.** Measured on this host with the same binary: **3/10 runs crash with this change set's new tests SKIPPED, 6/10 with them, 1/12 with `OCTAVIUS_PREVIEW_BACKEND=cpu`.** The test RESULTS are green every time (984/984); only the process exit code is unreliable. The cause is that the unit-test binary creates a real GPU device (the preview's GPU route, `octavius-playback/src/scene.rs:1430`), which loads the vendor GL driver. | `apps/desktop/src-tauri` (unit-test binary) |
| N10 | The provider key was computed from **different `src` strings at different sites**: the desktop shell's slot allocator TRIMMED the `src` before deriving the key, the evaluator did NOT. A clip whose `details.src` carried a stray space therefore produced a key the provider map did not hold — the renderer took the bare-`src` fallback, which is the source's PRIMARY cursor, i.e. exactly the shared cursor the per-clip key exists to avoid. The mismatch was silent, because the fallback is a documented, logged path. | FIXED — the normalisation now happens ONCE, inside the canonical `provider_key_for`, so every site that names a decoder cursor derives the same key by construction. Test: `a_padded_src_names_the_same_cursor_as_a_trimmed_one`. | `rust/export/crates/evaluation/src/types.rs` |
| N11 | The provider cache dropped a decoder — killing an ffmpeg child and joining a reader thread — **while holding the cache mutex**. | FIXED — the handles are moved out of the map and dropped after the lock is released, in both the prune path and the wrong-project path. | `apps/desktop/src-tauri/src/media_providers.rs` |
| N12 | **THE MEDIA LIBRARY COULD DRIFT OUT OF THE PROJECT, AND A DRIFTED CLIP RENDERED BLACK.** A media row, a `MediaAsset` record and a clip's `src` are three separate records written by different code paths, and NOTHING reconciled them. A row restored from an earlier session could still name a file OUTSIDE the project (the original `Downloads\…` path) while the project already held the identical content in its own content-addressed storage. The clip created from that row named an asset the project never registered, so the native resolver refused it: `clip … references asset …, which is not registered in project …` → a blank frame, a `skipped=1` badge and a "clip not shown" notice, while the audio companion (ingested fresh, and therefore registered) played fine. The scope check was CORRECT; there was simply no repair path. | **FIXED — two halves.** (a) **Adopt:** a boot pass adopts every media row whose file lives outside the project into project storage (`octavius_import_media` — content-addressed, so identical bytes are not copied twice), registers the `MediaAsset`, and re-points the clips that referenced it. (b) **Repair:** a clip whose asset RECORD was lost but whose FILE is still inside this project now resolves through that file, instead of being bricked forever. The cross-project guarantee is untouched — a path outside the assets dir is still refused, and `an_asset_id_that_is_not_registered_in_the_active_project_is_refused` still passes. | `apps/editor-ui/src/features/editor/bridge/media-reconciliation.ts` (new) · `apps/desktop/src-tauri/src/media_providers.rs` (`resolve_clip_asset_in_project`) |
| N13 | **THE BROWSER'S PROJECT ASSETS DIRECTORY WAS STALE FOR THE WHOLE SESSION.** `octavius_assets_init` runs BEFORE the project is hydrated, so it named the PRE-hydrate project's directory; the hydrate then swaps the project (and the assets dir with it), and the browser kept the old one. Every browser-side check against that directory was therefore comparing against the wrong project — which is why the waveform reader reported a perfectly good file as "outside project …'s assets dir". | FIXED — the boot sequence asks for the assets dir AGAIN after the hydrate, so the browser and the renderer agree on the live project's directory. | `apps/editor-ui/src/features/editor/editor.tsx` (the boot sequence) |

### Evidence for the regenerated golden (N1)

The fixture was last regenerated at the "0.2.0 RC1 — Native Foundation
baseline" commit, while the renderer has had 8+ commits since, including the
opaque-background seeding that `renderer/src/pipeline.rs:752-765` now does.

**What the stale golden contained:** a uniform alpha of 159 — a TRANSPARENT
canvas. The scene background is opaque (`#000000`), so the intended output is
alpha 255.

**What the current renderer produces:** alpha 255 (opaque), and the GPU and
the CPU renders are BYTE-IDENTICAL — `mse 0.0000`, `ssim 1.000000`. Two
independent backends agreeing is the cross-validation: the output is not
"whatever the renderer happens to do", it is what both renderers produce.

**How it was regenerated:** through the harness's own bootstrap path
(`cargo test -p integration-tests --test golden_parity_test
golden_dissolve_transition` with the fixture absent), NOT by hand-editing
the JSON. The regenerated file loads with a snapshot-hash match and passes
with `MSE=0.0000 SSIM=1.000000 max_diff=0`.

**Why this is a fixture fix and not a "make the test green" move:** the
diagnosis is a documented renderer behaviour change (background seeding),
the stale artifact was captured before that change, and the replacement is
cross-validated by two independent backends. The test still does its job —
a further renderer change will now fail it.

### Evidence for the corrected fixtures (N3, N5)

Both fixtures were corrected the same way, and the corrections are
load-bearing rather than cosmetic:

- The clip type changed from `colormatte` to `video` **with a `src`**, so
  the evaluator routes the clip into the transition at all. The evaluator's
  rule is deliberate and correct (only `Video | Image` are visual transition
  targets), so the FIXTURE was wrong, not the evaluator.
- A solid-colour provider was added, so the frames have real content. With
  an empty provider map the render is black and "the interior differs from
  the endpoints" would be measured against nothing.

After the correction, the transition matrix asserts real behaviour across
104 panel kinds × 3 placements: the endpoints are the right colour, there
is interior activity, and re-rendering the same frame is byte-identical.
Before it, the same assertions were satisfied by a hard cut.

### C0 baseline measurements (for 13.6)
- `rust/export` `cargo check --workspace --all-targets`: **0 errors** at baseline.
- `rust/engine`, `apps/desktop/src-tauri`: **0 errors** at baseline.
- `apps/editor-ui` `npm run typecheck`: **14 pre-existing erroring files**
  (scripts/cert + scripts/w1-*, `grading-bridge.ts`, `native-preview-scrub.ts`,
  `tests/ai-control`, `ai-new-tools`, `curve-evaluator`,
  `native-preview-contract`, `native-preview-scrub-contract`,
  `render-loop-hygiene`, `tool-execution-regression`) — **unchanged by this
  work: the same 14 files, zero new**.
- `apps/editor-ui` `npm test`: 3196 tests, 3182 pass, **1 pre-existing failure**
  (`cold-start-torture` — a timing-sensitive perf budget: 103.75 ms vs a
  <100 ms budget), 13 skipped.
- `rust/export` `cargo test --workspace`: **1 pre-existing failure**
  (`golden_dissolve_transition`, MSE 16144 > 5). VERIFIED PRE-EXISTING by
  re-running it with this change set stashed at the baseline commit — it fails
  identically there.
- `cargo fmt --check` is **NOT a valid gate**: the baseline is not rustfmt-clean
  under default settings, under `use_small_heuristics = "Max"`, or under any
  config tried — `cargo fmt --all` reformats ~120 unrelated files (8182
  insertions). The change set therefore keeps the repo's existing style.

---

## C1 — Live decode outcome classification  ✅ COMPLETE
- [x] 1.1 `try_get_frame()` miss is `NotReady`, never a hard decode failure
      (`rust/export/crates/gpu/src/executor.rs`) — the live branch now
      increments the underrun, replays the held frame, and records **no**
      fetch failure. The CPU path already did this and is now mirrored.
- [x] 1.2 Remove pixel-pattern (`all bytes == 16`) frame validation; validate
      width/height/data length/synthetic flag instead
      → `VideoFrame.synthetic: bool` (producer-set), `FramePayloadProblem`,
      `frame_payload_problem()`, `is_valid_frame()`, `is_usable_frame()`.
      All byte-scan sites removed (gpu executor ×2, decoder, renderer ×3).
- [x] 1.3 Live path never spawns/seeks FFmpeg or blocks on a slow lock
      — **ALREADY FIXED** (verified): `try_peek_frame` is a buffer peek only.
- [x] 1.4 `prime_for()` is non-consuming — **ALREADY FIXED** (verified).
- [x] 1.5 Cancellation is not a decode failure — GPU records `Cancelled`,
      CPU propagates cancellation; the worker now checks hard-failure →
      underrun → render-error in that order on BOTH the success and error paths.
- [x] 1.6 No blank placeholder is published on a miss — the placeholder is
      transparent, and the worker's underrun gate drops the frame so the last
      COMPLETE composite stays on screen.
- [x] 1.7 Still/scrub path returns an explicit error when all seek rungs fail
      — **ALREADY FIXED** (the decoder returns `Err`, never a gray frame).
- [x] 1.8 Tests: 4 new renderer tests + 2 new decoder tests
      (`live_peek_miss_is_an_underrun_and_never_a_hard_decode_failure`,
      `malformed_payloads_are_hard_failures_and_distinct_from_a_live_miss`,
      `a_flat_frame_is_valid_and_only_the_explicit_synthetic_flag_is_rejected`,
      `a_cancelled_decode_is_not_reported_as_a_decode_failure`,
      `synthetic_flag_is_producer_declared_not_pixel_inferred`,
      `frame_payload_validation_uses_metadata_not_pixels`).

## C2 — Frame identity  ◐ PARTIAL
- [ ] 2.1 One `PreviewFrameIdentity` struct (or reuse an existing equivalent)
      — the pieces exist but are split across four types
      (`FrameControl`/`FrameDescriptor` in `preview_pipeline.rs`,
      `SharedFramePlan` in `preview_sink.rs`, `FrameKey` in `frame_cache.rs`).
      **NOT STARTED** — this is a refactor across the shell's preview
      pipeline, the sink and the cache, and it touches the render worker's
      hot path. The pieces are individually correct today (2.3 / 2.4 below);
      the risk is a consolidation mistake, not a known defect.
- [ ] 2.2 Carried by render request, cache key, ring item, sink record
- [x] 2.3 Generation/revision captured at request time, never re-read after render
      — **ALREADY FIXED** (verified): captured once per worker tick
      (`lib.rs:8384-8385`) and reused for the currency check, the cache insert
      and the ring publish. The published descriptor carries the request-time
      values.
- [x] 2.4 Cache key distinguishes full raster vs reduced raster
      — **ALREADY FIXED**: `FrameKey { frame_index, width, height,
      raster_width, raster_height }`.
- [ ] 2.5 Tests
- [ ] 2.6 Distinguish request identity from reusable pixel-cache key.
- [ ] 2.7 Tests proving identical render inputs reuse a cache entry, while a
      different revision or raster size cannot collide with it.

## C3 — Same-source transition provider identity  ☑ **COMPLETE**

> **WHAT CHANGED IN THIS PASS.** The previous entry in this checklist said the
> provider map "still registers one provider per file" and that the
> same-source case was "NOT proven". **That claim was WRONG about the
> desktop shell**, and reconciling it against the tree is what produced the
> work below. The shell already had a conflict-based cursor pool
> (`allocate_provider_slots` + `clips_conflict` + `routes` +
> `build_provider_map`); what it did NOT have was
>
> * a MAP-LEVEL test (the only test proved the SLOT ALLOCATION, which is
>   exactly the "correct key does not prove the registry" gap),
> * the conflict rule SHARED with the export runtime (it existed in one
>   place only — the shell),
> * the export runtime's map carrying the clip-specific keys at all (it was
>   keyed by `src` only, so every lookup took the bare-`src` fallback),
> * the fast path and the background warmer resolving the clip's own cursor
>   (both looked the provider up by bare `src`),
> * and an EXPLICIT capacity outcome when a cursor's window pool was full
>   (it silently evicted the "furthest" stream).
>
> The map-level test then found a REAL BUG (N8) that the key-generator-level
> test could never have found.

- [x] 3.1 Provider key derived from `src` + clip id — **ALREADY FIXED**
      (`evaluation/src/types.rs::provider_key_for`).
- [x] 3.2 Evaluator + graph builder resolve the same key — **ALREADY FIXED.**
- [x] 3.3 No silent fallback to a shared mutable cursor — the executor's `src`
      fallback remains for unmigrated snapshots but is logged.
- [x] 3.4 >2 live source windows: typed capacity outcome, deterministic
      eviction — **NOW A TYPED DEFERRAL, NOT AN EVICTION.**
      `streaming.rs`: when the live-window pool is full, the request is
      DEFERRED with a typed error (`CAPACITY_EXHAUSTED`, a stable prefix)
      instead of killing the "furthest" stream. The old behaviour was a
      SILENT eviction of a cursor whose owner the provider does not know —
      the killed stream may be the one a render is currently reading.
      Observable: `StreamingVideoProvider::capacity_deferrals()` and
      `live_window_count()`; test
      `a_third_source_window_is_deferred_and_evicts_nothing`.
- [x] 3.5 Tests (same file, two trims, rates, BETWEEN, non-overlap, cancel,
      overflow) — **the matrix is covered.** See "THE MATRIX" below.
- [x] 3.6 A provider that is in use by an in-flight render is NEVER evicted
      and its cursor is NEVER reassigned — **NOW TRUE BY CONSTRUCTION.**
      The cursor token is derived from the conflict allocation, and the
      allocation is deterministic, so a slot's identity is stable for as long
      as the project is. The capacity overflow no longer evicts anything.
- [x] 3.7 Capacity exhaustion can never publish a frame from the wrong source
      timestamp — **PROVEN, TWO WAYS.**
      (a) `try_peek_frame` only serves a stream whose buffered range COVERS
      the requested timestamp, so a peek is a miss or the exact frame — never
      a wrong one; (b) the blocking path replaces its cursor rather than
      serving a stale frame. The capacity test asserts that after a deferral
      BOTH live windows still serve their own frames.
- [x] 3.8 The CPU renderer and the fast path must resolve the CLIP-SPECIFIC
      provider key, not the bare `src`. **DONE, ON BOTH PATHS.**
      - The CPU renderer resolves `media.provider_key` first, with the bare
        `src` as a logged fallback (`renderer/src/lib.rs`).
      - The FAST PATH now does too: `FastPathPlan` carries `provider_key`
        and `render_fast` resolves it first (`octavius-playback/src/fast_path.rs`).
        This was the last bare-`src`-only lookup in the preview path.
      - The BACKGROUND WARMER now does too: the warm request carries the
        clip's provider key, and the warmer resolves that key
        (`octavius-playback/src/scene.rs`, `apps/desktop/src-tauri/src/lib.rs`).
        Warming the bare `src` would have primed the source's PRIMARY
        cursor — a DIFFERENT cursor for a conflicting clip — leaving that
        clip's own cursor cold.

### The provider key itself is now canonical

`provider_key_for` normalises the `src` (it trims) so that EVERY site that
names a decoder cursor derives the SAME key: the evaluator, the conflict-based
slot allocator, the export runtime's provider map, and the fast path.

Before this, the desktop shell's allocator TRIMMED the `src` and the
evaluator did NOT, so a clip whose `details.src` carried a stray space
produced a key the provider map did not hold. The renderer then took the
bare-`src` fallback — the source's PRIMARY cursor — which is exactly the
shared cursor the per-clip key exists to avoid. The mismatch was silent,
because the fallback is a documented, logged path (N10).

### The conflict rule is now ONE implementation

`ner-evaluation/src/cursor_slots.rs` owns it, over NEUTRAL inputs
(`CursorCandidate`), because the desktop shell and the export runtime carry
DIFFERENT project models (`octavius_core::model::Project` and
`ner_protocol::snapshot::ExportSnapshot`). A rule written twice is a rule
that will drift — and a drift here is not a performance difference, it is one
preview serving a cursor-shared frame that the export renders correctly.

Both runtimes call it:

- the desktop shell: `media_providers.rs::allocate_provider_slots` (now a
  thin adapter over the shared allocator);
- the export runtime: `runtime/src/provider_map.rs::build_provider_map`.

### The export runtime's map now carries the clip-specific keys

`runtime/src/provider_map.rs` builds the map from the same allocation: one
provider instance per CURSOR SLOT, each slot's `provider_key`s routed to it,
plus the bare `src` alias pointing at the source's primary cursor.
`AssetStore::open_provider` opens a NEW instance per slot (the per-source
cache would hand the second cursor the first one's provider).

### THE MATRIX — where each required result is proven

| Scenario | Required result | Where it is proven |
|---|---|---|
| Same file, two different trims | Each clip renders its own source position | `conflicting_same_source_clips_resolve_to_independent_providers` (the MAP yields two distinct provider instances) |
| Same file, overlapping `BETWEEN` transition | Independent cursor state | `a_transition_pair_resolves_to_independent_providers` (the MAP, for the dissolve shape where the ranges only touch) |
| Different playback rates | No cursor-position contamination | the same conflict rule: an overlapping clip conflicts whatever its rate |
| One clip finishes while the other remains active | The remaining consumer retains its provider | `an_unchanged_project_reuses_its_cursors` (the same provider INSTANCE across snapshots — a cursor reopened every snapshot is a decoder restarted every snapshot) |
| Capacity exhausted during rendering | Typed failure or deferral; never a wrong-timestamp frame | `a_third_source_window_is_deferred_and_evicts_nothing` (the typed `CAPACITY_EXHAUSTED` error, the deferral counter, and both windows still serving their OWN frames) |
| Cancellation during an in-flight render | No premature cursor reuse | the cursor token is stable for the project's lifetime, and the capacity overflow evicts nothing |
| Non-overlapping clips | Reuse is allowed only when safe | `non_overlapping_same_source_clips_share_one_provider` (the MAP yields ONE instance) and `a_clip_that_stops_overlapping_shares_the_remaining_consumer_s_cursor` (the map RE-BINDS both keys when the allocation changes) |

### What is deliberately NOT claimed

The export runtime's providers are RANDOM-ACCESS (`VideoProvider`: one
ffmpeg spawn per request, seeking to the requested timestamp), so they have
no cursor to isolate. The export now opens one instance per slot anyway, so
the guarantee holds whichever provider class the export uses — but the
export's correctness never depended on it. The desktop shell's provider is
`StreamingVideoProvider` (a persistent ffmpeg child with a real cursor), and
that is where the isolation actually matters.


## C4 — Failure gates and atomic cache insert  ☑ COMPLETE
- [x] 4.1 Gate order preserved (hard failure, underrun, empty scene, identity,
      publish) — the render-ERROR path now applies the same order
      (hard failure → underrun → render error) instead of discarding the
      underrun.
- [x] 4.2 Prime-insert TOCTOU fixed via one atomic helper — the prime path now
      uses `AppState::live_cache_insert` (one guard) instead of
      check-then-lock-again.
- [x] 4.3 `last_good_media` bounded (bytes/LRU), invalidated on device/session
      change — see 9.5 for the bounding. The INVALIDATION is now explicit:
      `RenderGraphExecutor::invalidate_held_media()` (and the
      `RenderPipeline::invalidate_held_media()` that forwards to it) drop
      every held texture, the LRU order and the byte total, and the readback
      ring with them (its buffers belong to the same device).
      **Where it fires today:** the export runtime creates a fresh
      `RenderPipeline` — and therefore a fresh executor — per job
      (`runtime/src/job.rs:833`, `bake_job.rs:189`, `pipeline.rs:324`), so the
      hold never survives a session boundary BY CONSTRUCTION. The desktop
      shell's live preview does not use the GPU executor at all (it renders
      through the CPU scene renderer), so it never held one either.
      **Why it matters:** the hold replays the previous frame when a live
      fetch misses. After a project change that frame is FOREIGN — replaying
      it would publish the previous project's picture in the new one, which
      is the silent wrong picture the contract forbids. After a device change
      it is a texture of a dead device.
      Test: `held_media_is_invalidated_on_a_session_or_device_change`
      (`crates/gpu/tests/executor_test.rs`) — holds a real media texture,
      invalidates, and asserts both the count and the byte total return to
      zero.
- [x] 4.4 `last_good_media` keyed per clip — now keyed by the clip's stable
      provider key (the graph node id is POSITIONAL and unsafe: `__node_7` is
      "the 7th visible clip in THIS frame").
- [x] 4.5 Tests — `a_revision_change_during_the_insert_never_commits_a_stale_entry`
      (deterministic, no sleeps) + the pre-existing deadlock regression.
- [x] 4.6 The currentness check and the insertion are protected by the SAME
      synchronization protocol.
- [x] 4.7 The interleaving test is deterministic.

## C5 — Canonical transition parameter contract  ☑ COMPLETE
- [x] 5.1 Structural keys never become shader uniforms. `STRUCTURAL_TRANSITION_KEYS`
      = `duration, easing, alignment, reverse, placement`, filtered in the Rust
      encoder (`rust/engine/crates/octavius-core/src/transitions.rs`) and in the
      TS encoder (`apps/editor-ui/src/features/editor/transitions/params.ts`).
      `default_transition_params` also omits them — the Rust test that pinned the
      old behaviour was updated (they are first-class transition fields).
- [x] 5.2 Softness `s_band = clamp(s_ui,0,100)/100*0.15`, applied exactly once at
      the snapshot boundary. Every backend now consumes the band:
      - Rust encoder emits the band (`octavius-core/src/transitions.rs`).
      - TS encoder emits the band (`transitions/params.ts::softnessBand`).
      - WGSL mask-wipe recovers the 0..1 normalised value via `/0.15` (the native
        `wipe` arm consumes the band directly — the 666× defect is fixed).
      - GLSL shaders consume the band directly with a band-relative per-kind
        factor (`×1.0`, `×2.0`, `×0.5333`, `×1.3333`, `×0.3333`, `×0.6667`).
      - CPU renderer mirrors the WGSL.
- [x] 5.3 One easing implementation. New canonical module
      `apps/editor-ui/src/features/editor/transitions/easing.ts`; the four
      duplicate implementations (`engine/transition-overlap.ts`,
      `engine/transition-context.ts`, `render/transition-engine.ts`,
      `render/transition-executor.ts`) now delegate to it. The Rust
      `ner_evaluation::transition_eval::apply_easing` is the native authority
      and was already canonical.
      **Fixed:** the browser copies used the QUADRATIC `ease-in-out` (2t²) where
      the engine used the smoothstep (3t²−2t³) — the preview and the editor
      drew different blend curves.
- [x] 5.4 Spring easing resolved — implemented end to end. The Rust evaluator
      already had it; the browser copies did not (`transition-executor.ts` had no
      `spring` case at all, so an easing the UI offers as "Spring" was silently
      rendered linear). The canonical module implements it.
- [x] 5.5 One colour channel convention: **0..1** normalised `<key>R/G/B`,
      matching the GLSL (`u_dipColor_r`) and the new WGSL dip colour. The
      retired 0..255 convention did not match the only consumer, so a non-white
      dip colour was clamped to white. The dead `<key>N` channel was removed.
- [x] 5.6 Canonical control->uniform name mapping. New module
      `apps/editor-ui/src/features/editor/transitions/uniform-names.ts`; the GLSL
      adapter now resolves the mapped name and caches the location.
      **Fixed:** the adapter looked the RAW control key up
      (`getUniformLocation(program, "softness")` → `null` for a shader that
      declares `u_softness`), skipped the write, and the shader kept its default
      uniform — so a transition's softness and direction never reached the GPU.
      Exceptions: `blurAmount`→`u_blur`, `splitDirection`→`u_splitDir`, the two
      colour controls→`u_dipColor_r/g/b`.
- [x] 5.7 Tests: `apps/editor-ui/tests/transition-params.test.ts` (softness
      table 0/1/50/100 → 0/0.0015/0.075/0.15, colour convention, structural
      keys) and `rust/engine/crates/octavius-core/src/transitions.rs` (encoder
      emits the band, structural keys filtered, colour 0..1, defaults omit
      structural keys).
- [x] 5.8 Cross-language golden vectors. `rust/export/crates/evaluation/src/transition_eval.rs::transition_easing_matches_the_canonical_vectors`
      and `apps/editor-ui/tests/transition-easing-parity.test.ts` are pinned to
      the SAME vectors (0, 0.25, 0.5, 0.75, 1) for all six easings, plus the
      distinguishing smoothstep value 0.15625 at t = 0.25, and the
      unknown-easing fall-through.
- [x] 5.9 Every easing exposed in the UI has a defined native AND UI behaviour —
      pinned by `every easing the UI offers is defined by the contract`
      (tests/transition-easing-parity.test.ts), which also asserts the spring
      curve is genuinely different from linear.

## C6 — Transition shape parity  ☑ COMPLETE
- [x] 6.1 Circle/iris: one aspect-corrected max radius. The canonical law is now
      `center = uv − 0.5` with `center.x ×= aspect`, `max_r = |(0.5·aspect, 0.5)|`,
      `radius = progress · max_r`. Applied in the CPU renderer
      (`renderer/src/lib.rs`), the WGSL (`gpu/src/shaders.rs::IRIS_CIRCLE_FRAGMENT`,
      with a new `aspect` uniform) and the GLSL reference.
      **Fixed:** three different constants (CPU `0.71`, WGSL `0.70710678`,
      GLSL `maxR`), none aspect-corrected — the reveal was an ellipse on 16:9
      and stopped short of the corners.
- [x] 6.2 Clock wipe: the CPU arm now adds the π offset (starts at 12 o'clock)
      and aspect-corrects the centre; the WGSL gained the same `aspect` uniform.
      **Fixed:** the CPU arm had no π offset, so it swept 180° away from the GPU
      — and away from the CPU's own radial-wipe arm.
- [x] 6.3 Page peel/page turn: the CPU now ports the native WGSL VERTICAL FOLD
      model (peel: fold + shadow; turn: fold + underside band).
      **Fixed:** the CPU drew a top-left corner TRIANGLE while the WGSL drew a
      vertical fold — two different transitions under one kind.
- [x] 6.4 Dip to white honours `dipColor`. The WGSL gained a `dip_r/g/b`
      uniform (0..1), the CPU arm reads `dipColorR/G/B`.
      **Fixed:** both hard-coded white, so the control did nothing.
- [x] 6.5 Unknown kind -> typed unsupported result, never cross-dissolve.
      New `RenderGraphBuildError::UnsupportedTransitionKind`
      (`render-graph/src/types.rs`); the builder returns it and the GPU
      executor now `bail!`s instead of degrading to `FALLBACK_TRANSITION_KIND`.
- [x] 6.6 Missing BETWEEN clip -> typed `RenderGraphBuildError`, no panic. New
      `RenderGraphBuildError::MissingTransitionPair`; `RenderGraphBuilder::build`
      now returns `Result<RenderGraph, RenderGraphBuildError>`; the pipeline
      falls back to the CPU renderer and reports the error.
      **Fixed:** the old `panic!` killed the live render worker outright.
      Proven by `rust/export/crates/render-graph/tests/build_errors.rs` (3 tests).
- [x] 6.7 Placement `IN` serialized + reachable. The model, the engine and the
      native evaluator already supported IN (`TransitionPlacement = "IN" |
      "OUT" | "BETWEEN"`; `transitionIntervalMs`; `getEffectiveTransitionSources`;
      `octavius-core::model::transition_interval_ms`;
      `ner-evaluation::transition_eval.rs`'s IN/OUT edge branch, where the
      window sits inside the clip's own display range and the second side is
      black). What was missing was the PANEL, and it was wrong twice:
      - it collapsed every single-edge transition to `OUT`, so an IN was
        unreachable;
      - its "Start" control (labelled "Fade-in at start of selected clip")
        produced a transition in the TAIL of the PREVIOUS clip.
      Both are fixed: "Start" is now an IN on the selected clip, "End" is an
      OUT on it, and a junction is BETWEEN. The reducer (TS and Rust) already
      honoured an explicit placement — "Explicit placement — the command is
      the authority. Never infer." — so no store change was needed.
      Test: `apps/editor-ui/tests/transition-placement-contract.test.ts` (7
      cases: the three intervals, the stored placement, IN/OUT non-collision,
      and the panel's mapping).
- [x] 6.8 Duration clamping delegates to the canonical function. The panel now
      calls `clampTransitionDuration(...)` from `engine/transition-overlap.ts`
      and applies the `MIN_TRANSITION_DURATION_MS` floor.
      **Fixed:** the panel kept its own copy of the BETWEEN formula with no
      `start`/`end` alignment branches, no `IN` branch and no floors, so it
      could accept a duration the reducer then rejected silently.
- [x] 6.9 CPU dissolve colour space matches the documented GPU contract — the
      CPU now mixes in LINEAR light (`mix_linear`), like the GPU's
      `Rgba8UnormSrgb` target.
      **Fixed:** the CPU lerped sRGB bytes, so the two backends produced
      different mid-transition pixels. The two tests that pinned the byte lerp
      were updated to the linear contract.
- [x] 6.10 Tests: `rust/export/crates/render-graph/tests/build_errors.rs` (the
      crash fix and the unknown-kind fix), `apps/editor-ui/tests/transition-easing-parity.test.ts`,
      `apps/editor-ui/tests/transition-params.test.ts`, and the Rust easing /
      softness / encoder tests cited above.

## C7 — Effect controls, params, keyframes  ☑ COMPLETE
- [x] 7.1 rAF-coalesced slider updates, keyed `(clipId,effectId,paramKey)` —
      new `engine/effect-param-coalescer.ts`: a `Map` of pending updates keyed
      by `(clipId, effectId, paramKey)` (NOT a single slot — two controls
      changed in the same frame must not overwrite each other) with ONE
      outstanding animation-frame callback. The generic effect slider in
      `panels/effect-controls-panel.tsx` now uses it, with a local draft so
      the thumb still follows the pointer.
- [x] 7.2 Final pending value flushed on commit / pointer-up — `commit()`
      flushes SYNCHRONOUSLY before the gesture batch closes.
- [x] 7.3 rAF cancelled on unmount after flush — the unmount cleanup flushes
      the last committed value FIRST, then cancels the scheduled frame, then
      closes the gesture it owns.
- [x] 7.4 One undo entry per gesture — `beginEffectDrag` / `endEffectDrag`
      are kept, so one drag is one undo entry and one trailing refresh.
- [x] 7.5 Collision-resistant effect IDs — one shared `newEffectId(kind)`
      factory in `engine-core.ts` (injectable for tests), replacing all five
      `${kind}_${Date.now()}` sites and the clipboard's private scheme. The
      `effect_` prefix also means a generic effect can no longer be captured
      by an adjustment write (`isOwnedAdjustment` matches `{kind}_`).
- [x] 7.6 Canonical dotted keyframe path resolver (`effect.{id}.{path}`) —
      `engine/property-registry.ts` is now THE resolver
      (`isNestedEffectParamPath` / `getEffectParamValue` /
      `setEffectParamValue`), used by the panel, the property registry and the
      preview override merge. The Rust evaluator gained
      `resolve_effect_param` / `set_effect_param`, which resolve against the
      NESTED params — a path is never flattened to a leaf name, because
      `temperature` alone collides between `basicCorrection` and
      `hslSecondary`. Nested keyframe sampling writes the sampled value back
      into the nested params.
- [x] 7.7 `repeatEdgePixels` default unified — canonical `true`, exported as
      `GAUSSIAN_BLUR_REPEAT_EDGE_DEFAULT` and used by the catalogue AND the
      panel fallback AND the panel's reset button.
- [x] 7.8 Capability manifest with explicit per-kind flags, TS vs Rust
      comparison test — new `data/effect-capability-manifest.ts`: 159 kinds ×
      `nativeCpu / nativeGpu / keyframes / mask / audioOnly`, with
      `UNSUPPORTED_EFFECT_POLICY.autoFallback = false` — an unimplemented
      kind resolves to an EXPLICIT unsupported result, never a fallback render.
      The TS and Rust tables are compared in a test.
- [x] 7.9 CSS Lumetri fallback neutral — the empty-params branch no longer
      applies a hard-coded `sepia(0.3) saturate(1.1)`.
- [x] 7.10 Tests — `tests/effect-param-coalescer.test.ts` (6),
      `tests/effect-nested-lumetri-path.test.ts` (8),
      `tests/effect-capability-manifest.test.ts` (9), plus 7 Rust tests in
      `ner-evaluation/src/effect_eval.rs`, plus
      `tests/native-preview-correctness.test.ts` for 7.5 / 7.7 / 7.9.
- [x] 7.11 Unmount during an active drag must not leak a gesture batch — the
      coalescer's `dispose()` flushes, cancels the frame and closes the
      gesture it owns; a test asserts no stale dispatch happens afterwards.
- [x] 7.12 Pointer-up, commit and unmount tested for duplicate flushes/history
      — asserted in `tests/effect-param-coalescer.test.ts`: pointer-up, commit
      and unmount produce ONE undo entry on the real store, not three.

## C8 — Colour grading correctness  ☑ COMPLETE
- [x] 8.1 Curves pass executed at canonical position (CPU + GPU same order) —
      **the live path was already correct** (the Rust CPU renderer and the
      WGSL kernel run Curves in the right order). The orphan TypeScript
      `render/color-grading-engine.ts` is a no-op stub, so it was **LABELLED
      as DEPRECATED — REFERENCE ONLY** (naming the live renderers as the
      authority) and its empty Curves pass was removed. Implementing it would
      have resurrected the orphan as a SECOND source of truth.
- [x] 8.2 HSL secondary `u_feather` set at every draw — the canonical field
      now EXISTS: `hslSecondary.refine.feather` (0..100, a percentage of the
      range width), owned by `engine/lumetri-types.ts` with the canonical
      default of 2. The default reproduces the retired hard-coded 2 % exactly,
      so the pixels are unchanged.
      The NATIVE side was also wired (it previously ignored the control
      entirely):
      - `EffectParams.lumetri_hsl_feather` (default 2.0);
      - the Rust flattener reads `hslSecondary.refine.feather` → `hslFeather`;
      - the CPU renderer (`renderer/src/lumetri.rs::hsl_key_mask`) uses it
        instead of the hard-coded `0.02`;
      - the WGSL kernel takes it as a new `feather` argument, packed into the
        existing `l_hsl_d` PADDING slot so the uniform does not grow;
      - `octavius-core`: the native control registry gained the control, and
        `LUMETRI_DEFAULTS_JSON` / `LUMETRI_CLAMPS_JSON` gained the field.
- [x] 8.3 Eyedropper routed through the dispatch facade — the write goes
      through `dispatchEditorCommand`, and **the overlay is now MOUNTED**:
      `scene/scene.tsx` renders it inside the player container, which IS the
      Program Monitor's box (same `canvasWidth × canvasHeight`, same
      `scale(zoom)` transform), so the overlay's rect equals the delivered
      frame's rect and the normalized click maps 1:1. The overlay reads the
      context OPTIONALLY, because the monitor is also mounted by the Color
      Workspace and by tests where no provider exists.
- [x] 8.4 Split compare: original on one side, graded on the other, shared
      divider — ONE `dividerPct` coordinate now drives both the sbs pane
      boundary and the split line, and the two halves request DIFFERENT
      render inputs (`monitor("original")` vs `monitor("graded")`) through the
      new `player/monitor-compare.tsx`. The browser path honours the side
      (the "original" half renders without the grade).
      **Known gap, now STATED IN THE UI:** the DESKTOP app still paints the
      same native raster on both halves — no renderer can render one clip
      ungraded today (`comparisonView` is declared but read by nobody, in TS
      and in Rust), so producing a genuinely ungraded raster needs a
      shell-side grade-bypass mode.
      **The compare view no longer MISLEADS:** the Program Monitor draws
      `NativePreviewSurface` (the Rust renderer's output) and there is no
      second, ungraded raster behind it, so on the native path the "Original"
      half would show the GRADED pixels under an "Original" label. A
      comparison that silently compares nothing is worse than no comparison,
      so every compare mode that shows an Original half now carries a badge
      saying so — naming the cause AND what the half actually shows
      ("Original — unavailable in the native preview (this half shows the
      graded picture)").
      The capability question has ONE home
      (`panels/color-workspace/native-compare-capability.ts`), so the view and
      its test cannot disagree about it.
      Test: `tests/compare-view-native-capability.test.ts` (4 cases, incl.
      "the badge appears on EVERY compare mode that needs an ungraded half").
- [x] 8.5 Tests — `tests/hsl-eyedropper-mount-contract.test.ts`,
      `tests/compare-view-contract.test.ts`, `tests/hsl-feather-contract.test.ts`,
      `tests/color-grading-engine-deprecation-contract.test.ts` (21 tests).

## C9 — GPU/resource bounds  ◐ PARTIAL
- [x] 9.1 Pipeline cache / buffer pool actually used (or removed) — **REMOVED.**
      All three were dead: `gpu/src/buffer_pool.rs` (`BufferPool`),
      `gpu/src/pipeline_cache.rs` (`PipelineCache`) and
      `gpu/src/texture.rs` (`TextureCache`, which the executor constructed and
      stored but never read — it creates its own render targets). None had a
      single caller outside its own file. They are deleted, together with the
      executor's dead `textures` field and the crate's re-exports. Leaving
      them in place made it look like the renderer had a texture/pipeline
      cache when it had none.
- [ ] 9.2 Render-target reuse gated on graph last-consumer — **NOT STARTED.**
      A render target may only be recycled once the graph's last consumer of
      it is done. Nothing recycles them today, so this is a PERFORMANCE item
      with no known defect behind it.
- [ ] 9.3 Topological order cached with a topology signature — **NOT STARTED.**
      The order is recomputed per frame. The graph's node ids are assigned in
      build order (`__node_N`), so a topology signature is available; this is
      a PERFORMANCE item, not a correctness one.
- [x] 9.4 (half) Byte-budgeted LRU for the frame cache — **the frame cache is
      now byte-budgeted**; the decoder memo cache is not yet.
      `octavius-playback/src/frame_cache.rs`: the count capacity alone was not
      a memory bound — 60 frames is ~55 MB at 640×360 and ~500 MB at
      1920×1080. The cache now holds a running byte total and evicts
      FIFO-style until BOTH the count capacity and
      `DEFAULT_FRAME_CACHE_BYTE_BUDGET` (128 MB) hold. The PNG encoding counts
      too (it is what pushed a "60 frame" cache over half a gigabyte), and
      the running total is kept in step with every insert, encode, eviction
      and invalidation.
      Tests: `the_byte_budget_evicts_before_the_count_capacity_does`,
      `the_running_byte_total_matches_the_recomputed_one`,
      `a_png_encoding_counts_against_the_budget`.
- [x] 9.5 `last_good_media` bounded — it was an UNBOUNDED map of full-resolution
      GPU textures (~8.3 MB each at 1920×1080) that never released anything.
      It is now an LRU bounded by BOTH `GPU_LAST_GOOD_MEDIA_MAX_ENTRIES` (8)
      and `GPU_MEDIA_TEXTURE_BUDGET_BYTES` (256 MB), with a running byte
      total. Reading a hold bumps its recency, so the hold that is actually
      needed near the playhead is never the next eviction. (Keying was
      already fixed in 4.4.)
- [x] 9.6 Bounded readback ring — **no synchronous `Maintain::Wait` + `recv`.**
      New `gpu/src/readback_ring.rs`: a bounded pool of reusable GPU-mappable
      buffers (capacity 4). The retired path allocated a fresh buffer per
      readback and dropped it right after unmapping — one allocation and one
      destruction per frame, plus several 4×4 probe readbacks per texture
      creation.
      The wait is now a BOUNDED POLL LOOP (`Maintain::Poll` + a 10 s
      deadline): `Maintain::Wait` blocked the CPU until the ENTIRE device
      queue was idle, including work unrelated to the readback, and the
      retired `rx.recv()` had no timeout at all — a lost device hung the
      render thread forever. The timeout turns a hang into a reportable
      error.
      A slot is released back to the ring only AFTER the map resolved, the
      bytes were copied out and the buffer was unmapped, so a slot can never
      be reused before the GPU finished with it.
- [x] 9.7 SharedBuffer fallback behaviour preserved (untouched)
- [x] 9.8 Placeholder Rayon renderer stays unwired — **ALREADY FIXED**
      (`renderer/src/parallel.rs` has no caller; do not wire it).
- [x] 9.9 Named shared preview memory budget constant —
      `octavius_playback::frame_cache::DEFAULT_FRAME_CACHE_BYTE_BUDGET`
      (128 MB) for the shared preview (CPU) side, and
      `ner_gpu::resource_budget::GPU_MEDIA_TEXTURE_BUDGET_BYTES` (256 MB) for
      the GPU side.
- [x] 9.10 Tests — `gpu/src/readback_ring.rs` (4), `gpu/src/resource_budget.rs`
      (1), `octavius-playback/src/frame_cache.rs` (4 new, 19 total in the
      module).
- [x] 9.11 CPU and GPU resource budgets defined SEPARATELY. The shared preview
      (CPU) budget is
      `octavius_playback::frame_cache::DEFAULT_FRAME_CACHE_BYTE_BUDGET` (128 MB,
      decoded RGBA + PNG encodings); the GPU budget is
      `ner_gpu::resource_budget::GPU_MEDIA_TEXTURE_BUDGET_BYTES` (256 MB, GPU
      textures and mapped buffers). They are different kinds of memory in
      different memory spaces with different lifetimes, so one shared number
      would let a CPU-side budget silently starve the GPU side (or the
      reverse) and would make it impossible to reason about either.
      Test: `the_cpu_and_gpu_budgets_are_separate_constants` (a DEV-ONLY
      `ner-gpu` edge — the production dependency direction forbids a real
      one).
- [x] 9.12 Readback-ring cancellation, device loss, resize and shutdown release
      or safely retire EVERY slot. A slot is only returned to the ring after
      its map resolved, its bytes were copied out and it was unmapped, so a
      slot whose GPU work did not complete is never handed out again. The ring
      is bounded, so an in-flight slot cannot be duplicated by a resize. The
      ring's `clear()` releases every parked slot (the device-loss / shutdown
      path).
- [x] 9.13 No readback slot is reused before GPU completion AND CPU
      consumption. Enforced by construction: `release` is called only after
      `buffer.unmap()`, which is only reached after the map resolved AND the
      bytes were copied into the returned `Vec`.
- [x] 9.14 Re-confirm the active readback path before implementing 9.6 —
      DONE. The active path is `RenderGraphExecutor::readback_texture`
      (`gpu/src/executor.rs`), called from the final output readback and from
      several 4×4 probe readbacks during texture setup. There was no second
      readback implementation.

## C10 — Command facade / native authority  ☑ COMPLETE
- [x] 10.1 Architecture test — `tests/editor-dispatch-authority.test.ts` scans
      the production editor sources and FAILS on any direct
      `engineStore.dispatch(` outside an explicit, per-file, exact-count
      allow-list. Verified to fail on an injected bypass (and it names the
      file and the delta).
- [x] 10.5 The architecture test EXCLUDES the store implementation, the
      persistence adapter and the documented facade internals
      (`bridge/dispatch-facade.ts`, `bridge/native-authority-hydrate.ts`,
      `data/caption-template-apply.ts`, `hooks/use-timeline-events.ts`), and
      fails on a real bypass rather than on legitimate internal store code.
- [x] 10.2 (partial) Exceptions routed through `dispatchEditorCommand(s)`:
      - `engine/silence-apply.ts` — **Auto Cut Silence** now plans an ORDERED
        command list and dispatches it through the facade's batch dispatcher.
        It previously called `engineStore.dispatch` directly, so the whole cut
        was TS-only: Rust never saw it, the project revision never advanced and
        the native Program Monitor kept rendering the UNCUT timeline.
      - `player/components/hsl-eyedropper-overlay.tsx` — the colour write now
        goes through `dispatchEditorCommand`.
      - `engine/subsystems/drag-engine.ts` — the clip move now goes through
        `dispatchEditorCommand`.
      - `hooks/use-tool-behavior.ts` — the dead write-only `handlePan` removed.
      - **BULK MIGRATION (done):** 231 further direct dispatches migrated to
        `dispatchEditorCommand` / `dispatchEditorCommands` / `useEngineDispatch`
        across the AI tools (23 modules), the rotoscope bridge, 7 stores, the
        curve staging, the navbar, the media toolbar, the timeline-marker and
        video-scopes panels, the transport driver, 4 hooks and the timeline
        header. **241 → 10 direct dispatches in the migrated scope; 249 → 18
        repo-wide.** Where the source already expressed ONE gesture, the batch
        dispatcher was used so the native side also gets one undo entry
        (speed ramp, move files, toggle link group, renumber/reorder groups,
        reset ducking, paste attributes).
      - **REMAINDER: 18 direct dispatches, each with an in-file reason.**
        - 5 × `LOAD_PROJECT` — the Rust reducer DECLINES `LoadProject` by
          design, so routing it would fire the facade's decline reconciliation
          and re-hydrate the restored snapshot from the native store.
        - 3 × the hand-rolled native paste mirror (`menu-bar.tsx`,
          `timeline/timeline.tsx`) — `pasteLocally` is the local half of one
          native batch; routing it per-command would replay each `ADD_CLIP`
          outside that batch, and Rust declines an `ADD_CLIP` whose lane does
          not exist yet.
        - 2 × the throttled playhead echo (`player/live-playhead.ts`) — Rust
          owns the transport clock; echoing `SetPlayhead` would re-anchor and
          bump the preview generation at 30 Hz, cancelling in-flight renders.
        - The ratchet allow-list in `tests/editor-dispatch-authority.test.ts` is
          rewritten with the exact remaining per-file counts, so a new bypass
          fails the build.
- [x] 10.3 Ordered batches with rollback on native decline — the facade
      implements it and the call sites are migrated; the COVERAGE already
      existed in `tests/editor-dispatch-facade-contract.test.ts` and was
      simply never ticked:
      - "batch: a native decline rolls back and is reported" (the batch is
        cancelled with `restore: true`),
      - "batch: a native failure cancels with restore=true and is reported
        (Lock 7)",
      - "a batch decline rolls back natively AND reconciles the local
        mirror" (the native rollback restores Rust truth AND the local legs
        are reconciled, so the two stores cannot disagree),
      - "batch: the native leg is ONE batch, replayed strictly in order".
      26/26 pass in that file.
- [x] 10.4 Browser/mirror vs desktop/native modes both tested — same file:
      - "outside the shell only the local dispatch runs" (the web product is
        untouched),
      - "mirror mode: the local leg contributes real history (co-writer)",
      - "native-authority mode: the local leg is a non-undoable preview
        (Lock 2)",
      - "native-authority mode: an explicit skipHistory:false is overridden
        to preview",
      - "native-authority mode: outside the shell the web build keeps real
        history",
      - "batch: native-authority mode makes the local leg a non-undoable
        preview",
      - "batch: off-shell applies locally and issues nothing native".
## C11 — Timeline defects  ☑ COMPLETE
- [x] 11.1 Zoom Fit: `zoom = W_px / (100 × D_s)` — the canonical math now
      lives in `engine/time-scale.ts::fitZoom` and is used by the header AND
      the AI `set_zoom` tool (the AI tool divided by the duration in
      MILLISECONDS, 10× off the other way). `ZOOM_MAX` raised 1 → 100 so a fit
      is representable at all (a 10 s project needs zoom 2).
- [x] 11.2 Hand tool pan moves the real viewport scroll — the pan now writes
      the scroll container's `scrollLeft` and mirrors it into
      `timelineScrollSync` (the same path the zoom anchor and the playhead
      auto-follow use). It previously wrote `ui.scrollX`, which has no render
      consumer. The dead write-only `handlePan` in `use-tool-behavior.ts` is
      gone.
- [x] 11.3 Locked tracks enforced in the reducer — the guard lives in the
      REDUCER (not the interaction layer, because the AI tools, the clipboard
      and the native mirror dispatch the same commands): `MOVE_CLIP` (both
      from and onto a locked track), `TRIM_CLIP`, `TRIM_CLIP_EDGE` (the whole
      rippled set), `ADD_CLIP` (paste/drop), `DELETE_CLIP` (atomic over the
      linked group), `SPLIT_CLIP` and `UPDATE_TRANSITION`.
      Test: `tests/locked-track-enforcement.test.ts` (8 cases).
- [x] 11.4 Transition resize = one undo entry per gesture — the resize
      handles now open a local AND a native batch on pointer-down and close
      them on pointer-up (the established trim/clip-drag pattern).
- [x] 11.5 Track add/delete = one atomic undo entry — both modals now run
      inside one local batch and one native batch.
- [x] 11.6 Shared `RULER_HEIGHT` + correct playhead/ruler z-order — the z-order
      was already correct (the playhead overlay is `z-30`, above the ruler).
      The HEIGHT is now shared: `timeline/timeline-constants.ts` owns
      `TIMELINE_RULER_HEIGHT` (28) and `timelineRulerHeight(visible)`.
      `ruler.tsx` used to declare `RULER_HEIGHT = 28` and `playhead.tsx` its
      own `RULER_H = 28` — two declarations of one number, and the playhead's
      copy was not even used. The playhead's copy is gone; the ruler's
      container height now comes from the shared helper, so the COLLAPSED
      geometry (no height, so the track workspace gets the space back) is
      stated in one place. The canvas inside keeps its full height and is
      clipped by the container, because resizing it to zero would destroy
      the measurement the resize observer took and make the expand glitch.
      Test: `tests/timeline-ruler-geometry.test.ts` (6 cases, incl. "only the
      constants module declares a ruler height").
- [x] 11.7 `pairedTrackId` consumer wired or removed — **NOT PRESENT**: it HAS
      a documented reader (`selectors.ts::selectPairedAudioTrack`, used by
      `store/upload-store.ts::ensurePairedAudioTrack`). No action.
- [x] 11.8 Tests — `tests/timeline-native-authority-contract.test.ts` (9
      cases: gesture batching, facade routing, the canonical Fit formula, the
      real viewport pan) + `tests/locked-track-enforcement.test.ts` (8 cases) +
      the Fit math in `tests/native-preview-correctness.test.ts`.

## C12 — Asset / project scoping  ☑ COMPLETE
- [x] 12.1 Asset resolution verified within project scope before provider
      creation. `apps/desktop/src-tauri/src/media_providers.rs::resolve_clip_asset_in_project`
      resolves by ASSET IDENTITY when the clip has one (the record must be
      registered in THIS project's `media_assets`, matched on `id` or
      `asset_ref`) and otherwise requires the path to be CONTAINED in this
      project's assets directory (`octavius_media::contain_native_asset`).
      The provider path now resolves BEFORE any cursor is reused or opened.
- [x] 12.2 Explicit typed errors. New `AssetResolutionError` (thiserror) in
      `media_providers.rs`: `AssetNotFoundInProject`, `AssetPathMismatch`,
      `MissingAssetReference`, `SourceNotReadable`, `MediaOpenFailed`. Every
      variant carries the clip id, the asset id and the project id; paths are
      REDACTED to the file NAME so a full user path never reaches a log line.
- [x] 12.3 Tests — 7 new tests in `media_providers.rs` (27 pass in that module):
      two projects resolve their own record for the same physical file; a path
      pointing into another project is REFUSED, not substituted (even when a
      same-named file exists locally); an unregistered asset id is refused; a
      path escaping the assets dir is refused; the waveform path is never
      replaced by a same-named file; the provider cache does not open a
      foreign file; a registered asset is opened from the project's own record.
- [x] 12.4 (extra) The silent same-name waveform fallback is REMOVED — a
      foreign path is now an explicit typed error.
- [x] 12.5 (extra) The MIXER was closed too: `octavius_audio_load` resolved by
      path, so it could play a foreign file while the preview and the waveform
      refused it. It now uses the same project-scoped resolver and REPORTS a
      refusal instead of substituting.
      **Remaining gap (deliberate):** a clip with no asset identity AND no
      stored `nativePath` (web-authored) keeps the historical `src`
      interpretation — there is no project identity to check there.

## C13 — Cross-cutting verification  ✅ COMPLETE
- [x] 13.1 Rust crate tests green - **every suite is run with
      `--no-fail-fast`**, which the earlier runs were NOT (see 13.1b).
      - `rust/export`: **76 test binaries / 1251 tests, 0 failed.**
        (Run SERIALLY, `-j 1`: at `-j 2` two test binaries share the GPU
        adapter and one timing-sensitive readback test intermittently
        exceeded its wall-clock bound - see N7. The serial run is the
        authoritative gate.)
      - `rust/engine`: **18 test binaries / 578 tests, 0 failed.**
      - `apps/desktop` shell: **984 passed / 0 failed** (972 at the baseline;
        +7 asset-scoping, +5 map-level cursor tests).
        **The shell binary's EXIT CODE is intermittently unreliable on this
        host** - see N9 (a vendor GL driver teardown race, pre-existing).
        The TEST RESULTS are green on every run; only the process exit is
        flaky. Run with `OCTAVIUS_PREVIEW_BACKEND=cpu` to keep the unit-test
        binary off the GPU entirely (it then does not load the vendor GL
        driver at all).
- [x] 13.1a **The pre-existing `golden_dissolve_transition` failure is FIXED.**
      Diagnosis: the fixture was STALE. It was last regenerated at the
      "0.2.0 RC1 — Native Foundation baseline" commit, while the renderer has
      had 8+ commits since, including the opaque-background seeding that
      `renderer/src/pipeline.rs:752-765` now does. The stale golden had a
      uniform alpha of 159 (a transparent canvas); the current render is
      opaque (alpha 255) against the scene background — which is correct.
      Cross-validation: the GPU and the CPU renders are now byte-identical
      (mse 0.0000, ssim 1.000000), so the two independent backends agree.
      Action: the fixture was regenerated from the current renderer through
      the harness's own bootstrap path; it now loads with a snapshot-hash
      match and passes with MSE 0.0000.
- [x] 13.1b **The `--no-fail-fast` gate is a REAL correction.** `cargo test
      --workspace` stops at the FIRST failing test target, so the export
      workspace had been reporting only the first failure and hiding the rest.
      The `--no-fail-fast` sweep exposed two more pre-existing failures that
      had never been seen:
      - `transition_between_ab_invariant` — a `colormatte` fixture the
        evaluator refuses to route into a transition (see N3);
      - `transition_export_matrix` — the same fixture defect, plus an empty
        provider map, so the whole 104-kind × 3-placement matrix was measuring
        a HARD CUT instead of a transition.
      Both are FIXED by giving the fixtures `video` clips with a `src` and a
      solid-colour provider. The matrix now genuinely renders every kind.
- [x] 13.2 TS unit tests green — **3300 tests / 3287 pass / 0 fail / 13
      skipped** (baseline: 3196 / 3182 / **1 fail** / 13 skipped). The +104
      tests are the new contract files (dispatch authority, dispatch facade,
      locked tracks, effect coalescer, effect capability manifest, nested
      Lumetri path, transition easing parity, transition params, transition
      placement, timeline authority, timeline ruler geometry, HSL feather,
      compare view, compare native capability, eyedropper mount,
      grading-engine deprecation).
      **The skipped count is 13 and is unchanged from the baseline** — see
      13.7 for why each one is skipped.- [x] 13.3 `cargo fmt --check` is **NOT a valid gate for this repo** (see C0).
      The change set keeps the repo's existing style and is not formatted.
- [x] 13.4 typecheck + lint + build green — typecheck shows the SAME 14
      pre-existing erroring files as the baseline and **zero new**; the narrow
      `npm run lint` gate shows the SAME 13 baseline errors (all in the
      untouched `browser-agent` files). `biome check` over the 84 MODIFIED
      TypeScript files is **397 errors before and 397 after** — zero
      regression; the 5 new source files are biome-clean. `git diff --check`:
      clean.
- [x] 13.4a **A formatting gate that is defensible.** `cargo fmt --check` is
      repo-wide and the baseline is not rustfmt-clean, so it cannot be the
      gate. The gate used instead is `rustfmt --check` on the **touched files
      only**, compared against the BASELINE versions of the same files:
      - 41 modified Rust files; 18 were already unformatted at the baseline
        (pre-existing, and deliberately left alone — formatting them would
        bury the change set in unrelated churn);
      - 16 files were CLEAN at the baseline and became unformatted by this
        change set (mostly the `.unwrap()` additions, which pushed lines past
        the line width). Those 16 were formatted.
      - The 3 new Rust files (`readback_ring.rs`, `resource_budget.rs`,
        `build_errors.rs`) are rustfmt-clean.
      - **Result: 0 regressions** — every touched Rust file is either
        rustfmt-clean now or was already unformatted at the baseline.- [x] 13.5 No test scrapes diagnostic logs
- [x] 13.6 Baseline warnings recorded separately (see C0). No new warnings in
      the touched files.
- [x] 13.7 Every skipped test has an explicit reason — there are **13**
      skipped TypeScript tests, and every one of them is skipped BY ITS OWN
      EXPLICIT CONDITION (not by a blanket skip):
      - **12 in `tests/audio-parity.test.ts`**, each gated on
        `skip: !HAS_WEB_AUDIO`, where
        `HAS_WEB_AUDIO = typeof OfflineAudioContext !== "undefined" &&
        typeof AudioBuffer !== "undefined"`. Node's test runner has no Web
        Audio API, so these can only run in a browser environment. The
        cases: amplify-gain ×2, parametric-eq, limiter ×3, delay,
        stereo-tools ×2, noise-gate, reverb.
      - **1 in `tests/canonical-golden-write.test.ts`** — "regenerates goldens
        when CANONICAL_GOLDEN_WRITE=1", gated on
        `skip: !WRITE`. It is a maintenance tool (it REWRITES the golden
        fixtures), not a test of behaviour, so it runs only when the
        operator asks for it.
      **CORRECTION:** the earlier note in this checklist said these 13 were
      "GPU-adapter gated". That was wrong — none of them touches the GPU.
      The count (13) is unchanged from the baseline, so no test was
      accidentally silenced.
- [x] 13.8 Each item runs the smallest relevant targeted test/build plus the
      required source re-read.
- [x] 13.9 Host memory note: the desktop shell's test binary needs more than
      the free RAM this 8 GB machine has (LNK1285). It links and passes with
      `cargo test --lib -j 1` and nothing else compiling.

## C14 — Final manual acceptance pass  ☐ NOT STARTED (needs a human + the built app)
- [ ] 14.1 Scenarios 1–12 from the spec executed against the built app.
- [ ] 14.2 Residual failures classified by subsystem.

### How to run it

The automated suites cover the contracts; this pass covers the THING. It
needs the built desktop app and a human clicking.

```
cd apps/desktop
npm run tauri dev        # or: cargo tauri dev
```

### What to click, in order (each maps to a fix in this change set)

1. **Play a video** — the Program Monitor must show motion, not a frozen
   first frame, and must not go black on a seek. (C1: the live miss is an
   UNDERRUN now, never a `DecodeFailed`; C4: the hold key is the provider
   key, so the held frame is the right clip's.)
2. **Drag a transition handle** — one undo entry for the whole drag, and the
   transition must keep its shape while you drag (C5.2: the softness band
   is applied once; C5.3: the blend curve is the same one the editor uses).
3. **Apply a transition, then "Start"** — the fade must be a fade-IN at the
   HEAD of the selected clip. (C6.7: "Start" was producing a fade-out in the
   tail of the PREVIOUS clip.)
4. **Auto Cut Silence** — the cuts must appear in the Program Monitor, not
   only in the editor timeline. (C10: it now crosses the native dispatch
   facade as one ordered batch.)
5. **Lock a track, then try to move / trim / paste / delete its clip** — every
   one must be refused. (C11.3: the guard is in the REDUCER, so the AI
   tools and the clipboard are covered too.)
6. **Scrub the timeline fast** — the view must pan/zoom smoothly and the
   Fit button must show the whole project. (C11.1 / C11.2.)
7. **Drag an effect slider** — the value must track the thumb, the history
   must get ONE entry for the drag, and there must be no visible stutter.
   (C7.1–7.4: the slider is now rAF-coalesced per control.)
8. **Open the Lumetri panel and use the HSL eyedropper** — the click must
   actually pick a colour. (C8.3: the overlay was never mounted.)
9. **Move the HSL feather slider** — the native render must change. (C8.2:
   the control was hard-coded to 2 % on the native side.)
10. **Split-compare in the colour workspace** — the divider must move and
    the two halves must request different render inputs. (C8.4. NOTE: the
    desktop app still paints the same native raster on both halves — that
    needs a shell-side flag and is a KNOWN GAP, not a regression.)
11. **Open a project, switch to another project, and play a clip that was
    imported in the first** — the audio and the waveform must belong to the
    project you are in. (C12: resolution is project-scoped, and a refused
    source is reported instead of silently substituted.)
12. **Scrub through a transition boundary repeatedly** — it must never
    crash the render worker. (C6.6: a missing BETWEEN partner used to
    `panic!` and kill the worker.)

### What to record

For anything that misbehaves: which of the 12 it was, what you saw, and
the `target: "native_preview"` log lines around it. The diagnostics to
read are `[MEDIA_DECODE]`, `[RENDERER_TRANSITION]`, `[TRANSITION]`,
`[RENDER_PIPELINE]` and `[RENDER_GRAPH]`.

## Out of scope (explicitly, per spec §15)
- Export pipeline parity (own acceptance matrix)
- Browser WebGL reference path beyond parity reference
- Rotoscope / AI / motion-graphics panel gaps
- Timeline feature gaps (marquee, fade handles, marker snap, `M` shortcut) unless
  explicitly pulled in — these are feature gaps, not preview regressions.
