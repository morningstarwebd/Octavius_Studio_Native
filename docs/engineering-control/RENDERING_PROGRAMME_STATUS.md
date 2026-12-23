# Rendering correction programme status

Integration-coordinator record for the approved Rendering Correction Programme
v3. This is a **Release 0 contract snapshot**, not a claim of runtime
qualification or production readiness. Status vocabulary: `PASS` (evidence
after the last relevant change), `PARTIAL` (some evidence), `FAIL` (observed
contradiction), `UNVERIFIED` (no qualifying evidence). Only the coordinator
updates this record. An interface change belongs to its owner, increments
the contract version/hash and reopens all dependent validators.

## Repository and preserved work

Observed branch `production-readiness`; HEAD
`e0e39ab8d52707fc97b9bb6c51229508b827ce46`. At the start of Release 0:
zero staged, three modified tracked files, 16 untracked `git status --short`
entries. The complete tracked diff was inspected. No entry below was
discarded, staged, committed, pushed, reset or cleaned.

| Existing tracked edit | Classification and owner |
|---|---|
| `apps/desktop/src-tauri/src/preview_render/worker.rs` | Rendering correction: preview-bake FP16 is explicitly converted to RGBA8 before the existing segment encoder; prior rendering implementer, now O5/O3 boundary |
| `rust/export/crates/gpu/src/executor/media.rs` | Rendering correction: held-media accounting uses 8 bytes/pixel for RGBA16Float; O2 GPU |
| `rust/export/crates/gpu/src/executor/tests.rs` | Focused 4/8 bytes-per-pixel assertions; O2 GPU |

| Existing untracked status entry | Classification and ownership |
|---|---|
| `.perch/` | Local Perch configuration/docs (2 files); owner **unknown**, preserved |
| `apps/editor-ui/.next.cold-build-audit/` | Generated Next.js cold-build audit output (955 files); build-performance workstream, owner not named in register |
| `docs/architecture-replacement-audit/execution-03/tepa-a/baseline-720p/` | EO03-TEPA-A measurement evidence; EO03 owner |
| `docs/architecture-replacement-audit/execution-03/tepa-a/eo07-sequential-720p/out-0.mp4` | EO03-TEPA-A media output; EO03 owner |
| `docs/architecture-replacement-audit/execution-03/tepa-a/eo07-sequential-720p/out-1.mp4` | EO03-TEPA-A media output; EO03 owner |
| `docs/architecture-replacement-audit/execution-03/tepa-a/eo07-sequential-720p/out-2.mp4` | EO03-TEPA-A media output; EO03 owner |
| `docs/architecture-replacement-audit/execution-03/tepa-a/eo07-sequential-720p/source.mp4` | EO03-TEPA-A media input; EO03 owner |
| `docs/architecture-replacement-audit/execution-03/tepa-a/eo07-sequential-720p/source.wav` | EO03-TEPA-A audio input; EO03 owner |
| `docs/architecture-replacement-audit/execution-03/tepa-a/eo10-audio-node-skip-720p/baseline/` | EO03-TEPA-A measurement evidence; EO03 owner |
| `docs/architecture-replacement-audit/execution-03/tepa-a/eo10-audio-node-skip-720p/eo10/` | EO03-TEPA-A measurement evidence; EO03 owner |
| `docs/architecture-replacement-audit/execution-03/tepa-a/part-c-720p/` | EO03-TEPA-A measurement evidence; EO03 owner |
| `docs/architecture-replacement-audit/execution-03/tepa-a/smoke-640x360/` | EO03-TEPA-A measurement evidence; EO03 owner |
| `docs/architecture-replacement-audit/execution-03/tepa-a/variance-720p/` | EO03-TEPA-A measurement evidence; EO03 owner |
| `docs/quality-audit/RENDERING_CORRECTION_PROGRAMME_V3_2026-12-20.md` | Approved programme v3 supplied in this worktree; quality-audit/plan owner (human/coordinator) |
| `docs/quality-audit/RENDERING_SYSTEM_PRODUCTION_READINESS_AUDIT_2026-12-20.md` | Source audit supplied in this worktree; quality-audit owner (human/coordinator) |
| `packaging/output.msi` | 955,085,452-byte generated installer artifact; packaging/build owner not named |

## Frozen definitions and compatibility

Contract file: `docs/engineering-control/RENDERING_RELEASE_0_CONTRACTS.md`,
version **R0.1**, SHA-256
`3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`.
This one hash covers O1, O2 and O3; owners may request amendments through IC.
Existing representation authority is `ner_color::frame::FrameDescriptor` at
`rust/export/crates/color/src/frame.rs`; existing typed profile is
`ner_protocol::rendering_profile::RenderingProfile` at
`rust/export/crates/protocol/src/rendering_profile.rs`.

| Contract | Owner | Frozen meaning | Consumer/validator |
|---|---|---|---|
| O1 frame/identity | O1 | Thin envelope over `FrameDescriptor`; distinct source, rendered and delivery identity; explicit format/stride/colour/alpha; verified content fingerprint for source reuse; rational sample timing | O6 decoder, O2 renderer, O3 monitor, O4 cache, O5 export; O1 boundary tests |
| O2 semantics/output | O2 | Deterministic clip/text/transition/adjustment/grade order; frame-scoped accumulator; compound typed errors; `RenderedFrame` ownership; CPU/GPU parity gate | O3, O4, O5; O2 conformance suite |
| O3 presentation | O3 | Lifecycle, same-domain acceptance and clock; old-queue invalidation on reset; truthful ack/readback; preroll and worker failure | Native/web consumers; O3 state-machine tests |
| Coordination | IC | Version/hash check, boundary matrix, blocker arbitration and gate sign-off; no code ownership | All workstreams |

## Workstreams and validators

| Workstream | Dependency / write ownership | Current state | Required gate before claiming PASS |
|---|---|---|---|
| Release 0 O1 | Frame/transport interface only; O6 cannot redefine it | PARTIAL — contract defined, runtime transport and tests not migrated | Descriptor/payload matrix, rational identity, source reuse/fingerprint tests |
| Release 0 O2 | Rendering semantics and `RenderedFrame`; consumes O1 | PARTIAL — target defined, final effect-order approval needs conformance | Named CPU/RGBA8 GPU/FP16 GPU cases and RGBA8 hashes |
| Release 0 O3 | Lifecycle/handoff/readback; consumes O1/O2 | PARTIAL — contract defined, implementation not claimed | Same-domain ordering/reset, late ack, preroll, failure tests |
| Release 1 O6 | Decoder/providers; consumes frozen O1 | UNVERIFIED — not started in this task | Media/format/metadata matrix against O1 |
| Release 1 O2 implementation | Renderer/graph/executors; consumes O1 | UNVERIFIED — not started in this task | O2 suite above |
| Release 1 O3 implementation | Native/web handoff, worker; consumes O1/O2 | UNVERIFIED — not started in this task | O3 suite above |
| Release 1 O4 | Cache/indicator, consumes O1 source/rendered keys and O2 output identity | UNVERIFIED — not started in this task | Source vs rendered A/B reuse, profile invalidation, indicator state tests |
| Release 2 O5 | Export, consumes O1 descriptor and O4 identity | UNVERIFIED — not started in this task | Output conversion, timing/colour/frame-count gates |
| IC cross-boundary | Decoder→canonical→graph→executor→ring→monitor; renderer→cache→playback/export; timeline→indicators | UNVERIFIED | Recorded producer and consumer results at same contract hash |

Release sequence is O1/O2/O3 definitions → IC check → disjoint Release 1
O6/O2/O3/O4 implementation → IC integration → Release 2 O5. Owners alone
edit shared types. Parallel writers require separate worktrees and target
directories per `ACTIVE_WORK_REGISTER.md`; the active Wave 2C registration
must be reconciled before assigning overlapping work. No independent agent
may redefine R0.1. IC routes interface conflicts to owners and product
choices to the user.

## Blockers and release decision

Verification this session: `cargo test -p ner-color --lib frame_tests`
**17 passed, 0 failed, 48 filtered out**. This validates the existing
descriptor/conversion subset only. `git diff --check` exited 0 (with a
line-ending warning for the preserved GPU test file). No R0.1 executable
contract test was added, and no producer/consumer integration suite was run.

| ID | Owner | Evidence | Unblock condition | State |
|---|---|---|---|---|
| R0-B1 | O2 + user | Programme v3 §12 calls source-space effect order a starting specification, final only after conformance | Named conformance results and product approval of any semantic deviation | PARTIAL |
| R0-B2 | O1/O4 | `decoder/src/types.rs::VideoFrame` assumes 4-byte pixels; playback `frame_cache.rs::FrameKey` lacks full rendered identity/fingerprint | Contract validators and identity tests added before dependent code accepts reuse | FAIL for runtime conformance |
| R0-B3 | O3 | `monitor_presentation/sidecar.rs` keys `(context_id,sequence)` and current monitor state does not implement the frozen domain fence | Old-domain queue/ack invalidation and current-domain tests | FAIL for runtime conformance |
| R0-B4 | IC/coordinator | `ACTIVE_WORK_REGISTER.md` still marks Wave 2C active; single-writer rule | Reconcile ownership and allocate disjoint worktrees before parallel assignment | PARTIAL |
| R0-B5 | O1/O2/O3 | No new executable R0.1 contract tests or current producer/consumer matrix results in this task | Add and run focused contract tests against frozen definitions | UNVERIFIED |

**Decision:** Contract text is frozen at R0.1 for implementation planning.
Release 0 is **PARTIAL**, and the parallel implementation launch is
**BLOCKED** by R0-B1, R0-B4 and R0-B5. Runtime conformance blockers R0-B2/3
are assigned to Release 1 and must not be reported as already implemented.
No production readiness or wave exit is signed here.

## Release 0.2 conformance update

At Release 0.2 start, Git still reported branch `production-readiness`, HEAD
`e0e39ab8d52707fc97b9bb6c51229508b827ce46`, zero staged, three
modified tracked files and 18 untracked status entries (the original 16 plus
the two Release 0.1 documents). All existing edits and artifacts were
preserved. This task added only the focused tests listed below and this
status update.

The R0.1 contract file remains unchanged at SHA-256
`3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`.
No interface was redefined. This update adds executable diagnostics and records
their limits. Release 0.2 is **PARTIAL**; Release 1 is **NOT CLEARED**.

### Effect order and backend evidence

