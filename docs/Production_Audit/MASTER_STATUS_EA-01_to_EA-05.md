# Master Status Record — EA-01 through EA-05 (Production Audit Remediations)

| Field | Value |
|---|---|
| Consolidated | 2026-12-11 (session of 2026-12-11, IST) |
| Source findings | `Audit_01.md` (EA-01, EA-02, EA-03), EA-04/EA-05 confirmed in follow-up briefs |
| Overall status | **5/5 source-fixed. Implementation tasks CLOSED. None runtime-qualified.** |
| Working tree | All changes uncommitted (no commit made during this session) |

> **This record separates implementation completion from runtime qualification.**
> "Source-fixed" means the confirmed defect was corrected at the layer that
> owned it and focused tests were added. It does **not** mean the Editing
> Workspace is production-verified: no live export, timeline drag, keyframe
> edit, fractional-rate playback/export, or preview/export parity run has
> been performed against the native shell.

## Status table

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| EA-01 | Queued export renders live project at claim time | **Fixed** (+ PRG-02 divisor correction, see below) | **Executed 3/3** (PRG-02, after GStreamer PATH restore; first execution exposed the 1000× window defect, fixed in `export.rs`) | **No** (export completion unverified) |
| EA-02 / F-02 | Fractional FPS rounded to integer through export pipeline | **Fixed** (+ PRG-02 divisor correction, see below) | Protocol 54/54 lib + 2 EA-02; muxer EA-02 2/2; runtime frame-time EA-02 pass; audio range pass; TS contracts 21/21; **window test executed 1/1** (PRG-02, after fix) | **No** |
| EA-03 | Rejected native dispatch leaves optimistic UI state | **Fixed** | Facade contract **31/31** incl. 4 new; `tsc --noEmit` clean | **No** |
| EA-04 | Timeline drag mirror ignores `false`/`null`, commits partial batch | **Fixed** | Drag-session contract **7/7** incl. 5 new behavioral; `tsc` clean | **No** |
| EA-05 | Per-key keyframe mirror ignores `false`/`null`, reject only logs | **Fixed** | EA-05 **6/6**; regression (K1a + editing + undo) **19/19**; `tsc` clean | **No** |

## Per-item summary

### EA-01 — Queued export project-state inconsistency
- **Root cause:** worker cloned the live project at claim time; range/marks and
  matte provider derived from that live clone, diverging from the
  submission-time TS snapshot range and staged mattes.
- **Fix:** project frozen at submission (`freeze_submission_project`);
  `ExportRequest.submitted_project` (non-optional); claim via
  `claim_next_export` with no live fallback; window resolved from the frozen
  snapshot (`resolve_export_window`).
- **Detail:** `EA-01_2026-12-11_0530_Queued-Export-Snapshot/EA-01_PROGRESS_REPORT.md`
- **Residual:** TS staging vs Rust submission snapshot still depends on
  existing bridge synchronisation at submission instant (separate concern,
  not the queued-worker race). Shell tests compiled-not-executed at
  acceptance; **executed 3/3 in PRG-02** after the window-divisor
  correction below (export completion still runtime-unverified).

### EA-02 / F-02 — Fractional FPS precision
- **Root cause:** 15 conversion points rounded rational rates to integers
  (TS adapters → Tauri `u32` → protocol `fps: u32` → pipeline clocks → muxer
  ffmpeg args → native encoder pair re-derived from rounded int).
- **Fix:** exact `(fps_num, fps_den)` authoritative end-to-end; preset-exact
  `rational_from_f64` at legacy float boundaries; i128 frame-time and
  integer audio-sample math; ffmpeg receives `24000/1001` (plain int when
  whole); integer projects `(n,1)` unchanged.
- **Detail:** `EA-02_2026-12-11_0555_Fractional-FPS/EA-02_PROGRESS_REPORT.md`
- **Residual:** separate playback export chain (`octavius-playback/src/export_chain.rs`,
  integer `fps: u32`) not migrated; evaluator-internal float FPS (derived
  exact ratio; `effect_eval/context.rs` still rounds internally) is not
  authoritative for timestamps; `config.frame_rate: f64` remains on the wire
  (converted preset-exact at boundary).

### EA-03 — Failed native dispatch leaves optimistic state (facade)
- **Root cause:** `.catch` on the native leg only reported + returned `null`;
  the `false`-path reconciliation was never invoked on rejection (single and
  both batch catches).
- **Fix:** rejected legs follow the existing decline reconciliation
  (render-affecting gate preserved; at-most-once by promise exclusivity).
- **Detail:** `EA-03_2026-12-11_0607_Failed-Native-Dispatch/EA-03_PROGRESS_REPORT.md`
- **Residual:** reconciliation is best-effort (failed rehydrate can leave the
  mirror stale, loudly); resolved-`null` bridge race documented, not
  demonstrated as a defect.

### EA-04 — Timeline drag mirror recovery
- **Root cause:** `mirrorGestureToNative` ignored dispatch results; `false`/
  `null` still reached `batchEnd()`, committing partial batches; recovery ran
  only on throw. (Note: module is at `timeline/timeline-drag-session.ts`.)
- **Fix:** every result inspected; `!== true` throws into the existing
  cancel-with-restore + hydrate recovery (once); `batchEnd` reachable only
  when all dispatches applied. Drag session owns its envelope; facade untouched.
- **Detail:** `EA-04_2026-12-11_0615_Timeline-Drag-Recovery/EA-04_PROGRESS_REPORT.md`
- **Residual:** `batchEnd()` resolved-`null` bridge-loss ambiguity (success
  value equals failure value; window bounded to that single gap).