| Rule | Expected from R0.1 / approved v3 plan | Verified current behaviour | Result |
|---|---|---|---|
| Media effect versus transform | Effect in source space before geometric transform | CPU `timeline/clips.rs::render_media_clip` applies effects to decoded pixels before `composite_clip` samples the transform. Graph builder `builder.rs::build_clip_source` connects `Media → Transform → EffectStack` for GPU, as executed by `executor/core.rs`; the new builder diagnostic passes. | Backend mismatch; final order **BLOCKED** |
| Effect mask versus clip mask | Each effect mask in effect-input space; clip mask in layer space after transform | Graph builder puts `MaskNode` after source/effect tail; CPU `composite_clip` resolves clip mask during transformed sampling. Effect-mask ordering in the dynamic effect stack was not numerically qualified here. | PARTIAL |
| Text effects | Rasterize → effects → transform → mask → composite | CPU `render_text_clip` rasterizes directly to canvas and does not call `apply_effects`; GPU transformed text connects `Text → Transform → EffectStack`, identity text connects `Text → EffectStack`. | Mismatch; numerical test pending |
| Transition with adjustment | Both transition sides to layer textures → transition → composite; later adjustment sees that composite | CPU transition path draws to current canvas before later adjustment. Graph builder creates `Transition` feeding a layer, then an `Adjustment` with accumulator placeholder. Combined numerical fixture not run. | PARTIAL |
| Two adjustments | Each reads the composite below, including the preceding adjustment | CPU applies adjustments successively to the canvas. RGBA8 GPU `core.rs` inserts `__composite_accumulator` only when absent and never removes it before a later adjustment. Explicit ignored GPU fixture expected red ≈64/255 after two 0.5 brightness effects; its first checked pixel was **128/255**. Visually, that pixel is twice the intended red intensity. FP16 `render_adjustment_fp16` looks up the placeholder in `outputs`; no injection was found in its execution loop. | **FAIL** for RGBA8 GPU; FP16 integration not executed |
| Global grading | After all layer compositing | CPU `timeline/core.rs` applies it after clip loop; graph builder connects `Composite → GlobalGrading → Output`. | Static order PASS; numerical parity UNVERIFIED |
| Equal-z ordering | Deterministic `(z_index, order_rank, clip_id)` | Evaluation sorts by z; graph builder stable-sorts by `(z_index, order_rank)` with insertion-order ties. No explicit clip-id tiebreaker was found. | Contract mismatch / numerical fixture pending |