### EA-05 — Keyframe dispatch recovery
- **Root cause:** `mirrorKeyframeOp` (per-key native legs) only logged
  rejections; `false`/`null` ignored — optimistic singleton track survived
  failed native updates. (Module: `store/use-keyframe-store.ts`.)
- **Fix:** previous-track rollback guarded by object identity (rapid-edit
  safe: stale failures cannot overwrite newer edits; chained failures unwind
  in order); in-shell `null` treated as failure, off-shell `null` remains
  web local-only.
- **Detail:** `EA-05_2026-12-11_0622_Keyframe-Dispatch-Recovery/EA-05_PROGRESS_REPORT.md`
- **Residual:** whole-track keyframe ops still reconcile via facade-level
  hydrate (EA-03 mechanism), not per-key rollback — pre-existing, correct,
  heavier. Gesture-batch native begin/end failures remain documented
  bookkeeping-only swallowing (per-op legs inside gestures are checked).

## Cross-cutting residuals (preserved, not reopened)

1. **Runtime qualification outstanding for all five.** No live-shell export,
   drag, keyframe edit, fractional-rate, or parity run. (PRG-02 correction:
   GStreamer 1.28.9 was present at the configured SDK path all along —
   invocation-local `PATH` restored execution; EA-01 shell tests now
   executed 3/3. Their first execution exposed a genuine defect in the
   EA-01/EA-02 window math — µs divisor 1000 instead of 1_000_000,
   1000×-inflated frame indices into `snapshot.start/end/total_frames` —
   **fixed in `export.rs` under PRG-02** and retested green. Export
   *completion* remains runtime-unverified; see PRG-02 addendum.)
2. **EA-01 bridge-sync boundary** (submission instant TS↔Rust consistency),
   **EA-02 playback chain + evaluator float FPS**, **EA-03 best-effort
   rehydrate**, **EA-04 `batchEnd` ambiguity**, **EA-05 whole-track hydrate**
   — each documented in its item report (§5/§7) as a separate concern.
3. **Environment decay:** `%TEMP%\octavius-tools` (libclang + GStreamer) no
   longer exists; shell compilation currently needs the Python-clang
   `LIBCLANG_PATH` workaround. Restore tools or reinstall runtimes before
   any runtime-qualification campaign.
4. `export.rs` exceeds the 400-line guideline (pre-existing ~857 lines
   before EA-01/EA-02 additions); recorded in EA-01/EA-02 reports.

## Evidence index

| Item | Report | Key evidence |
|---|---|---|
| EA-01 | `EA-01_2026-12-11_0530_Queued-Export-Snapshot/` | `cargo check` exit 0; 3 tests compiled-not-executed |
| EA-02 | `EA-02_2026-12-11_0555_Fractional-FPS/` | protocol 54/54, muxer 2/2, runtime+audio pass, TS 21/21 |
| EA-03 | `EA-03_2026-12-11_0607_Failed-Native-Dispatch/` | facade 31/31, tsc clean |
| EA-04 | `EA-04_2026-12-11_0615_Timeline-Drag-Recovery/` | drag contract 7/7, tsc clean |
| EA-05 | `EA-05_2026-12-11_0622_Keyframe-Dispatch-Recovery/` | EA-05 6/6, regression 19/19, tsc clean |

## Recommended next steps (not started)

1. Commit the five remediations + this audit folder when authorized
   (currently uncommitted working tree).
2. Restore GStreamer/libclang tooling, then execute EA-01 shell tests
   (`cargo test -p octavius-tauri-shell ea01`) — smallest blocked item.
3. Runtime qualification pass, in order: queued export while editing (EA-01),
   fractional-rate export frame inspection (EA-02), live drag/keyframe
   failure injection (EA-03/04/05), preview/export parity.
4. Decide separately on recorded residuals (playback export chain rational
   migration; EA-03 null-bridge race; EA-04 `batchEnd` ambiguity) — each is
   its own scoped item, none reopen the five fixes above.

**EA-01 through EA-05 are closed as implementation tasks: source-fixed, with
verification evidence and runtime-qualification status preserved per item.**

---

## Addendum — F-01 (2026-12-11 06:32 IST)

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| F-01 | Split/trim use timeline deltas as source deltas (speed/reverse clips) | **Fixed** | Rust F-01 10/10 + full `octavius-core` 300/300; TS F-01 10/10 + regression 31/31; `tsc` clean | **No** |

- **Root cause:** split (both reducers), trim-gesture handler, and
  `computeTrimEdge` (both) copied display deltas 1:1 into source trim and
  used source-window length as display duration.
- **Fix:** inverse of evaluation's `resolve_source_time` everywhere —
  boundary `trim.from + Δ·r` (forward) / `trim.to − Δ·r` (reversed),
  rate-scaled min window, display = srcWindow/rate, per-partner linked
  conversion. 1× forward behaviour byte-identical (all prior tests pass).
- **Detail:** `F-01_2026-12-11_0632_Split-Trim-Source-Time/F-01_PROGRESS_REPORT.md`
- **Residuals:** keyframed-speed (`timeRemap` track) split/trim still
  static-rate only (needs curve integration — separate item); AI `trim_clip`
  linked-sync shifts display only (outside F-01 locations, recorded).
- **Status:** source-fixed · unit-tested (executed) · **not runtime-qualified.**
  F-01 closed as implementation task, same terms as EA-01…EA-05 above.

---

## Addendum — F-04 (2026-12-11 06:39 IST)

| ID | Finding | Source status | Focused verification | Release qualification |
|---|---|---|---|---|
| F-04 | Release packaging silently incomplete (FFmpeg warning-only; MSI skipped without WiX) | **Fixed** | Pester **15/15** incl. subprocess preflight exit≠0; no production build run | **No** |

- **Root cause:** missing ffmpeg/ffprobe only warned (ZIP shipped without
  them); MSI step skipped silently when WiX/tools absent, exit 0.
- **Fix:** fail-fast preflight before Cargo (mandatory ffmpeg/ffprobe;
  WiX required unless explicit `-SkipMsi` ZIP-only mode); unconditional
  staging; post-packaging ZIP-entry + artifact validation; exact artifact
  path/size reporting; naming unchanged.
- **Detail:** `F-04_2026-12-11_0639_Release-Packaging-Integrity/F-04_PROGRESS_REPORT.md`
- **Residuals:** FFmpeg still PATH-discovered (unpinned version);
  MSI compile untested end-to-end (no WiX on this machine).
- **Status:** source-fixed · unit-tested · **not release-qualified.**

---

## Addendum — F-07 (2026-12-11 14:40 IST)

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| F-07 | CPU Levels ≠ GPU Levels for negative normalized values (NaN → 0) | **Fixed** | `ner-effects` levels tests **6/6**, full crate **23/23**; GPU parity **mathematically compared** (shader restated as reference), not executed on GPU | **No** |

- **Root cause:** CPU `apply_levels` applied fractional `powf` to a possibly
  negative normalized base (NaN → 0); GPU shader clamps base at 0 first.
- **Fix:** `max(base, 0.0)` before pow ×3 channels — GPU contract verbatim;
  below-black now lands on output-black in both paths. Alpha untouched.
- **Detail:** `F-07_2026-12-11_1440_Levels-CPU-GPU-Parity/F-07_PROGRESS_REPORT.md`
- **Residuals:** out-of-contract param divergence (CPU clamps params, GPU
  doesn't; shared ranges make this unreachable in-contract); inverted-levels
  and f32-vs-WGSL last-ULP corners covered by reference only, not device runs.
- **Status:** source-fixed · unit-tested · **GPU parity compared, not executed;
  not runtime-qualified.**

---

## Addendum — F-09 (2026-12-11 14:46 IST)

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| F-09 | No user-facing relink for moved/missing media | **Fixed** (finding refined: adoption machinery existed; recovery workflow absent) | F-09 tests **7/7** + existing reconciliation suites **21/21**; `tsc` clean | **No** |

- **Root cause:** boot adoption handled outside-project rows, but a file
  moved after import had no recovery path — no missing-media surfacing
  (probe primitive existed unused for this), no relink action in the panel.
- **Fix:** `findMissingUploads` + `relinkUploadMedia` in
  `media-reconciliation.ts` (probe→import gates before any dispatch;
  identity-preserving row/registry/clip re-point via existing facade
  commands) + panel Missing badge and Relink… menu (native picker, toasts).
- **Detail:** `F-09_2026-12-11_1446_Media-Relinking/F-09_PROGRESS_REPORT.md`
- **Residuals:** directory relink deliberately not implemented (no filename
  guessing); mid-sequence native-failure retry semantics documented;
  missing detection is probe-on-change, not FS watching.
- **Status:** source-fixed · unit-tested · **not runtime-qualified** (no
  live-shell relink run).

---

## Addendum — F-08 (2026-12-11 15:29 IST)

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| F-08 | Preview/export divergence | **One mismatch fixed** (fast-path background compositing); rest inventoried, no other mismatch demonstrated | `octavius-playback` fast_path tests **21/21 EXECUTED** incl. new F-08 test; full-lib failures in audio/GPU tests verified pre-existing (stash A/B) | **No** (no rendered preview/export pair compared) |

- **Inventory:** evaluation + rasterization shared (same EvaluationEngine +
  RenderPipeline both paths); effect coverage GPU⊇CPU−6 with explicit
  per-frame CPU routing for the 6; transitions loud-fail on CPU-only export;
  mattes/captions shared; audio separate implementations (not established);
  alias kernels separate (not established); fractional FPS shared (EA-02).
- **Fixed mismatch:** preview fast path presented raw texels ignoring scene
  background — alpha sources on non-black backgrounds diverged from
  scrub/export. Gate: fast plan refused unless background is opaque black.
- **Detail:** `F-08_2026-12-11_1529_Preview-Export-Parity/F-08_PROGRESS_REPORT.md`
- **Residuals (separate follow-ups if pursued):** alias-kernel equivalence,
  audio graph-vs-mixer equivalence — both need runtime evidence.
- **Status:** source-fixed (one mismatch) · unit-tested (executed) ·
  **general parity NOT established; not runtime-qualified.**

---

## Addendum — F-08-Audio (2026-12-11 15:36 IST)

Scoped follow-up to F-08: preview audio graph vs offline export mixer.

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| F-08-Audio | Export ignores static clip pan (`details.pan`) that preview applies | **Fixed** | `export_applies_clip_pan_like_preview_f08` pass (executed); `ner-audio` full lib **114/114** | **No** (no live preview/export audio comparison) |

- **Root cause:** preview applies `apply_pan` after volume in both its
  render routes and documents "export reads it" — but neither export render
  path (`render_audio`, streaming `ClipVoice`) ever called it. Panned clips
  exported dead-center, silently.
- **Fix:** export applies `details.pan` after volume / before fades in both
  paths (shared constant-power helper; center = no-op).
- **Detail:** `F-08-Audio_2026-12-11_1536_Audio-Graph-Mixer-Parity/F-08-AUDIO_PROGRESS_REPORT.md`
- **Residuals:** keyframed pan lanes don't exist in the contract (static
  only, both paths); live slew transients vs static export by design;
  alias-effect kernel equivalence still open as its own investigation.