The proposed source-space effect order has independent NLE precedent:
[Adobe's compositing overview](https://helpx.adobe.com/premiere/desktop/add-video-effects/work-with-composites/compositing-overview.html)
describes video effects before geometric Motion and then alpha adjustments.
That reference supports the candidate; it does not approve Octavius semantics.
The required six-case CPU/GPU numerical and visual fixture matrix has **not**
been completed. No final effect-order decision is submitted as approved; O2
and the architecture owner must review the complete matrix before R0-B1 closes.

### Executed tests and compatibility

| Command (workdir `rust/export` unless stated) | Exact result / meaning |
|---|---|
| `cargo test -p ner-decoder --lib release_0_2_integer_16bit_requires_explicit_decoder_boundary` | First execution compiled but runner exited `STATUS_DLL_NOT_FOUND (0xc0000135)`; GStreamer `bin` was absent from `PATH`. Retried with the documented SDK bin prepended: **1 passed, 139 filtered**. Real 8-bit decoder bridge rejects a 16-byte 2-pixel payload; explicit integer-16 bridge accepts it, preserves descriptor/source-colour/timestamp, and converts to FP16 working. |
| `cargo test -p ner-render-graph --test builder_roundtrip release_0_2_media_effect_order_diagnostic` | **1 passed, 34 filtered**. Actual builder wiring is transform before effect; diagnostic evidence, not conformance. |
| `cargo test -p octavius-tauri-shell --lib release_0_2_old_generation_ack_diagnostic` (`apps/desktop/src-tauri`, SDK bin on `PATH`) | **1 passed, 1330 filtered**. Real sidecar acknowledges an old-generation queued entry after a new-generation entry is registered; diagnostic evidence of O3 gap. |
| `cargo test -q -p ner-gpu --test executor_test release_0_2_two_adjustments_compose_sequentially -- --ignored --nocapture` (SDK bin on `PATH`) | **0 passed, 1 failed, 69 filtered**. Expected red ~64, actual red 128. Test is ignored in ordinary suites until O2 fixes the behaviour. |
| `git diff --check` | Exit 0; existing CRLF warning on preserved `gpu/src/executor/tests.rs`. |

No new O1 identity/fingerprint/cache-reuse executable type exists yet, and
the full O2/O3 conformance matrices have not passed. Existing descriptor tests
and these diagnostics cannot substitute for producer/consumer qualification.

| Boundary | Current compatibility | Owner / consequence |
|---|---|---|
| Decoder → O1 | Explicit RGBA8 and integer-16 canonical bridges exist; `VideoFrame` still has no format/stride/alpha or rational source sample identity. | O1 owns transport contract; O6 adapts providers. PARTIAL. |
| O1 → O2 | `RenderedFrame` derives descriptor-equivalent format from profile but has no full rendered content identity. | O2 must attach identity without replacing `FrameDescriptor`. PARTIAL. |
| O2 → O3 | Sidecar carries composition identity but is keyed only by context/sequence; old-domain ack diagnostic demonstrates missing fence. | O3 owns handoff, not representation. FAIL for R0.1 acceptance. |
| Renderer → cache | Playback `FrameKey` carries frame index, geometry, profile, pixel format, but not full sequence/revision/timebase/dependency identity or verified source fingerprint. | O4 consumes O1/O2 keys. PARTIAL. |
| Renderer → export | Profile and explicit RGBA8 conversion paths exist; no R0.1 identity/descriptor end-to-end matrix was run. | O5 consumes O1/O4. UNVERIFIED. |

### Wave 2C ownership decision

`ACTIVE_WORK_REGISTER.md` AW-20261219-03 names **Work Buddy** as the active
Wave 2C implementer. Its 2C-1 preview delivery, 2C-2 precision-aware cache,
2C-3 export propagation and 2C-4 profile selection are recorded as
implemented, with integration/qualification still open. KI-28 high-bit-depth
streaming and GTX 1650 end-to-end qualification remain with that existing
assignment. The broad registered write scope includes shell presentation and
playback files that O3 would also need. **Work Buddy retains the existing
assignment; no O3 writer is launched on overlapping files until the
coordinator records a disjoint handoff or a non-overlapping worktree/write
scope.** Completed 2C-1..4 work receives integration qualification, not
duplicate implementation. O1 transport and O2 `RenderedFrame` identity are
dependencies for any new O3 handoff; O4 identity is needed for cache
qualification. This is the ownership boundary, and the overlap remains an
assignment gate rather than grounds to replace the active worker.

### Remaining blockers for Release 1

| ID | Owner | Evidence | Unblock condition | State |
|---|---|---|---|---|
| R0-B1 | O2 + architecture owner | CPU/GPU effect-order mismatch; only builder fixture run, six-case matrix absent | Independent expected-result fixtures run on CPU/RGBA8 GPU/FP16 GPU; final semantic order reviewed and approved | BLOCKED |
| R0-B2 | O1/O4 | `VideoFrame` implicit RGBA8; no source/rendered identity or verified fingerprint reuse test | O1 transport/identity and O4 key consumer tests pass | BLOCKED |
| R0-B3 | O3 | Old-generation sidecar ack test confirms stale entry can be acknowledged | Current-domain queue invalidation and acknowledgement/lifecycle tests pass | BLOCKED |
| R0-B4 | IC / Wave 2C owner | AW-20261219-03 overlaps prospective O3 files | Coordinator records disjoint handoff and separate worktree/target ownership | BLOCKED for O3 launch |
| R0-B5 | O1/O2/O3 | Only targeted diagnostics, no full producer/consumer matrix | Required R0.2 contract suites execute and pass | BLOCKED |
| R0-B6 | O2 | Two-adjustment GPU fixture failed at red 128 versus expected 64; FP16 placeholder lookup unqualified | Frame-scoped accumulator fixed and CPU/RGBA8 GPU/FP16 GPU parity fixture passes | FAIL |

No Release 1 parallel-launch signature and no production-readiness claim.

## Release 0.3 remediation update

At task start: branch `production-readiness`, HEAD
`e0e39ab8d52707fc97b9bb6c51229508b827ce46`, seven modified tracked
files, 18 untracked entries, zero staged. The R0.1 contract was **not**
revised; SHA-256 remains
`3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`.
No pre-existing work or artifacts were discarded.

### O2 sequential adjustment correction

Root cause: `executor/core.rs` materialized the special
`__composite_accumulator` only when the output map lacked it, then retained it
after an adjustment. Later RGBA8 adjustments read the first accumulator, so
two half-brightness passes produced red 128/255 instead of about 64/255.
`executor/fp16.rs` did not materialize this special input at all. The
topological sorter previously ignored the virtual dependencies from an
adjustment to every layer below it, so even an injected FP16 accumulator
would not have guaranteed ordering.

`gpu/src/executor/types.rs` now finds the containing composite's lower layers
and adds their inputs as adjustment dependencies. Both GPU executors build a
fresh lower-layer composite for each adjustment and retire the placeholder
after that node. The original `release_0_2_two_adjustments_compose_sequentially`
test is enabled with its 64/255 assertion intact. Additional fixtures cover
one/two/three adjustments, unequal brightness values, noncommuting brightness
and invert in both layer orders, and separate frames on one executor. FP16
readback is checked as canonical linear-premultiplied data and converted
explicitly to RGBA8 for the numerical comparison. Existing one-adjustment
coverage remains in `test_adjustment_layer_applies_full_frame_over_accumulator`.

### Effect order and presentation

The new GPU blur/transform fixture compares **actual** effect-before-transform
and transform-before-effect graphs over a rounded shape. Maximum channel
difference after RGBA8 delivery conversion: **38** in the RGBA8 profile,
**67** in the FP16 profile. This proves the candidate orders are observably
different. The builder diagnostic still shows the current graph puts effects
after transform; CPU media still applies effects before geometric compositing.
No CPU/GPU numerical matrix for effect masks, text, transition/adjustment and
global grade has passed, and the final product order is **not approved**.
O2 must complete that matrix and submit its evidence to the architecture
owner before changing the graph semantics.

O3 remediation is **not started**. The user replied that they need to check
with Work Buddy about releasing `apps/desktop/src-tauri/src/monitor_presentation/`.
That directory and all O3 shared files remain untouched in Release 0.3.
Read-only call tracing shows `frame_stream.rs::send_rgba_with_composition`
registers the sidecar by `(context_id, sequence)`; `commands/preview_stream.rs::octavius_preview_ack`
acknowledges that pair without current-generation identity. `state/render.rs`
performs a separate composition check for still acceptance, so removing the
old sidecar entry is not itself proof of physical presentation. O3 must trace
and test the full publication/queue/ack/current-state sequence after an
explicit disjoint handoff; no scanout claim is made.

### Test evidence (after O2 change)

Commands below used `C:\Users\jishu\AppData\Local\Programs\gstreamer\1.0\msvc_x86_64\bin`
at the front of `PATH` and ran from `rust/export`.

| Command | Exact result |
|---|---|
| `cargo test -q -p ner-gpu --test executor_test release_0_ -- --nocapture` | 3 passed, 0 failed; original two-adjustment test included |
| `cargo test -q -p ner-gpu --test executor_test release_0_3_adjustment -- --nocapture` | 3 passed, 0 failed; chain lengths, FP16 and noncommuting order |
| `cargo test -q -p ner-gpu --test executor_test release_0_3_blur_transform_order_produces_distinct_pixels -- --nocapture` | 1 passed, 0 failed; RGBA8 maximum difference 38, FP16 maximum difference 67 |
| `cargo test -q -p ner-gpu --test executor_test solids_and_effects::` | 29 passed, 0 failed; includes existing one-adjustment regression |
| `cargo test -q -p ner-gpu --lib` | 36 passed, 0 failed |
| `cargo test -q -p ner-renderer --lib matte_mask_tests` | 8 passed, 0 failed |
| `cargo test -q -p ner-renderer --lib eo08_4_effect_parity_gates` | 1 passed, 0 failed; existing selected-effect parity only |
| `cargo test -q -p ner-color --lib frame_tests` | 17 passed, 0 failed |
| `cargo test -q -p ner-decoder --lib frame::tests` | 10 passed, 0 failed |
| `cargo test -q -p ner-render-graph --test builder_roundtrip` | 35 passed, 0 failed |
| `git diff --check` | Exit 0; line-ending warnings on preserved/edited GPU files |

The adjustment fix is **implemented and integration-tested on the GPU graph
executor fixtures**. CPU/GPU effect-order conformance, O3 generation fencing
and O1/O2/O3 full cross-boundary compatibility remain **UNVERIFIED or FAIL**
as noted above. Wave 2C remains with Work Buddy: 2C-1..4 implemented,
KI-28 and GTX 1650 E2E qualification outstanding. No overlapping O3
assignment begins without Work Buddy's handoff and IC's recorded disjoint
write scope.

| ID | Owner | Evidence | Unblock condition | Current state |
|---|---|---|---|---|
| R0-B1 | O2 + architecture owner | Builder and CPU order differ; blur/transform candidates differ by 38/67; matrix incomplete | Complete six-case CPU/RGBA8 GPU/FP16 GPU matrix, approve final order, then implement and retest | BLOCKED |
| R0-B2 | O1/O4 | Frame transport and cache identity gaps recorded above | O1 producer/consumer identity and fingerprint tests | BLOCKED |
| R0-B3 | O3 | Old-generation sidecar ack diagnostic; no reset fence | Disjoint handoff, implementation and lifecycle/integration tests | BLOCKED |
| R0-B4 | IC + Work Buddy | User is checking O3 presentation-directory handoff; AW-20261219-03 remains active | Work Buddy release plus explicit disjoint ownership/worktree record | BLOCKED for O3 |
| R0-B5 | O1/O2/O3 | Partial tests above, no full cross-contract matrix | Required contract matrix passes at same hash | BLOCKED |
| R0-B6 | O2 | Previously red 128 vs expected 64; now original and additional GPU fixtures pass | Remains closed while regression fixtures pass | PASS for GPU adjustment scope |

**Release 0.3: PARTIAL. Release 1: NOT CLEARED.** No production-readiness
claim and no implementation outside the assigned O2 correction was started.

## Release 0.3 ownership handoff (2026-12-20)

The human directed the current Codex session to take Release 0.3 integration
coordination (AW-20261220-02) and record the ownership decision locally. The
general control-system coordinator assignment retains its other scope. This
section supersedes the earlier pending
Work Buddy handoff statements above; it does not retroactively change Wave
2C-1..4 implementation evidence. At the handoff, the repository was on
`production-readiness` at `e0e39ab8d52707fc97b9bb6c51229508b827ce46`.
The frozen R0.1 contract file remains unchanged: SHA-256
`3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`.

AW-20261219-03 is superseded **for future writes**. Its already implemented
2C-1..4 work is preserved; KI-28 and GTX 1650 end-to-end qualification remain
open and require a new disjoint assignment. AW-20261220-01 assigns O3 exactly
these six files, with no remaining Wave 2C write claim on them:

1. `apps/desktop/src-tauri/src/monitor_presentation/deadline.rs`
2. `apps/desktop/src-tauri/src/monitor_presentation/identity.rs`
3. `apps/desktop/src-tauri/src/monitor_presentation/mod.rs`
4. `apps/desktop/src-tauri/src/monitor_presentation/sidecar.rs`
5. `apps/desktop/src-tauri/src/monitor_presentation/state.rs`
6. `apps/desktop/src-tauri/src/monitor_presentation/tests.rs`

This resolves the **recorded ownership overlap** R0-B4. It does not establish
that the other Release 0 gates have passed or that O3 remediation has begun.
O3 source edits await the Release 0 gate conditions and the next implementation
task. Cross-directory O3 changes need a separate scope decision. The
previously modified `monitor_presentation/tests.rs` is preserved.

| Gate | Current evidence | State |
|---|---|---|
| R0-B1 effect order | Source-space semantics adopted; builder/CPU/GPU conformance matrix passes (see the R0-B1 decision section below). Residual non-ordering items recorded there | RESOLVED for Release 0.3 conformance scope |
| R0-B2 frame/cache identity | Whole-file SHA-256 source fingerprint (cached by path+stat, race-checked), playback cache identity (sequence/revision/timebase), profile-aware artifact identity, and runtime producer→consumer integration for both the live path and the disk bake path pass (see the R0-B2 completion section below) | PASS for the identity/integration scope; worker-thread orchestration and WebView upload outside evidence |
| R0-B3 old-generation acknowledgement | Sidecar domain fence, lifecycle fences, wire-sequence identity reconciliation and wired regressions implemented and passing in the focused scope (see the O3 sections below). Live-editor end-to-end verification remains outstanding | PASS for tested Rust/frontend-contract scope; runtime E2E UNVERIFIED |
| R0-B4 ownership | AW-20261219-03 future write scope removed; AW-20261220-01 lists all six O3 files exclusively | RESOLVED in the register; no runtime claim |
| R0-B5 cross-contract compatibility | Full same-hash producer/consumer matrix remains unrun | BLOCKED |
| R0-B6 adjustment regression | Original sequential-adjustment test and additional GPU fixtures passed in Release 0.3 | PASS for tested GPU scope |

**Release 0.3 remains PARTIAL; Release 1 remains NOT CLEARED.** This handoff is
a coordination change only. No O3 source change, O2 order approval, or new
runtime qualification is claimed here.

### O3 shared-interface ownership expansion (2026-12-20)

The human expanded AW-20261220-01 from the six `monitor_presentation/` files
above to these exact additional files:

| Additional O3 file | Responsibility |
|---|---|
| `apps/desktop/src-tauri/src/commands/preview_stream.rs` | Fence attach/detach and validate the IPC acknowledgement against the current domain before returning a native verdict |
| `apps/desktop/src-tauri/src/state/core.rs` | Fence generation/revision changes and prevent stale accepted-composition state |
| `apps/desktop/src-tauri/src/state/transport.rs` | Apply rendering-profile configuration and its generation/domain fence atomically under the publication gate |
| `apps/desktop/src-tauri/src/tests/monitor_presentation_integration_tests.rs` | Exercise the wired AppState lifecycle and acknowledgement boundary |

The complete O3 write boundary is these three files plus
`monitor_presentation/{deadline,identity,mod,sidecar,state,tests}.rs`, and
the two frontend acknowledgement files added by the later expansion
(`webgpu-preview-canvas.tsx`, `webgpu-preview-contract.test.ts`) - **twelve
files total**. AW-20261219-03 has no future write ownership of any of them.
`frame_stream.rs` and the ORPV wire remain read-only dependencies.
R0.1 is unchanged at SHA-256
`3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`.
This assignment does not clear the Release 0.3 exit gate or launch Release 1.

## Release 0.3 O3 presentation domain fence — resumed session (2026-12-20)

The previous O3 session stopped on rate limits with the backend fence
implemented but unverified and the frontend boundary untouched. Recovery
confirmed: no cargo/rustc/octavius test process was still running, so no
duplicate build was launched and no earlier result is claimed. All
pre-existing modifications and untracked artifacts were preserved; nothing
was reset, stashed, cleaned, staged, committed or pushed.

**Root cause.** The sidecar keyed acknowledgements by `(context_id,
sequence)` only. After a generation/revision/profile/attachment transition,
an old-domain entry could still be acknowledged, and the frontend applied
every ack verdict unconditionally, so a late response for a superseded
frame overwrote current monitor validity.

**Implementation completed in this session (on top of the preserved prior
session work):**

| File | Change |
|---|---|
| `apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx` | Record the exact identity of the last presented frame (`latestPresentedIdentity`) after upload and before ack; in the ack `.then`, ignore the verdict when unmounted (`cancelled`), when it names any other kind/context/sequence/generation/revision, or when `outcome === "duplicate"`; clear the recorded identity on attach and cleanup. Valid current-frame verdicts still apply. No new identity protocol: the existing ORPV composition/generation fields are reused. |
| `apps/editor-ui/tests/webgpu-preview-contract.test.ts` | New test "a late ack verdict cannot overwrite the current presentation" pinning the fence ordering. |
| `apps/desktop/src-tauri/src/monitor_presentation/sidecar.rs` | An ack removed for domain mismatch or out-of-order sequence is now remembered as invalidated, so a repeat reports `Stale` instead of `Unknown`. |
| `apps/desktop/src-tauri/src/monitor_presentation/tests.rs` | Out-of-order test now also asserts the repeated stale ack. |

Prior-session O3 work preserved and re-verified: sidecar domain fence
(`fence`/`detach`/`invalidate_kind`/`is_current`, registration rejection,
wrap-aware `sequence_after`), `MonitorState::on_domain_changed`, atomic
`acknowledge_on_state` under `publish_gate`, lifecycle fences in
`state/core.rs` (generation, revision/content-edit, still generation and
cancel, accepted-composition guard) and the atomic profile fence in
`state/transport.rs` (`preview_configure_with_profile` holds
`publish_gate` across profile publication and `bump_preview_generation_locked`).

**Lifecycle transitions fenced (all under `publish_gate`):** generation
bump (transport/seek/step/edit-supersede/import paths), snapshot revision
change (content edit), still generation, still cancellation (PausedStill
kind only), attach (new context), detach, and rendering-profile change.
Verified against `preview_snapshot.invalidate()` call sites: content edit
fences directly; hard invalidation and edit supersede fence via the
generation bump.

**Verification (exact commands and results):**

| Command | Result |
|---|---|
| `cargo test -p octavius-tauri-shell --lib monitor_presentation` (GStreamer `bin` on `PATH`, `LIBCLANG_PATH` corrected, target `D:\octavius-tauri-target`) | **30 passed, 0 failed**, 1306 filtered |
| `cargo test -q -p octavius-tauri-shell --lib frame_stream` | **13 passed, 0 failed** |
| `cargo test -q -p octavius-tauri-shell --lib presentation` | **32 passed, 0 failed** |
| `cargo test -q -p octavius-tauri-shell --lib state_cache_tests` | **27 passed, 0 failed** |
| `cargo test -q -p octavius-tauri-shell --lib transport_tests` | **38 passed, 0 failed** |
| `node --import tsx --test tests/webgpu-preview-contract.test.ts` (from `apps/editor-ui`) | **13 passed, 0 failed**, including the new stale-ack test |
| `npx tsc --noEmit` (from `apps/editor-ui`) | Exit 2 with only the pre-existing documented error `tests/agent-harness.test.ts(360,15)`; no new errors from the canvas change |
| `git diff --check` | Exit 0 (CRLF warnings only, on preserved GPU files) |

Coverage of the required behaviours: current-domain ack succeeds;
old-domain ack rejected; old ack arriving before the first replacement
frame rejected (`release_0_3_generation_replacement_drains_before_new_frame_and_preserves_current_ack`);
seek/revision/profile transitions reject pending acks; reattach, still
cancel and failure reject; out-of-order ack cannot rewind; duplicate ack
safe; frontend verdict cannot overwrite a newer presentation (contract
test). **Not verified:** live-editor end-to-end behaviour in the running
app; source-monitor attach/ack path (separate command, outside this
boundary); the pre-existing `frame_stream.rs` behaviour of still sending a
frame whose sidecar registration was rejected (frontend admission remains
the defence there; `frame_stream.rs` is a read-only dependency).

**Contract hash:** `RENDERING_RELEASE_0_CONTRACTS.md` unchanged at SHA-256
`3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`
(recomputed this session).

**Remaining Release 0 blockers:** R0-B1 (effect-order conformance matrix +
approval) BLOCKED; R0-B2 (O1/O4 identity/fingerprint reuse) BLOCKED;
R0-B5 (full same-hash producer/consumer matrix) BLOCKED. R0-B3 is PASS for
the tested Rust/frontend-contract scope with runtime E2E UNVERIFIED.
R0-B4 is resolved in the register (AW-20261220-01/02).

**Release 0.3 remains PARTIAL. Release 1 remains NOT CLEARED.** No
production-readiness claim is made.

## Release 0.3 R0-B1 effect-order conformance decision (2026-12-20)

**Decision — approved semantics contract.** One ordering for CPU, RGBA8 GPU
and FP16 GPU:

```text
Source (decode/rasterize)
  → temporal pre-pass (media only, source space)
  → clip effects, in authored order, per-effect masks in effect-input space
  → crop (media only)
  → geometric transform (scale/rotate/flip/anchor)
  → clip mask in layer (canvas) space
  → composite layers (transitions produce one blended layer; adjustments
    read the composite below sequentially, each followed by its clip mask)
  → global grading
  → output
```

Rationale, independent of either legacy backend: effect parameters are
authored against source pixels (e.g. blur radius in source px), so they
must be scale-invariant in source space; this matches the CPU media path's
long-standing behaviour and the NLE precedent recorded at Release 0.2
(Adobe compositing overview). The GPU builder previously emitted
transform-before-effects. Changing the builder (one place) aligns both GPU
profiles at once and preserves established CPU export output.

**Changes made for conformance:**

| Area | Change |
|---|---|
| `render-graph/src/builder.rs` | Media: `Media → EffectStack → Crop → Transform` (was `Media → Crop → Transform → EffectStack`). Text (transformed): `Text → EffectStack → Transform`. ColorMatte and Shape: `Solid/Shape → EffectStack → Transform`, preserving identity fast paths. |
| `renderer/src/timeline/clips.rs` | CPU text clips now apply clip effects (identity path via a source-space raster temp composited with opacity+mask; transformed path on the raster buffer before the block transform) and CPU adjustment layers now honor clip masks. Previously both were silently ignored on CPU while GPU honored them. |
| `renderer/src/transform.rs` | `composite_block_transform_masked` variant; the original signature delegates with no mask (existing tests unchanged). |
| `gpu/src/executor/composite.rs`, `gpu/src/executor/fp16.rs` | Per-effect masks inside Adjustment nodes are now honored exactly like EffectStack (masked contribution over-blended over the un-masked input, both profiles). Previously ignored on GPU while CPU `apply_effects` honored them. Textures are held in `Arc` in the RGBA8 adjustment loop to share the effected output with the mask pass (wgpu `Texture` is not `Clone` here). |

**Fixture matrix (expected from the contract above, not from either backend):**

| Boundary | Fixture | Expected | Result |
|---|---|---|---|
| Media effects vs transform (builder) | `release_0_3_media_effect_order_conformance`, `video_only_graph_shape_is_unchanged` | EffectStack consumes Media; Transform consumes EffectStack | PASS |
| Media effects vs transform (GPU pixels, RGBA8+FP16) | `release_0_3_blur_transform_order_produces_distinct_pixels` | Source-space blur band wider after 2x: measured alpha-band 100 vs 72 (RGBA8) / 64 (FP16) | PASS |
| Media effects vs transform (CPU pixels) | `release_0_3_cpu_media_blur_runs_in_source_space_before_scale` | Band scales with transform: control=0, band_1x=2, band_2x=4 | PASS |
| Text effects (builder) | `release_0_3_text_effect_order_conformance` | EffectStack consumes Text; Transform consumes EffectStack | PASS |
| Text effects (CPU pixels, scale 1 and 2) | `release_0_3_cpu_text_effects_applied_identity_and_transformed` | Inverted glyphs visible: dark pixels 29 (1x) / 38 (2x) vs control 0 | PASS |
| Masks vs effects | CPU adjustment-mask fixture (right half inverted, left untouched); GPU adjustment effect-mask fixture both profiles; builder MaskNode-after-transform wiring (existing) | Mask gates after effects in layer space | PASS (identity placement; see residuals) |
| Transitions + adjustments | CPU `release_0_3_cpu_adjustment_sees_transition_output` (adjusted == invert(transition-only) ±1); GPU sequential-adjustment fixtures (`release_0_2_*`, `release_0_3_adjustment_*`, incl. FP16 and noncommuting order) | Adjustment observes the transition/composite output below it | PASS |
| Multiple adjustments | CPU double-invert identity; GPU chains 1/2/3 steps + frame isolation | Sequential composition, frame-scoped accumulator | PASS |
| Global grading | Builder order test; CPU `release_0_3_cpu_global_grading_after_clips` (gray 128 → 255 with exposure +1) | Grading after all clips | PASS |
| ColorMatte/Shape order | Builder conformance (matte); CPU existing shape/colormatte suites in full lib run | Effects before transform | PASS (builder-wiring level) |

**Verification (exact commands, GStreamer `bin` on `PATH`, corrected
`LIBCLANG_PATH`, target `D:\octavius-tauri-target`):**

| Command | Result |
|---|---|
| `cargo test -q -p ner-render-graph --test builder_roundtrip` | **38 passed, 0 failed** |
| `cargo test -p ner-gpu --test executor_test release_0_ -- --nocapture` | **6 passed, 0 failed** |
| `cargo test -q -p ner-gpu --test executor_test` | 73 passed, 2 failed — both documented pre-existing load-sensitive `media_streaming::cold_start_*` flakes (KI-30); **both pass serially** (`--test-threads=1`: 2 passed) |
| `cargo test -q -p ner-gpu --lib` | **36 passed, 0 failed** |
| `cargo test -p ner-renderer --lib effect_order_conformance -- --nocapture` | **6 passed, 0 failed** |
| `cargo test -q -p ner-renderer --lib` | **473 passed, 0 failed** |
| `cargo test -q -p octavius-tauri-shell --lib monitor_presentation` | **30 passed, 0 failed** (rebuild with new builder; O3 unaffected) |

**Residuals (not ordering discrepancies; recorded honestly):**

- Merged/compound clips still render blank on GPU (typed-error/recursive
  evaluation is Wave 1 W1.4 work, outside this boundary list; CPU renders
  children). Not an ordering defect.
- Clip-mask *coordinate space* for offset/scaled clips (GPU mask texture
  space vs CPU canvas space) was not re-qualified here; the mask fixture
  uses identity placement, where both coincide. Ordering (mask after
  transform) conforms.
- CPU and GPU blur *kernels* and some effect-parameter semantics (e.g.
  brightness offset on CPU vs multiply on GPU) pre-date this work and are
  EO08 parity scope; conformance here is defined by ordering properties,
  not pixel-identical kernels.
- No dedicated GPU Shape-effect pixel fixture; shape follows the matte
  builder pattern, and existing CPU shape suites pass in the full lib run.

**R0-B1 is resolved for the Release 0.3 conformance scope above.**
Remaining blockers: R0-B2 and R0-B5 (identity/cache + full cross-contract
matrix). **Release 0.3 remains PARTIAL. Release 1 remains NOT CLEARED.**
The R0.1 contract file is unchanged (SHA-256
`3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`,
recomputed this session).

## Release 0.3 R0-B2 transport and cache identity update (2026-12-20)

**Verdict: PARTIAL.** Identity is implemented and verified at the unit and
cache-API level; the full runtime producer?consumer path was not executed.
No commit, staging or cleanup was performed; all pre-existing work preserved.

### Identity fields verified

| Scope | Fields | Independence |
|---|---|---|
| SourceCanonical (decoder memo) | content fingerprint (size + FNV of first/last 64 KiB), source frame index, per-provider stream instance | Excludes sequence, revision and rendering profile: a provider memo survives a sequence revision. Same content at another path shares identity. |
| RenderedWorking/Delivery (playback frame cache) | `FrameKey {frame_index, width, height, raster w/h, RenderingProfile, CachePixelFormat}` + `CacheIdentity {sequence_id, snapshot_revision, timebase num/den}` | Never served across sequence, revision, timebase or profile. |
| Disk preview artifact | `PreviewSegmentKey {schema 3, sequence_id, frames, dependency_hash, profile_hash}`; profile hash now includes `RenderingProfile`; projection now includes clip name, merged-entry interiors and their keyframe tracks, and transition `reverse` | A profile or projection change produces a different expected key; the old artifact is a safe miss. |
| Delivery identity (O3) | unchanged | Read-only dependency for this task; not modified. |

Schema was bumped 2?3 because canonicalization changed. Old artifacts become
unreachable by exact-key lookup (safe miss ? rebake) and age out via the disk
LRU; no incorrect reuse is possible because lookup is full-key equality.

### Lookup and invalidation behaviour

- Playback `FrameCache`: `set_identity` clears on sequence/revision/timebase
  change; entries carry the identity epoch and are never served outside it;
  a profile change and `set_revision` also clear. Returning to an older era
  cannot resurrect entries (epoch never rewinds).
- Decoder memos: keys are `(content identity, frame index)`. A size/mtime
  change refreshes the identity and clears the memo; identical content at a
  different path shares identity.
- Artifact cache: profile or projection changes alter the expected key, so a
  stale artifact is a miss, never a hit.
- Shell wiring: `invalidate_render_caches` and `note_preview_content_edit`
  install the identity derived from the render snapshot (sequence id,
  revision, exact frame rate) under the same publish gate as the revision.

### Acceptance tests (exact commands and results)

| Command | Result |
|---|---|
| `cargo test -q -p ner-decoder --lib media_identity` | **3 passed**: identical content at different paths has one identity; size/head/tail changes change it; a middle-byte same-size change is documented as NOT detected. |
| `cargo test -q -p ner-decoder --lib source_identity_tests` | **1 passed**: in-place change refreshes identity and clears the memo. |
| `cargo test -q -p ner-decoder --lib` | **142 passed, 0 failed, 2 ignored**. |
| `cargo test -q -p octavius-preview-cache --lib` | **74 passed**: clip name, merged interiors and transition reverse each change the dependency hash; a rendering-profile change changes the profile hash. |
| `cargo test -q -p octavius-playback --lib frame_cache` | **24 passed**: sequence/revision/timebase identity change invalidates and never resurrects; profile and payload-format refusal unchanged. |
| `cargo test -q -p octavius-tauri-shell --lib state_cache_tests` | **28 passed**: production `live_cache_insert`/`cached_frame_rgba` serve only inside the current identity era. |
| `git diff --check` | Exit 0 (CRLF warnings only). |

### Integration-path evidence and limits

- The AppState insert/serve helpers were exercised with the identity injected
  directly into the same cache the production path uses; the snapshot
  rebuilder does not run in unit tests.
- The full runtime producer?consumer path (live render ? `FrameCache` ?
  delivery) and the disk bake producer path were **not** executed in this
  session: UNVERIFIED.
- The "field changes pixels" half of the three-part key proof is code-reading
  evidence (evaluation consumes clip name, merged interiors and transition
  reverse), not a decoded-frame A/B bake.

### Remaining limitations

- The heuristic content fingerprint does not detect a same-size edit confined
  to unsampled middle bytes; callers needing certainty must use a whole-file
  hash. Asserted by test, not hidden.
- No runtime whole-file cryptographic hash is computed.
- The FP16 preview cache remains unpopulated because the shell payload is an
  explicit RGBA8 boundary artifact under AD-14 - by design, not an identity
  defect.
- Readback/tap payload format remains an O1/O3 item.
- R0-B5 (full same-hash producer/consumer matrix) is still required.

**Release 0.3 remains PARTIAL. Release 1 remains NOT CLEARED.** R0.1 is
unchanged at SHA-256
`3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`.

## Release 0.3 R0-B2 completion: fingerprint integrity and runtime integration (2026-12-20)

The earlier R0-B2 update is superseded by this one for the fingerprint and
integration clauses. The cache identity architecture was preserved; no O3
delivery identity, no R0-B1 semantics and no R0.1 contract text was changed.

### Fingerprint algorithm

Source identity is now the **SHA-256 of the whole file** (`sha2`, already a
dependency of the decoder crate; no new dependency), streamed in 1 MiB
blocks. It replaces size + FNV(head 64 KiB) + FNV(tail 64 KiB), which could
not see a same-size edit in unsampled middle bytes.

- **Race safety:** file metadata (size, mtime) is captured before and after
  the read. If it moved, the digest is discarded and retried (max 3
  attempts). A file that keeps changing yields an explicitly stat-derived
  *unverified* identity - never a claim of content verification - which a
  later stat change replaces.
- **Lifecycle/perf:** the digest is computed at provider open, cached
  process-wide by `(path, size, mtime)` (64-entry bound, cleared wholesale
  when full), and shared by every cursor on that file. Memo access only runs
  one `stat`; a change refreshes the digest and clears the memo. Nothing
  hashes per frame.
- **Cost:** one full read per unique file state per process. At typical
  SHA-256 throughput (~0.5-1 GB/s) a 415 MB source costs ~0.4-0.8 s once at
  open; larger files scale linearly.
- **Residual limitation:** a write that preserves both size and mtime after
  the provider's last stat is not detected within that provider's lifetime;
  opening a new provider re-hashes and detects it. Documented by test
  (`a_stat_change_refreshes_the_identity` covers stat changes; the cache
  key itself is content-exact).

### Identity fields

Source memo keys are `(MediaContentId, frame_index)`; `MediaContentId` is
the 32-byte SHA-256. The key carries no sequence id, revision or rendering
profile, so a source memo survives sequence revisions and profile changes,
while identical content at different paths shares identity.

### Integration evidence

| Command | Result |
|---|---|
| `cargo test -q -p ner-decoder --lib` | **143 passed, 0 failed, 2 ignored** (incl. 4 media-identity tests: same-size head/middle/tail edits all change identity; same content different paths equal; stability; stat refresh. Plus the provider memo invalidation test.) |
| `cargo test -q -p octavius-preview-cache --lib` | **74 passed** |
| `cargo test -q -p octavius-playback --lib frame_cache` | **24 passed** |
| `cargo test -q -p octavius-tauri-shell --lib state_cache_tests` | **28 passed** |
| `cargo test -q -p octavius-tauri-shell --lib rendering_identity_integration -- --nocapture` | **2 passed**: (a) published snapshot ? `render_frame_cancellable` ? `live_cache_insert` ? `cached_frame_rgba` ? ORPV `send_frame_with_composition` (wire payload exactly `HEADER_LEN + w*h*4`, header geometry/sequence matching) ? `note_composition_accepted` ? `acknowledge_on_state` current-domain ack; (b) revision, timebase (25 fps snapshot ? identity `25/1`) and rendering-profile changes each invalidate incompatible frames. |
| `cargo test -q -p octavius-preview-cache --test bake_roundtrip -- --nocapture` (ffmpeg/ffprobe on `PATH`) | **1 passed** in 1.09 s: real `project_chunk` ? `expected_segment_key` ? ffmpeg segment ? ffprobe validation ? manifest ? `PreviewArtifactStore::commit` ? `lookup` ? `SegmentSequentialReader` decode of first and last frames; clip rename miss; rendering-profile miss; schema-2 key miss; same-snapshot key equality. Skips with a message when ffmpeg is absent. |
| `git diff --check` | Exit 0 (CRLF warnings only) |

### Observed O3 issue (reported, not fixed here)

In the live integration, delivery stores the **pre-send** composition
(`live_composition` sets `sequence: 0`), while `acknowledge_on_state`
confirms validity by comparing the monitor composition's sequence to the
wire sequence. A current-domain ack therefore returns `removed` with
`valid_for_current_asset=false, valid_for_current_request=false`. The test
proves the intended contract with a post-send identity. This is O3 scope and
was left untouched.

### Verdict

**R0-B2: PASS for the required identity and cache integration evidence.**
Worker-thread orchestration and the WebView upload leg are not exercised;
the source/cache/presentation types and the producer?consumer chains are.
Release 0.3 remains PARTIAL overall (R0-B1, R0-B5 state unchanged); Release 1
remains NOT CLEARED. R0.1 SHA-256 unchanged:
`3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`.

## O3 wire-sequence identity correction (2026-12-20)

**Root cause.** The live delivery path builds its `CompositionIdentity` before the
ORPV send (`preview_loop/delivery.rs::live_composition`, `sequence: 0`) because
the sequence does not exist yet. `frame_stream.rs::send_rgba_inner` allocates it
exactly once (`sequence.fetch_add(1)`), passes it to the registration closure and
writes the same value into the ORPV header - so registration and transmission
already agree. But `note_composition_accepted` stored the pre-send composition
unchanged, and `acknowledge_on_state` confirms validity by comparing the monitor
composition's sequence to the wire sequence. A valid current-domain ack could
therefore remove its sidecar entry without confirming presentation.

**Correction (inside the O3 boundary; `frame_stream.rs` and `delivery.rs` untouched).**

| File | Change |
|---|---|
| `monitor_presentation/identity.rs` | `CompositionIdentity::same_presentation_content` - equality of kind/context/generation/revision/frame_index/timestamp, deliberately excluding the send-time sequence. |
| `monitor_presentation/sidecar.rs` | `PresentationSidecar::sequence_for(&CompositionIdentity) -> Option<u64>` - resolves the wire sequence of the newest current-domain entry with that presentation content. Retired/closed domains resolve nothing. |
| `state/core.rs` | `note_composition_accepted` adopts the sidecar-resolved sequence before storing monitor state. Native-presented frames have no sidecar entry and keep their placeholder (they are never ORPV-acked). |
| `monitor_presentation/tests.rs` | `release_0_3_sequence_for_resolves_the_transmitted_identity`: pre-send identity resolves to the registered sequence, different content does not, a fenced domain does not. |
| `tests/rendering_identity_integration_tests.rs` | The pre-send ack now asserts `valid_for_current_asset && valid_for_current_request`; the sidecar lookup is asserted equal to the ORPV header sequence; duplicate ack asserts no second confirmation. |

**Test evidence.**

| Command | Result |
|---|---|
| `cargo test -q -p octavius-tauri-shell --lib monitor_presentation` | **31 passed, 0 failed** |
| `cargo test -q -p octavius-tauri-shell --lib rendering_identity_integration` | **2 passed, 0 failed** |
| `cargo test -q -p octavius-tauri-shell --lib frame_stream` | **13 passed, 0 failed** |
| `cargo test -q -p octavius-tauri-shell --lib presentation` | **33 passed, 0 failed** |
| `node --import tsx --test tests/webgpu-preview-contract.test.ts` (apps/editor-ui) | **13 passed, 0 failed** |
| `git diff --check` | Exit 0 (CRLF warnings only) |

**Preserved behaviour:** old-generation ack rejected, ack before a replacement frame
rejected, duplicate ack not confirming twice, out-of-order ack unable to rewind,
cancelled/failed presentation not confirmable - all covered by the existing O3
regressions, which still pass.

**Remaining limits:** the worker threads and WebView upload leg are not executed by
these tests; the source-monitor attach/ack path is a separate command outside this
boundary. R0.1 is unchanged at SHA-256
`3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`.

## Release 0.3 R0-B5 cross-contract compatibility matrix (2026-12-21)

**Verdict: PARTIAL / BLOCKED.** The matrix below was executed against the frozen
R0.1 contract; two failures are real and are NOT resolved. Release 0 is not
complete and Release 1 is not cleared.

**Contract identity.** `RENDERING_RELEASE_0_CONTRACTS.md` (R0.1) SHA-256
recomputed this session:
`3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5` -
matches the frozen value. The code has no embedded contract version field, so
"match" means the governing document hash plus tests exercising the interfaces
it defines, not runtime negotiation.

### Boundary matrix

| Boundary | Evidence executed against this contract | State |
|---|---|---|
| Decoder → canonical frame | `ner-color` frame validators (`descriptor_validation_rejects_bad_layouts`, `time_base_rejects_zero_terms`, `limited_range_is_rejected_for_float_formats`, `sixteen_bit_precision_survives_conversion`); `ner-decoder` `transport_frame_becomes_canonical_rgba8`, `transport_conversion_rejects_bad_payload`, `canonical_descriptor_carries_propagated_source_colour`; still precision downgrade rejection. The full `ner-decoder` suite passed this round. | PASS (tested scope) |
| Canonical → render graph | GPU `fp16_media_uses_canonical_samples_without_rgba8_transport`, `fp16_unqualified_transition_and_effect_fail_before_any_pass` (both in the 74-test executor run); renderer `rendering_profile_tests`. | PASS (tested scope) |
| Graph → GPU executor | R0-B1 conformance matrix (§ above); `ner-gpu` full executor: **74 passed, 2 failed** (KI-30 load flakes, both pass with `--test-threads=1`); `ner-renderer --lib`: **473 passed**. | PASS with documented KI-30 flakes |
| Graph → CPU text raster | `ner-render-graph --test golden_fixtures`: **2 passed, 1 FAILED** (`golden_fixtures_lock_the_full_chain`). See F1. | **FAIL** |
| GPU executor → frame ring | Full shell lib suite with `OCTAVIUS_HW_DECODE=force-sw` completed: **1334 passed, 8 failed, 1 ignored**. `frame_stream`/ORPV tests are not among the 8; ORPV payload length/geometry was asserted in `rendering_identity_integration` in the prior recorded run. | PASS (tested scope, force-sw run) |
| Frame ring → monitor | `monitor_presentation`: **33 passed** this round, including the new domain-scoped backward-sequence test. | PASS (tested scope) |
| Monitor → presentation acknowledgement | `monitor_presentation` 33 passed; frontend `webgpu-preview-contract`: **13 passed**. Covers exact sequence/generation/revision, duplicate, out-of-order, stale, cancelled/failed ack. | PASS (tested scope) |
| Renderer → frame cache | `octavius-playback` `frame_cache`: **24 passed**; `octavius-preview-cache --lib`: **74 passed** (profile/projection/dependency hash); `bake_roundtrip`: **1 passed** (real ffmpeg/ffprobe, 1.13 s). Shell `state_cache_tests` ran in the completed force-sw suite and are not among its 8 failures. | PASS (tested scope) |
| Cache → playback/export | Playback/disk-bake legs above. The export runtime pipeline tests (`missing_media_source_blocks_export_with_its_name`, `verified_cross_dissolve_transition_exports`, `media_export_contains_the_source_picture_and_sound`, `cancelled_matte_export_leaves_no_partial_output`) exist but were NOT executed this round, and no test establishes that the preview artifact cache is an export input. | PARTIAL / export leg UNVERIFIED |
| Timeline → preview indicators | Frontend `native-preview-render-contract`, `native-preview-revision-contract`, `native-preview-scrub-contract`: **75 passed**. Native `PreviewStatusTable` carries `snapshot_revision` + `profile_hash` and `resolver` marks stale chunks; no end-to-end indicator-to-rendered-segment identity test was executed. | PARTIAL |

### Required compatibility scenarios

| Scenario | Evidence | State |
|---|---|---|
| Source-canonical cache hit survives a revision; rendered cache hit does not | `ner-decoder` media-identity/source-identity tests (source memo key excludes sequence/revision/profile) plus `frame_cache::revision_bump_clears_everything`. These are two suites, not one combined test. | PARTIAL |
| Profile change invalidates working/rendered data but not valid source-canonical data | `frame_cache::profile_change_clears_all_cached_artifacts_and_encodings` + `octavius-preview-cache` profile-hash tests. Note: `GStreamerVideoProvider::set_decode_config` clears its memo when the output geometry changes, so "profile change never touches source memo" is architecturally intended but not proven in one test. | PARTIAL |
| Seek creates a new domain and permits backward movement | `release_0_3_backward_sequence_is_legal_in_a_new_domain` (new), `seek_within_clip_keeps_asset_valid_but_request_invalid`, transport seek suites. | PASS (tested scope) |
| Delayed old-generation frame/ack cannot replace current | `release_0_3_out_of_order_ack_cannot_rewind_current_domain`, generation-replacement integration test, frontend late-ack test. | PASS (tested scope) |
| Incorrect payload size/format/stride/precision rejected | `ner-color` frame validator tests, decoder `transport_conversion_rejects_bad_payload`, `wrapper_rejects_silent_precision_downgrade_and_delivers_real_16bit`. | PASS (tested scope) |
| Multiple adjustments compose in order on CPU/RGBA8/FP16 | R0-B1 matrix: CPU double-invert, GPU 1/2/3 chains + frame isolation, `release_0_3_adjustment_layer_order_changes_noncommuting_output`. | PASS |
| Effects/transforms/masks/transitions/global grade order | R0-B1 matrix (§ above). | PASS |
| Cache identity changes invalidate artifacts and indicators | `octavius-preview-cache` 74 passed; `frame_cache` 24 passed; resolver stale-chunk test. Indicator end-to-end not covered (see boundary row). | PARTIAL |
| One media layer's failure does not fabricate output or poison unrelated layers | `ner-renderer`: `test_failed_optional_neighbour_leaves_the_primary_untouched`, `test_failed_primary_fetch_is_recorded_not_silent` (both in the 473-test run); GPU `test_shared_source_transition_attributes_each_miss_to_its_own_node`. | PASS (tested scope) |
| Shared interfaces match frozen contract versions/hashes | R0.1 hash verified above. | PASS (document hash; no code version field) |

### Unresolved failures

**F1 - CPU text golden drift (owner O2). FAIL.**
`cargo test -p ner-render-graph --test golden_fixtures golden_fixtures_lock_the_full_chain`
fails on 19 of 21 fixtures (hashes, alpha counts and bboxes). It is **not**
caused by this remediation: `golden_fixtures.rs` is unmodified (last locked
2026-11-15, `8f8e7d420`), `ner_evaluation` and the font assets are unmodified,
while the text rasterizer changed on 2026-12-18 (`8d8a24fd7` typeface cache /
letter spacing, `eb91d1c5b` rustybuzz shaping parity). The goldens are stale
relative to intentional text fixes. They were deliberately NOT re-locked: that
needs visual review and product approval, not a green-by-rewrite.

**F2 - Full shell lib suite crashes natively (owner O3/decoder policy). FAIL.**
Two runs (`cargo test -p octavius-tauri-shell --lib`, parallel and
`--test-threads=1`) ended with `0xC0000005` and no test summary. Windows
Application Error events for both runs name the faulting module
`igd12dxva64.dll` (Intel DXVA H.264). In the serial run the last started test
was `media_providers::tests::video_tests::a_video_provider_seeks_to_the_requested_time`;
run alone it **passes** (3.77 s), so the crash is order/load dependent, not
pinned to that test. The test process never applies the software-fallback
demotion policy (only the Tauri app startup does), so the Intel hardware
decoder remains selectable. This is the documented hardware-decoder crash
family, pre-existing, and not caused by this remediation; the exact triggering
sequence is not established. The fixed demotion list is necessary but not
sufficient while other processes can build GStreamer pipelines without it.

**F2 update (same session) - cause confirmed, override made effective.**
`gstreamer_init` now applies the operator override (`OCTAVIUS_HW_DECODE=force-sw`)
to the registry at init, so tests/workers/tools that never run the Tauri startup
policy also get the demotion. Proven deterministically by
`decoder_init_policy_test::force_sw_environment_is_honored_at_gstreamer_init`
(hardware factories rank NONE, `avdec_h264` retained). The full shell lib suite
then **completed** under `force-sw`: **1334 passed, 8 failed, 1 ignored, no
access violation**. The crash is therefore the hardware-decoder family and the
software override avoids it. The **default** (hardware-eligible) full suite still
crashes, so F2 stays open until the policy is enforced on every pipeline-owning
path or the driver issue is otherwise contained.

**Classification of the 8 failures in the force-sw run** (none caused by this
remediation's changes):

| Test | Evidence | State |
|---|---|---|
| `media_providers::...::a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` | Fails deterministically ALONE with and without force-sw (mean colour residual 17.539). The expected two-layer law `0.25A + 0.5B` and the actual compositor disagree; which is intended is a product decision for O2/O3. | OPEN (pre-existing) |
| `preview_pipeline::...::scene_fps_is_the_projects_scene_fps_not_the_transport_fps` | Root fps 0 now yields 30.0 from both readers; the test asserts they diverge. Expectation predates a projection change. | OPEN (pre-existing) |
| `browser_perception_tests::perception_parse_runs_in_background_and_measures` | 3.26 s parse under full-suite load; timing assertion. | FLAKY (load) |
| `decoder_instrumentation_tests::decoder_hooks_exist_at_the_real_sites` | `streaming/process.rs` now records `max_edge: stream_w.max(stream_h)`; the test still greps `max_edge: decode_config.max_edge`. Stale source-inspection, not a runtime defect. | OPEN (test update needed) |
| `worker_clock_tests::preview_diagnostics_explain_an_empty_native_timeline` | `Sequence::empty` sets `duration: 10_000.0` for documented TS cold-open parity; the test expects 0. | OPEN (product semantics) |
| `worker_clock_tests::transport_play_refuses_an_empty_timeline` | Same empty-sequence duration. | OPEN (product semantics) |
| `worker_clock_tests::transport_play_checked_refuses_empty_timeline_pra06fu11` | Same empty-sequence duration. | OPEN (product semantics) |
| `still_acquisition_tests::same_target_resupersession_delivers_instead_of_cancelling` | Passes ALONE in both default and force-sw modes; fails only in the full run. | FLAKY (concurrency) |

**F3 - Three unrelated shell test failures (pre-existing, open).**
`preview_pipeline::tests::scene_fps_is_the_projects_scene_fps_not_the_transport_fps`
(snapshot `state.fps` disagrees with `scene_fps(&project)` for one root fps),
`worker_clock_tests::transport_play_refuses_an_empty_timeline` and
`..._checked_refuses_empty_timeline_pra06fu11` (empty `AppState` reports
`content_upper_ms` 10000, expected 0). Files involved are untouched by this
remediation.

**KI-30.** `media_streaming::cold_start_*` flakes under parallel load; both pass
serially. Documented, unchanged.

### Runtime-only rows (UNVERIFIED by design)

WebView receipt and canvas upload, physical presentation/scanout, memory
behaviour under pressure, Windows error 1450, and a post-fix live GStreamer
trace. Deterministic tests do not prove these.

### Executed commands this round

| Command | Result |
|---|---|
| `cargo test -j 2 -p ner-decoder -p ner-render-graph` | decoder targets pass; render-graph golden_fixtures 1 failed (F1) |
| `cargo test -j 2 -p ner-color` | 65 passed |
| `cargo test -j 2 -p ner-gpu --test executor_test` | 74 passed, 2 KI-30 failed |
| `... media_streaming::cold_start -- --test-threads=1` | 2 passed |
| `cargo test -j 2 -p ner-renderer --lib` | 473 passed |
| `cargo test -j 2 -p octavius-playback frame_cache` | 24 passed |
| `cargo test -j 2 -p octavius-preview-cache --lib` | 74 passed |
| `cargo test -j 2 -p octavius-preview-cache --test bake_roundtrip` | 1 passed (ffmpeg bin on PATH; skips otherwise) |
| `cargo test -j 2 -p octavius-tauri-shell --lib monitor_presentation` | 33 passed |
| `cargo test -j 2 -p octavius-tauri-shell --lib` (parallel) | **CRASH** 0xC0000005, igd12dxva64.dll (F2) |
| same, `--test-threads=1` | **CRASH** 0xC0000005, igd12dxva64.dll (F2) |
| same, with `OCTAVIUS_HW_DECODE=force-sw` | **1334 passed, 8 failed, 1 ignored - no crash** (8 classified above) |
| `cargo test -j 2 -p ner-decoder --test decoder_init_policy_test` | 1 passed (force-sw demotes at init) |
| `node --import tsx --test` (webgpu-preview-contract) | 13 passed |
| `node --import tsx --test` (render/revision/scrub contracts) | 75 passed |
| `node --import tsx --test` (correctness/driver/drag/contract/mailbox) | 87 passed |

**Environment fix (not a gate).** `cargo test` / `cargo run` executables are now
launched through `tools/cargo-gst-runner.ps1` (wired as the Windows MSVC cargo
runner in `.cargo/config.toml`), which prepends the GStreamer runtime to PATH
before the process starts. This removes the `STATUS_DLL_NOT_FOUND (0xc0000135)`
failure seen whenever the inherited PATH lacked `gstreamer-runtime\bin`.
Verified with no GStreamer on the inherited PATH: a GStreamer-linked decoder
test and the shell `monitor_presentation` suite both passed. Direct launch of an
exe outside Cargo is unchanged and still needs the runtime on PATH.

**R0-B5 remains BLOCKED** on F1 and F2 (and the runtime-only rows). Release 0
stays PARTIAL; Release 1 stays NOT CLEARED. No commit, staging or cleanup was
performed; all pre-existing work is preserved.

## Decoder-policy enforcement (2026-12-21)

Correction specification §6 (Group 1A). Contract hash unchanged
`3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`.

- `decoder_policy::apply` now returns an observable `DecoderPolicyResult`
  (`demoted_factories`, `permitted_software_factories`) instead of `()`, so the
  complete classification is asserted by tests rather than re-derived.
- `gstreamer_init` applies the `OCTAVIUS_HW_DECODE=force-sw` override at the
  common initialization boundary (previously only Tauri startup read it).
  Marker-based policy still resolves in the app after init.
- New `decoder_pipeline_selection_test::force_sw_selects_a_software_decoder_in_a_real_pipeline`:
  builds the real `filesrc -> decodebin` pipeline from
  `verify/parity/media/clip.mp4`, prerolls it, and asserts (a) every registry
  H.264 decoder factory is either permitted software or demoted, classified
  independently from sink pad caps, and (b) the plugged decoders contain no
  `Hardware` klass and include a trusted software decoder. **1 passed**
  (0.57 s).
- `decoder_init_policy_test::force_sw_environment_is_honored_at_gstreamer_init`
  **1 passed**; `decoder_policy` unit tests **11 passed**.

Remaining in this workstream: the default hardware-eligible path still selects
hardware and can crash in `igd12dxva64.dll` (F2). That is the intended
"hardware eligible" state until the driver issue or a stronger default policy
is decided; it is not claimed fixed.

## OAMR Phase 3C.1B / 3E.1 / 3E.2 assignment registration (2026-12-23)

**Assignment: AW-20261223-01 - Production Adaptive Warmer Integration, Worker Lifecycle and Owned-Pool Shutdown Consolidation.**
Registered by AW-20261220-02 (Release 0.3 integration coordinator) under the
coordinator's documentation write scope. This is an OAMR preview-warming and
worker-lifecycle assignment; it is not a Release 1 launch and it does not
change the frozen R0.1 interface. R0.1 remains at SHA-256
`3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`.

| Field | Record |
|---|---|
| Implementing agent | SubQ Savant 1.4 (OpenCode) |
| Phase | OAMR Phase 3C.1B, Phase 3E.1 and Phase 3E.2; Phase 3E.3 and later excluded |
| Authorised write paths | Phase 3C.1B: `rust/engine/crates/octavius-playback/src/scene/warming.rs`; `rust/engine/crates/octavius-playback/src/scene/context.rs`; `apps/desktop/src-tauri/src/preview_pipeline/render.rs`; `apps/desktop/src-tauri/src/preview_loop/render.rs`; `apps/desktop/src-tauri/src/preview_loop/warmer_and_rebuilder.rs`. Phase 3E.1 adds: `apps/desktop/src-tauri/src/preview_loop.rs`; `apps/desktop/src-tauri/src/preview_loop/delivery.rs`; `apps/desktop/src-tauri/src/playback_clock.rs`; `apps/desktop/src-tauri/src/app.rs`; `apps/desktop/src-tauri/src/process_lifecycle.rs`. Phase 3E.2 adds: `apps/desktop/src-tauri/src/state/still_acquisition.rs`; `apps/desktop/src-tauri/src/state/render_scheduler.rs`; `apps/desktop/src-tauri/src/preview_render/service.rs`; `apps/desktop/src-tauri/src/preview_render/status.rs` (status-flusher JoinHandle exposure and bounded join only). |
| Existing authority consumed | `SnapshotCache.revision`; `AppState.preview_generation`; `WarmPolicy`/`WarmRequestQueue`; `ner_protocol::resource_pressure` |
| Ownership check | Disjoint from AW-20261220-01's twelve Release 0.3 presentation files. No EO08-owned frame-contract path. AW-20261219-03 retains no future write claim on `apps/desktop/src-tauri`. No Rust Store or history-authority path. The five Phase 3E.1 additions and three Phase 3E.2 additions have no other current owner in the register; `app.rs` is already in this assignment's scope. |
| Permitted scope | **3C.1B:** carry both snapshot and playback identities in warm requests; pass both from production producers; invalidate queued work on seek and snapshot change; validate both identities before provider lookup and preparation; prevent obsolete in-flight work from publishing into a newer generation; apply existing resource-pressure admission; connect the adaptive policy to the production warmer; add bounded queue/preparation diagnostics; preserve normal decode and rendering when warming is unavailable. **3E.1:** register the five existing preview workers with the existing `WorkerSupervisor`; propagate its cancellation token; wake workers blocked on `PreviewWaker` or ring condition variables; reject registration after admission closes; join within a bounded timeout and report surviving labels; preserve thread names, single-worker semantics and generation fencing. **3E.2:** add explicit bounded shutdown/join paths to the existing `StillExecutor`, `RenderScheduler` and `PreviewRenderService`; expose the existing status-flusher `JoinHandle` through `StatusBroadcaster` and join it; invoke them from the one application shutdown sequence; report survivors; keep their internal scheduling semantics otherwise unchanged. |
| Prohibited | AW-20261220-01-owned files; EO08 frame contracts; `FrameProvider` contract changes; Store/history authority changes; a second scheduler, worker manager, resource manager or generation authority; Phase 3E.3 or later; shared preview epoch/type consolidation; redesign of StillExecutor/RenderScheduler/PreviewRenderService internals beyond shutdown/join; Git staging, commits, pushes, resets, cleans, stashes or branch switching. Preserve all existing working-tree changes. |
| Dependencies | 3C.1A accepted with limitations; 3D accepted with limitations; 3E.0 accepted; 3E.1 accepted with limitations; the existing uncommitted changes in the authorised files; the AW-20261223-01 register entry. |
| Acceptance | **3C.1B:** requests identify the originating snapshot and playback generation; seeks and snapshot publication invalidate obsolete queued requests; both identities are revalidated before lookup and preparation; stale in-flight output is rejected or the non-cancellable limitation is documented honestly; Normal/Elevated/Critical admission follows the existing policy; Critical warming is optional and normal frame evaluation is unaffected; diagnostics are bounded. **3E.1:** all five production preview workers are registered with `WorkerSupervisor`; all receive and observe its cancellation; blocked workers wake on shutdown; registration after admission closes is rejected; shutdown joins within a bounded timeout and reports survivors by label; existing thread names, single-worker semantics, generation fencing and preview correctness are unchanged. **3E.2:** `StillExecutor`, `RenderScheduler` and `PreviewRenderService` each expose an explicit shutdown that signals and joins their existing workers with a bounded timeout; survivors are reported; the application shutdown sequence invokes all three; no worker can access destroyed resources after a successful join; a timeout does not continue normal teardown. |
| Required tests | **3C.1B:** generation, policy/pressure and worker tests recorded in the prior registration. **3E.1:** each of the five workers exits after shutdown; a worker blocked on a wake or condition variable wakes and exits; registration after shutdown begins is rejected; the supervisor reports workers exceeding the timeout; existing preview ring and delivery regressions pass; no worker accesses destroyed resources after shutdown. **3E.2:** StillExecutor join; RenderScheduler join and pending/active cancellation; PreviewRenderService bake/reader/flusher join; repeated shutdown idempotence; survivor reporting; shutdown timeout does not proceed to normal teardown. |
| Status | **ACTIVE (2026-12-23)** - Phase 3C.1B accepted with limitations; Phase 3E.1 accepted with limitations after final verification; Phase 3E.2 registered after the register entry was updated. No Phase 3E.2 source implementation had begun at registration time. |
| Evidence | Release 0.3 coordination directives 2026-12-23; Phase 3E.0 investigation accepted; Phase 3E.1 final lifecycle verification accepted; Phase 3E.2 closure accepted; the matching `ACTIVE_WORK_REGISTER.md` entry. No Phase 4.1 implementation or test evidence yet. |

## OAMR Phase 4.1 registration (2026-12-23)

**Assignment: AW-20261223-01 - Persistent decoder sessions and adaptive concurrency.**
Phase 3E.2 is accepted with limitations and closed. Phase 4.1 is registered as the next increment.

| Field | Record |
|---|---|
| Implementing agent | SubQ Savant 1.4 (OpenCode) |
| Non-overlapping write paths verified | `rust/export/crates/decoder/src/streaming/windows.rs`; `streaming/tail.rs`; `streaming/lag.rs`; `decoder_policy.rs`; `ffmpeg/capabilities.rs`; `ffmpeg/diagnostics.rs`; `apps/desktop/src-tauri/src/media_providers/cache.rs`; `rust/export/crates/protocol/src/resource_pressure.rs`; existing AW-20261223-01 paths `preview_loop/render.rs`, `preview_loop/warmer_and_rebuilder.rs` and `scene/warming.rs` for integration only. |
| Protected paths requiring EO08 approval | `decoder/src/ffmpeg.rs`; `decoder/src/streaming/{types,provider,process}.rs`; `decoder/src/gstreamer_provider.rs`; `decoder/src/video_provider.rs`; `decoder/src/prefetch.rs`. **Approved 2026-12-23 by explicit human/coordinator directive for Phase 4.1 session/concurrency/lifecycle work only.** Canonical contracts remain protected: `decoder/src/frame.rs`, the `FrameProvider` trait surface in `decoder/src/types.rs`, and all `color` crate paths. |
| Preserved | `FrameProvider` contract; GStreamer/FFmpeg responsibilities; canonical high-bit-depth paths; rendering/export semantics; offline-first operation; Windows compatibility. |
| Acceptance | No unnecessary decoder respawn during normal forward playback; bounded decoder concurrency under pressure; reliable seek/cancellation; correct frame ordering/timestamps; no orphan decoder processes; no silent SW/HW fallback claims; no high-bit-depth regression; measured qualification where feasible. |
| Status | **ACTIVE (2026-12-23)** - full Phase 4.1 scope authorised: non-overlapping paths plus the listed EO08 session files (approval above). Canonical contract files remain protected. |
| Evidence | This registration and the matching `ACTIVE_WORK_REGISTER.md` entry. No implementation evidence yet. |

## OAMR Phase 4.2 registration (2026-12-23)

**Assignment: AW-20261223-01 - Decoder process containment and streaming qualification.**
Phase 4.1 is accepted with limitations and closed. Phase 4.2 is registered as the next increment.

| Field | Record |
|---|---|
| Implementing agent | SubQ Savant 1.4 (OpenCode) |
| Non-overlapping write paths verified | `apps/desktop/src-tauri/src/app.rs` (containment-hook registration call only); `apps/desktop/src-tauri/src/process_lifecycle.rs` (existing mechanism, reused unfactored); control-doc rows in this entry and `ACTIVE_WORK_REGISTER.md`. |
| Protected paths requiring EO08 approval | `decoder/src/streaming/{types,process}.rs`; `decoder/src/streaming/tests.rs`; `decoder/src/gstreamer_provider.rs`. **Approved 2026-12-23 by explicit human/coordinator directive for Phase 4.2 containment/admission/codec-cap work only** (same files already approved for Phase 4.1 session work). Canonical contracts remain protected: `decoder/src/frame.rs`, the `FrameProvider` trait surface in `decoder/src/types.rs`, and all `color` crate paths. |
| Preserved | `FrameProvider` contract; GStreamer/FFmpeg responsibilities; canonical high-bit-depth paths; existing `resource_pressure` authority (no new scheduler or resource manager); preview warming behaviour; offline-first operation; Windows compatibility. |
| Acceptance | Streaming children assigned to kill-on-job-close containment where the host registers it; graceful shutdown/reaping/thread joins preserved; aggregate live-window ceiling enforced at actual spawn/build admission across providers and shrinking under pressure; codec-aware GStreamer cap from existing probe information; integrated regression coverage for termination, cancellation, seeking, recovery, ordering/timestamps and high-bit-depth paths; measured qualification only where feasible. |
| Status | **ACTIVE (2026-12-23)** - Phase 4.2 scope authorised on the paths above. Canonical contract files remain protected. |
| Evidence | This registration, the matching `ACTIVE_WORK_REGISTER.md` entry, and the explicit Phase 4.2 directive on 2026-12-23. No implementation evidence yet. |

## OAMR Phase 5 registration (2026-12-23)

**Assignment: AW-20261223-01 - GPU execution: submission batching, pool consolidation and uniform ring.**
Phase 4.2 is accepted with limitations and closed. Phase 5 is registered as the next increment.

| Field | Record |
|---|---|
| Implementing agent | SubQ Savant 1.4 (OpenCode) |
| Non-overlapping write paths verified | `rust/export/crates/gpu/src/executor/{core,passes,fp16,types,transform,transitions}.rs`; `rust/export/crates/gpu/src/executor/effects/mod.rs`; Phase 5.1 adds `rust/export/crates/gpu/src/executor/composite.rs` (uniform sites only); Phase 6 adds `rust/export/crates/muxer/src/lib.rs`; `rust/export/crates/encoder/src/lib.rs` (exact-length admission only, EO08-listed); `rust/export/crates/runtime/src/{pipeline,validate,bake_job,job}.rs`; Phase 6.1 adds `rust/export/crates/audio/src/lib.rs`; Phase 7 adds `apps/desktop/src-tauri/src/resource_governor.rs`; `rust/export/crates/decoder/src/video_provider.rs` (EO08-listed, thread-default policy only); `rust/export/crates/gpu/src/executor/tests.rs`; `matte_tests.rs` (tests only if needed); control-doc rows. Wave 2A is DONE, Wave 2B implementation-complete, AW-20261219-03 superseded for future writes: no other active owner of these files. AW-20261220-01's twelve presentation files are untouched. |
| Protected paths requiring EO08 approval | `gpu/src/{lib,canonical,canonical_tests,parity_probe}.rs`; `gpu/src/shaders/**`. **Not approved and not touched by Phase 5.** Phase 5 proceeds by explicit directive on 2026-12-23 on the executor paths above only. Canonical contracts remain protected: `decoder/src/frame.rs`, the `FrameProvider` trait surface in `decoder/src/types.rs`, and all `color` crate paths. |
| Preserved | Existing executor/renderer composition semantics and effect ordering; canonical pixel formats and high-bit-depth paths; alpha/mask/transition/colour correctness; preview/export parity; explicit CPU fallback; existing `resource_pressure` authority (no new GPU manager, scheduler or render-graph authority). |
| Acceptance | Batched submission with flush-before-readback and unchanged pass ordering/results; shared texture-pool admission under existing pressure accounting with strong-count in-flight guard preserved; bounded aligned uniform ring with dedicated-buffer fallback for oversize; no silent quality/format/fallback change; GPU + pixel-parity tests green; runtime submission counts only when measured. |
| Status | **ACTIVE (2026-12-23)** - Phase 5 scope authorised on the paths above. |
| Evidence | This registration, the matching `ACTIVE_WORK_REGISTER.md` entry, and the explicit Phase 5 directive on 2026-12-23. No implementation evidence yet.

## OAMR Phase 6 registration (2026-12-23)

**Assignment: AW-20261223-01 - Bounded, deterministic export pipeline.**
Phase 5/5.1 are accepted with limitations and closed. Phase 6 is registered as the next increment.

| Field | Record |
|---|---|
| Implementing agent | SubQ Savant 1.4 (OpenCode) |
| Non-overlapping write paths verified | `rust/export/crates/muxer/src/lib.rs`; `rust/export/crates/encoder/src/lib.rs` (exact-length admission only); `rust/export/crates/runtime/src/{pipeline,validate,bake_job}.rs`; control-doc rows. Existing authorities extended only: runtime export job, muxer StreamHandle pattern, validate temp/promote, audio windowed streaming (verified bounded, unchanged). |
| Protected paths | EO08 canonical contracts (`decoder/src/frame.rs`, `FrameProvider` surface in `decoder/src/types.rs`, all `color` paths, `gpu/src/{lib,canonical,canonical_tests,parity_probe}.rs`, `shaders/**`) remain protected and unchanged. `encoder/src/lib.rs` is EO08-listed in the register and is approved for Phase 6 by explicit directive on 2026-12-23, limited to exact-length frame admission. AW-20261220-01 files untouched. |
| Preserved | Store/canonical composition authorities; rational timebases and VFR semantics; codec/profile settings; bit depth/colour metadata; A/V sync; fail-closed transitions; temp→validate→promote destination integrity. |
| Acceptance | Container and picture-sequence export memory bounded independent of duration (no whole-timeline frame Vec); streamed bake; exact-length admission at encoder/muxer boundaries; sequence completion by exact file count with cleanup on failure; previous valid destination preserved on every failure; 1440-wide geometry pinned by a real export test; four-hour qualification status reported honestly (no stress run below RAM threshold). |
| Status | **ACTIVE (2026-12-23)** - Phase 6 scope authorised on the paths above. |
| Evidence | This registration, the matching `ACTIVE_WORK_REGISTER.md` entry, and the explicit Phase 6 directive on 2026-12-23. No implementation evidence yet. |