- **Status:** source-fixed · unit-tested · **not runtime-qualified.**
  Audio parity beyond this defect remains not established.

---

## Addendum — F-08-Alias (2026-12-11 15:45 IST)

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| F-08-Alias | GPU generic shader renders 16 plain alias effects as identity (donor params never reach the fx_* pack) while CPU donor kernels render them fully | **Fixed** (rerouted: pinned CPU-only, per-frame CPU routing in both paths) | Preflight 60/60, protocol 54/54, ner-gpu lib 17/17 (**actual GPU adapter execution**), pinning test 1/1; 2 media_streaming flakes pass individually | **No** (no rendered preview/export pair compared) |

- **Root cause:** `from_browser` fills donor fields (`echo_*`, `long_*`, …)
  for plain kinds; GPU generic packing reads only `fx_*` defaults
  (identity) — systematic no-op on GPU for all 16.
- **Fix:** plain aliases removed from GPU shader coverage/packing/registry
  and pinned in `GPU_UNSUPPORTED_EFFECTS`; preview and export both route
  those frames to the CPU donor kernels (existing hybrid mechanism).
- **Detail:** `F-08-Alias_2026-12-11_1545_Alias-Effect-Equivalence/F-08-ALIAS_PROGRESS_REPORT.md`
- **Residuals:** fi-echo-glow/fi-long-shadow GPU-generic vs CPU-donor
  equivalence unproven; fi-* box-vs-gaussian blur approximation unmeasured;
  alias frames now CPU-routed (perf cost accepted, unmeasured).
- **Status:** source-fixed · unit-tested (incl. GPU execution) ·
  **not runtime-qualified; general parity still not established.**

---

## Addendum — F-03 (2026-12-11 15:02 IST)

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| F-03 | Preview unresponsive under continuous editing (partial remediation pre-existing) | **Fixed** (one confirmed residual defect; rest of existing implementation verified correct) | 2 new tests **compiled, execution blocked** (GStreamer DLLs, `STATUS_DLL_NOT_FOUND`); no retry per instruction | **No** (no runtime measurements taken) |

- **Phase-1 verdict:** settle coalescing, single-flight builds, stale-while-
  revalidate serving, revision-based staleness, and bounded queues were
  already correct; render thread never blocks warm.
- **Confirmed defect:** `publish_if_current` discarded any build overlapped
  by an invalidation — under continuous edits every build discarded ⇒
  publication starved for the whole gesture.
- **Fix:** clone-consistent revision stamp (read immediately before the
  store-locked clone; stamp ≤ content) + `publish_monotonic` (never
  older-over-newer; overlapped builds publish honestly-stale).
- **Detail:** `F-03_2026-12-11_1502_Continuous-Editing-Preview/F-03_PROGRESS_REPORT.md`
- **Residuals:** preview may lag one build duration during gestures
  (by design); stamp may lag content by the apply→invalidate gap (safe
  direction); all runtime responsiveness measurements outstanding.
- **Status:** source-fixed · tests compiled-not-executed · **not
  runtime-qualified, no runtime measurements.**

---

## Addendum — F-10 (2026-12-11 15:53 IST)

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| F-10 | JS preview canvas uploads every channel frame + 2 IPC/frame, no coalescing mailbox (Rust producer bound already existed) | **Fixed** (one-frame latest-wins mailbox; upload+ack only for presented frames; fetched retained per-received — distinct semantics, not merged) | Mailbox tests 9/9 + contract/identity/diagnostics 31/31 executed; `tsc --noEmit` clean | **No** (no live-shell playback/presentation run) |

- **Root cause:** producer-side coalescing + in-flight bound existed
  (ring newest-wins, 64 MiB soft), but the JS consumer uploaded every
  admitted queued frame synchronously.
- **Fix:** `preview-frame-mailbox.ts` (new) + canvas wiring; admission gate
  re-checked at delivery; teardown clears pending; renderer-identity fence.
- **Detail:** `F-10_2026-12-11_1553_Preview-Frame-Delivery/F-10_PROGRESS_REPORT.md`
- **Residuals:** ≤1-vsync presentation deferral (unmeasured); hidden-window
  rAF stall presents on visibility return; sidecar evictions rise honestly
  under overload; no live-shell scrub/resize/teardown verification.
- **Status:** source-fixed · unit-tested (executed) ·
  **not runtime-qualified · not release-qualified.**

---

## Addendum — F-11 (2026-12-11 16:13 IST)

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| F-11 | Speculative prime rendering implemented but disabled (`SPECULATIVE_PRIME_ENABLED=false`); governor cannot resolve decode-bound scenes | **Unchanged — left disabled, no source change justified** (decode warming is enabled+bounded; governor's decode exclusion is by design) | Shell scheduler/governor tests **compiled only** (GStreamer `STATUS_DLL_NOT_FOUND`); octavius-playback cache/warm tests **executed** 19/19 + warm-queue 3/3 (1 unrelated pre-existing GPU-policy fail) | **No** (no runtime capture on current source; bottleneck unverified) |

- **Blockers to activation (source-proven):** (1) prime block discards
  fetch-failure/underrun completeness signals and can cache incomplete
  frames the live path rejects; (2) prime runs synchronously on the render
  thread with unbounded duration — can delay the next required frame;
  (3) plan excludes starved/>half-window iterations, i.e. exactly
  decode-bound cases, so enabling cannot cure decode-bound stalls.
- **Safe aspects:** cache-insert-only (never publishes), atomic era-guarded
  insert, generation-token cancellation on seek/pause/stop/edit, 1-prime
  bound, byte-budgeted cache, bounded non-consuming decode warmer.
- **Detail:** `F-11_2026-12-11_1613_Speculative-Preview-Priming/F-11_PROGRESS_REPORT.md`
- **Status:** investigation complete · **priming remains disabled** ·
  no source change · not runtime/release-qualified.

---

## Addendum — Preroll Lost-Wakeup (2026-12-11 16:19 IST)

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| Preroll | Armed play never promotes: clock parks on already-bumped waker generation (historical ~6/17, 2026-12-01 baseline session — not a current rate) | **Already fixed in HEAD, revalidated — no source change made** (snapshot-first ordering `playback_clock.rs:285`, slot-write→notify arm ordering, identity-checked retarget/promote; every park site audited, no remaining window found) | Boundary/waker/retarget regression tests present in source; this session **compiled-only** (execution blocked `STATUS_DLL_NOT_FOUND`); executed failing-before/passing-after record stands from 2026-12-01 defect doc | **No** (no new runtime run this session; doc's 120/120 E2E matrix not re-executed) |

- **Premise correction:** contrary to "no regression test or accepted fix
  recorded", fix + deterministic tests + independent audits + E2E record
  exist in `PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md` and HEAD.
- **Detail:** `Preroll-Lost-Wakeup_2026-12-11_1619/PREROLL_PROGRESS_REPORT.md`
- **Residuals:** gate-level probe-after-armed-read test still optional
  (path contract-covered); torn-identity/stale-arm LOWs self-heal;
  execution of shell tests remains blocked on missing GStreamer DLLs.
- **Status:** source-fixed (pre-existing, revalidated) · unit-tested
  compiled-only this session · not runtime/release-qualified.

---

## Addendum — F-12 (2026-12-11 16:23 IST)

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| F-12 | AV1 HW decode: policy claimed cuda/d3d11va/qsv AV1 support from build advertisement alone; target GPUs refuse AV1 (executed probes), streaming path never demotes to software | **Fixed** (`av1` removed from static HW codec table in `decoder/src/types.rs`; AV1 always bounded software fallback) | FFmpeg probes **executed** on GTX 1650 + Intel UHD: SW exit 0; cuda exit 69 capability refusal; d3d11va/qsv init failures. Unit test **compiled-only** (`STATUS_DLL_NOT_FOUND`) | **No** (no live Octavius AV1 playback; GStreamer path unverified — runtime DLLs absent) |

- **Detail:** `F-12_2026-12-11_1623_AV1-Hardware-Decode/F-12_PROGRESS_REPORT.md`
- **Residuals:** capable-device AV1 HW opt-in intentionally dropped
  (unverified anywhere; HW-over-RGBA measured 0.21× anyway); general
  streaming HW-demotion for other codecs still absent; GStreamer AV1
  autoplug unverified on this machine.
- **Status:** source-fixed · probes executed / unit-tested compiled-only ·
  not runtime/release-qualified.

---

## Addendum — Streaming HW Demotion investigation (2026-12-11 16:25 IST)

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| HW-Demote | Streaming retains immutable HW policy across respawns; a refusing backend stalls to cap and never demotes to software (F-12 residual) | **Investigated, not implemented** (implementation not yet authorized; ownership boundary established: provider-scoped, death-keyed demotion) | HW probes **executed**: H.264/HEVC × cuda/d3d11va/qsv 6/6 exit 0 on target — defect **not reproducible** here for these codecs; stall tests **compiled-only** (`STATUS_DLL_NOT_FOUND`) | **No** |

- **Failure mode (source-proven):** HW init refusal → `pushed==0` startup
  stalls → respawn to cap (3) → slow-path respawn churn forever, zero
  frames; policy assigned once at open, never reassigned. AV1 was the
  executed instance (closed by F-12 non-selection); H.264/HEVC mismatch
  (device/driver/profile) remains latent.
- **Detail:** `Streaming-HW-Demotion_2026-12-11_1625/STREAMING_HW_DEMOTION_PROGRESS_REPORT.md`
- **Status:** investigation complete · **no source change** ·
  not runtime/release-qualified. Demotion implementation awaits authorization.

---

## Addendum — Streaming HW Demotion implementation (2026-12-11 16:29 IST)

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| HW-Demote-Impl | Streaming HW policy never demotes on repeated startup refusal (investigation above) | **Fixed** (provider-scoped latch: `should_demote_hw` requires HW selected + pushed==0 + child dead + stalls ≥ cap 3; `maybe_demote_hw` latches for provider lifetime in `streaming/windows.rs`; `spawn_stream` consults latch via `effective_hwaccel`) | `cargo check -p ner-decoder --tests` clean; 3 new deterministic tests **compiled-only** (execution blocked `STATUS_DLL_NOT_FOUND`); no live demotion run (no failing HW combo on target) | **No** |

- **Detail:** `Streaming-HW-Demotion-Implementation_2026-12-11_1629/STREAMING_HW_DEMOTION_IMPLEMENTATION_REPORT.md`
- **Guarantees:** live-but-slow children can never demote (death required);
  undemoted spawns unchanged (opt-in preserved); latch fires/counters once.
- **Residuals:** seconds of failed spawns before latch (inherited budgets);
  single-frame per-call HW retry waste unchanged (out of scope); GStreamer
  path unchanged/unverified.
- **Status:** source-fixed · unit-tested compiled-only ·
  not runtime/release-qualified.

---

## Addendum — PRG-01 Production Readiness Gate (2026-12-11 16:31 IST)

Investigation only — no source changes, no tests run, no commits.

| Area | Class | Headline |
|---|---|---|
| Media ingestion | B (GStreamer path D) | Import/probe/relink source+test verified; decoder compat FFmpeg-level only |
| Playback | B (Source Monitor + A/V sync D) | Program path source+test verified; no current-build runtime run |
| Timeline | B | EA/F-01 fixes executed-tested; keyframed-speed split/trim C |
| Effects/compositing | B, masks/cards C, pixel parity D | F-05 verified CURRENT (6 cards discard props); Recordly captions C (CP-5) |
| Audio | B (live compare D) | Pan/fractional math executed-tested; no listening/null proof |
| Export | B, packaging C | EA-01/02 source+test; MSI compile unproven, FFmpeg unpinned |

- **Verdict: NOT production-ready.** A-class (runtime-verified in actual
  app, current build): **none**. Genuine blockers: no end-to-end runtime
  qualification; 145 uncommitted entries, no release artifact from current
  tree; packaging unproven end-to-end; F-05 live defect; test execution
  blocked (GStreamer DLLs); 4K/AV1 decode ceiling.
- **Detail:** `PRG-01_2026-12-11_1631_Production-Readiness/PRG-01_PRODUCTION_READINESS_REPORT.md`
- **Next three (prioritized):** PRG-02 packaged-app runtime qualification
  (golden workflow, GStreamer restore as prerequisite) → PRG-03 F-05
  color-card fix → PRG-04 release-build rehearsal (pinned FFmpeg + real MSI).

---

## Addendum — PRG-02 Golden-Workflow Qualification (2026-12-11 17:09 IST)

Single golden slice in the actual shell (CDP-driven), GStreamer PATH
restore as prerequisite (SDK 1.28.9 was present at the configured path all
along; no installs). No unrelated source modifications.

| Step | Result |
|---|---|
| Previously compiled-only suites | **Executed**: EA-01 3/3, EA-02 window 1/1, F-03 2/2, scheduler 6/6, preroll 2/2, F-12 policy 5/5, demotion 3/3, stall 1/1 |
| **New defect found + fixed** | `resolve_export_window` µs divisor 1000→1_000_000 (`export.rs`): frame indices were 1000× inflated into `snapshot.start/end/total_frames`. EA-01/EA-02 tests caught it on first execution |
| App launch / UI / IPC / stream attach | **A** — fresh shell + dev server: editor mounted, `stream_status=true`, perf snapshot responds |
| Import media | **A** — managed stored copy + probe metadata returned |
| Play → preroll promotion | **A** — armed, promoted by 534 ms poll, playhead advancing |
| Pause | **A** — frozen at 39 ms |
| Export | Job queued (id returned); **completion unverified** — Next dev webpack OOM-restarts killed the page mid-poll, output file absent at check (empty timeline caveat) |
| Timeline placement/edit steps | Not driven (dispatch payload reconstruction not attempted) |

- **Detail:** `PRG-02_2026-12-11_1709_Golden-Workflow-Qualification/PRG-02_GOLDEN_WORKFLOW_REPORT.md`
- **Status:** partial qualification (launch/import/play/pause = A) ·
  1 production defect source-fixed · overall workflow **not qualified** ·
  not release-qualified. Completion needs production-frontend build run.



---

## Addendum — PRG-04 Release-Build Rehearsal (2026-12-11 18:07 IST)

| Stage | Result |
|---|---|
| Pinned tools | FFmpeg/FFprobe 8.1.2-essentials at `C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin` (SHA256 recorded); WiX 3.14.1.8722 fetched to temp (strictly required, in-scope); GStreamer 1.28.9 SDK; Chromium 157.0.8090.0 manifest hash verified |
| Production frontend | ✓ `pnpm build:tauri` (embedded `tauri.localhost` — no dev server) |
| Release binary + portable ZIP | ✓ cargo release 32m30s; ZIP 703,213,754 B, 1,239 entries verified (exe/ffmpeg/ffprobe/GStreamer/browser), SHA256 `086D57BF…`; staged exe **launched live**: embedded UI, stream attached, transport responds |
| MSI + install | ✗ **Blocked**: script stages cargo leaf name `octavius-tauri-shell.exe` but `Product.wxs:14` expects `OctaviusStudio.exe` → `light.exe LGHT0103`. MSI has never been buildable via this script. No ad-hoc workaround applied (per constraints); fix authorization requested |
| VERSION/SHA256SUMS | Not written (script threw at step 4/6 before step 5) |

- **Detail:** `PRG-04_2026-12-11_1807_Release-Build-Rehearsal/PRG-04_RELEASE_REHEARSAL_REPORT.md`
- **Export-completion gap preserved:** PRG-04 does not qualify export.
  A packaged-app run must still show import → edit → play → **completed
  export with verified output file**.
- **Status:** production frontend + portable artifact verified ·
  MSI/install blocked on staging-name defect (fix pending authorization) ·
  not release-qualified.

---

## Addendum — PRG-04 Continuation: MSI Staging Fix → Install (2026-12-11 18:27 IST)

| Stage | Result |
|---|---|
| Staging correction | **Applied** (`build-release.ps1` only: stage copy → `OctaviusStudio.exe`, staged assert + both ZIP assertions aligned, VERSION exe line; Pester **15/15 executed**) |
| Release re-run | ✓ full mode: ZIP 703,213,741 B (`64CD1D56…`), **MSI 122,994,688 B (`D075B489…`)**, VERSION/SHA256SUMS written + independently re-verified |
| Install | ✓ elevated `msiexec` exit 0 → `C:\Program Files (x86)\OctaviusStudio\` (32-bit redirection; x64 platform undeclared in WXS) |
| Installed-app launch | ✗ **Failed**: windowless hang then silent exit, no CDP — clean PATH and SDK-PATH attempts. MSI installs only exe+ffmpeg+ffprobe; co-located GStreamer DLLs, `gstreamer-runtime\`, `browser\` absent (WXS harvest claimed in comment `:18-23` does not exist; Tauri bundle.resources bypassed by script path) |

- **Detail:** `PRG-04_2026-12-11_1807_Release-Build-Rehearsal/PRG-04_CONTINUATION_MSI_REPORT.md`
- **Stopped per scope:** WiX configuration changes were explicitly excluded;
  packaging completion (harvest/file groups + x64) needs separate authorization.
- **Export-completion gap preserved** (PRG-02; untouched here).
- **Status:** staging defect source-fixed · MSI produced+installed ·
  installed launch **failed (blocker #2, WXS incompleteness)** ·
  not release-qualified.

---

## Addendum — PRG-04 WXS Completion (2026-12-11 19:20 IST)

| Stage | Result |
|---|---|
| Architecture check | Exe + FFmpeg PE machine `0x8664` (x64); GStreamer `msvc_x86_64`; Chromium win64 → x64 declaration justified |
| WXS completion | `Platform="x64"` + heat-harvested `PackageFiles` group (XSL-filtered duplicates of 3 explicit files); script step 4 harvests stage dir (`-ag -var var.SourceDir`); Pester 15/15 |
| MSI rebuilt | 640,246,200 B, SHA256 `57BDD918…`; **File table 1,234 files** incl. `gstreamer-1.0-0.dll`, `gstcoreelements.dll`, `browser\chrome.exe` |
| Install | ✓ elevated exit 0 (old x86 removed first) → `C:\Program Files (x86)\OctaviusStudio\` (x64-declared package, x86-folder residual anomaly recorded) |
| Installed launch | ✓ **clean PATH**: embedded UI `tauri.localhost`, IPC transport responds, preview stream attached=true; installed tree 1,234 files / 2,094,738,894 B matches File table |

- **Detail:** `PRG-04_2026-12-11_1900_WXS-Completion/PRG-04_WXS_COMPLETION_REPORT.md`
- **Export-completion gap preserved** (PRG-02; installed launch ≠ export proof).
- **Status:** MSI runtime packaging complete + installed launch verified ·
  residual: install-folder anomaly · not release-qualified (F-05 +
  export completion outstanding).

---

## Addendum — PRG-03 / F-05 Color Tool Cards (2026-12-11 19:38 IST)

| ID | Finding | Source status | Focused verification | Runtime qualification |
|---|---|---|---|---|
| F-05 | Six color tool cards discard `params`/`onUpdate` into local state (wheels/curves/qualifier/mask/lens/tracker) | **Fixed** (canonical bridge paths per card: `colorWheelsAndMatch.*`, `rgbCurves.*`, `qualifier.refine.*`/`correction.showMask`, `mask.*`; lens/tracker persist via `lens.*`/`chromaticAberration.*`/`tracker.*`) | New contract tests **6/6 executed**; `tsc --noEmit` clean; grep: no `_params`/`_onUpdate` remain in `tools/` | **No** (no live card interaction run) |

- **Detail:** `PRG-03_2026-12-11_1938_F05-Color-Cards/PRG-03_F05_PROGRESS_REPORT.md`
- **Residuals:** lens/tracker values persist but no renderer consumes them
  yet (no lumetri contract); mask shape stays local (no model field);
  curves card is read+reset only (no point-drag added).
- **Status:** source-fixed · unit-tested (executed) ·
  not runtime/release-qualified. Export-completion gap unchanged.



---

## Addendum — PRG-05 Packaged-App End-to-End Qualification (2026-12-11 19:57 IST)

Installed MSI app driven via CDP invokes (import → dispatch edits →
transport → export). No source changes.

| Stage | Result |
|---|---|
| Launch / IPC / stream attach | **PASS (A)** |
| Import media | **PASS (A)** — managed stored copy + probe metadata |
| Place / trim / split / caption | **PASS (A)** — all applied=true; split parts verified in native project (0–400 / 400–800) |
| Move clip | Applied (true) — targeted a pre-existing clip; drive imprecision recorded |
| Effect (lumetri APPLY_EFFECT) | **FAIL** — partial nested params declined (false); caption branch satisfies step |
| Play / preroll promotion | **PASS (A)** — promoted ≤942 ms poll, playhead advancing |
| Seek / Pause | **PASS** — seek landed 300 ms (returned playing:true, noted); pause froze playhead |
| Export | Job **Done** (progress 1.0, error null) but output is **1 frame / 0.033 s** (14,019 B) vs ≥0.8 s expected — **application defect, root cause not isolated** |
| Output validation | h264 1280×720@30 + AAC present, decodable; duration wrong; frame-0 non-black testsrc at quarter-frame scale (payload caveat) |

- **Detail:** `PRG-05_2026-12-11_1957_Packaged-Golden-Workflow/PRG-05_QUALIFICATION_REPORT.md`
- **Verdict: PARTIALLY QUALIFIED.** Stages 1–4 runtime-verified (A);
  export completion **failed** (PRG-02 gap now a confirmed defect, not
  merely unverified). Full workflow not qualified; not release-qualified.
  Export-termination investigation needs separate authorization.

---

## Addendum — PRG-05 Visual Supplement (2026-12-11 19:59 IST)

Installed-app relaunch + CDP screenshot/DOM/diagnostics (no new edits):

- **Program Monitor presenting:** canvas backing 2400×1350 (client
  1920×1080); screenshot shows composited frame at playhead 0 —
  our testsrc (top-left) + seeded clip shapes + **"New Text" caption
  overlay rendering** in preview. Transport shows 00:00:00:00 / 00:11:39:09.
- **Timeline:** tracks S1/T1/V3/V2 visible with clips at origin;
  diagnostics: `nativeClipCount 49`, `nativeDurationMs 699333`,
  `nativeSrcClips 47`, `missingSrcClips 2`, `previewEnabled true`.
- **Source Monitor:** panel mounted top-left ("Source: No clip selected /
  Select a media asset to open in Source", transport + timecodes) —
  mounted ✓, asset-load/playback still **D** (not exercised).
- **Project media panel:** seeded folders listed with metadata
  (VIDEOS (2): 320×240@30 29.4MB, 1920×1080@60 409.5MB; AUDIO (3));
  PRG-05-imported asset not surfaced in this folder view (registered in
  native project assets; panel folder filtering not investigated).

**Benchmark delta vs PRG-01 baseline (0 areas runtime-verified):**
launch/UI/IPC/stream, import, timeline place/trim/split/move/caption,
preroll promotion, seek, pause, preview presentation now **A**;
export completion **failed-defect**; Source Monitor asset playback and
media-panel import visibility remain open. Screenshot:
`%TEMP%\opencode\prg05-app.png` (session artifact).

---

## Addendum — PRG-05 Independent Re-Verification (2026-12-11 20:39 IST)

Fresh session, installed app, visible-UI interaction only (UIA Invoke +
CDP Input events; no JS-eval state creation, no dev server, fresh project
via File→New→Project). Evidence: `PRG-05-Reverification_2026-12-11_2010/`
(68 files). Detail: `PRG-05_INDEPENDENT_REVERIFICATION.md` in that folder.

| Stage | Result |
|---|---|
| Launch / IPC / stream | **PASS** (installed exe, embedded UI) |
| Import via visible dialog | **PASS** — asset listed with accurate metadata in fresh project (prior folder-view discrepancy not reproduced) |
| Source Monitor | **PASS** — drag-to-source loads; plays Frame 0/10 → 10/10 |
| Timeline place / split | **PASS** — double-click/drag adds; toolbar split verified ((1)/(2) at 38:05) |
| Trim / move by mouse | **NOT DEMONSTRATED** — drags no visible effect at operated zoom |
| Program playback ≥30 s | **PASS** — playhead 17:09→38:07 over 21.1 s wall (≈1.00×, no freeze); seek → 26:08 frame changed; pause holds |
| Caption | **PASS*** — created at playhead, renders during playback + in export, expires by 300 s; custom text entry not achieved |
| Export (UI) | **PASS** — 20,118 frames rendered (~69 fps), output 670.6 s / 136 MB h264 1280×720 + AAC; frames @30 s/@300 s verified (caption present→absent, moving content); ffplay playback ✓ |

**Prior 1-frame export result: contradicted under UI export path**
(invoke/no-range path from prior session not retested; difference unexplained).
**Verdict: PARTIALLY QUALIFIED** — full golden workflow completes in the
installed app; trim/move-by-mouse, effect apply, caption text entry remain
undemonstrated. Not release-qualified. No source changes made.

---

## Addendum — PRG-05 Trim Follow-up (2026-12-11 23:35 IST)

Timeline trim by edge-drag: **INCONCLUSIVE**. Three controlled drags at two
zoom levels produced zero boundary movement (total pinned 00:00:25:00);
cannot distinguish unsupported-for-clip-type vs handle miss vs input-method
limit. Report: `PRG-05-TrimVerification_2026-12-11_2234/PRG-05_TRIM_VERIFICATION.md`
(evidence 01–71). Timeline remains PARTIAL (trim/move undemonstrated).

## Addendum — PRG-06 Pre-bake (2026-12-11 23:08 IST, continued in UAT-001)

Generation + durable commit proven (explicit bake committed 13 ready
segments on text timeline; index 641 ready segments across 4 profiles).
Playback consumption **unproven**: zero `lastAccessed > committed` updates
across all sessions incl. restart. Invalidation gap: explicit bake no-ops
after split/effects/duplicates/caption edits. Strip segments measure
teal/olive per chunk post-bake but absent/dark on auto-baked clip663
timeline despite ready index — semantics inconclusive. Detail:
UAT Reports\12_PREBAKE_VERIFICATION.md.

## Addendum — OCTAVIUS-IND-UAT-001 Independent Campaign (2026-12-12 02:20 IST)

Full independent black-box campaign on installed app (no prior reports used
for discovery). Deliverables:
`%USERPROFILE%\Documents\Octavius_Independent_UAT_001\Reports\01–12`
+ Evidence (143 files) + atomic inventory CSV (496 records: PASS 23,
PARTIAL 9, INCONCLUSIVE 6, NOT TESTED 458 — reconciles exactly).

Key new defects (Report 10):
- **DEF-UAT-01 (P1)**: app crashes (WER APPCRASH 0xe0000008) ~10 s after
  drag-drop of vd6s AV1 and ai.mp4 — 2/2; placement lost; context-add path
  unaffected.
- **DEF-UAT-02 (P1)**: Color Matte + Adjustment Layer export pure black.
- DEF-UAT-03: project name never persists (saved JSON "Untitled Project").
- DEF-UAT-04: Width/Height spinners + FPS-increment inert.
- DEF-UAT-05: keyboard Ctrl+Z doesn't undo (toolbar Undo/Redo work).
- DEF-UAT-06: pre-bake invalidation/consumption gap (above).
- FPS-change timeline erasure NOT reproduced (timeline survived 30→25);
  import slowness NOT reproduced (454 MB ≤15 s); Scratch Disks tab and
  Sequence Settings dialog both work.

**Verdict: PARTIAL — not release-ready.** No source changes made.
