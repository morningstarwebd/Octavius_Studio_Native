# Native Parity Memory

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical memory file; audio claims below are superseded or unverified as of this date:
> - The live preview audio authority is the native `AudioSession` (`octavius-playback/src/audio_session.rs`); "Web Audio preview" references are dev/test-only mirrors. Meter feed reads the browser-side FFT or the 20 Hz native tap (`octavius_audio_session_tap`); there is no Tauri meter event.
> - **Known-open, never fixed:** A/V drift has never been measured; the native `AudioSession` path has no drift correction (only the legacy `CpalSink` is re-seeked at > 50 ms by the clock thread); W12.1 remains unchecked in `system_INFO/IMPLEMENTATION_CHECKLIST.md`.
> - Undo touching audio never re-renders on the native path (per-clip rack re-render only); on the legacy sink it re-renders the whole project (N27 class).
> - All performance figures in this file (if any) are single-capture measurements with hardware unrecorded.

> Build-mode write artifact. Captures blob-vs-native decisions, parked scopes, undo record, per-surface done-definitions. Read this whenever context is lost.

## M1 blob-vs-native decision: OPEN

- **Status**: undecided. Both paths exist in parallel today. `blob:`+OPFS fully owns ingest (Phase 7 survey confirmed zero UI callers for native ingest).
- **Context**: user explicitly requested this choice never be forgotten.
- **Decision needed**: which path is desktop default after proof (Phase 10 Lock 6 exit).

## Parked scopes (never unpark without product decision)

- **E1**: video effect DSP/CSS/WebGL execution — unparked Phase 11.
- **E2**: audio rack DSP + WSOLA + loudness DSP — transport fades in scope, rack parked.
- **T1**: transition shaders/families/easing pixels — unparked Phase 12.
- **X1**: export encode/muxer/queue-drain/protocol — already built, untouched.
- **TS keyframe-engine.ts:212 circ linear-fallback**: finalize-or-record decision pending.

## Undo record

- Native: Rust `history.rs` `MAX_DEPTH=120` (adopted).
- Web: TS engine `MAX_HISTORY=10` (unchanged).
- UI copy update pending (reference to "10" still present in places).

## Per-surface done-definitions

Every migrated surface must answer all four questions:

1. Who owns the state?
2. Who performs the computation?
3. Who produces the pixels/audio?
4. Is TypeScript only presenting, or secretly doing real work?

Surface statuses as of Phase 10 hardening:

| Surface | State Owner | Computation | Pixels/Audio | TS Role |
|---------|-------------|-------------|--------------|---------|
| Transport | Rust (native) | Rust | — | presents only |
| Timeline regions 1+2+3 | Rust (native) | Rust | — | presents only |
| Flip tracks | Rust (native) | Rust | Rust composite | presents only |
| Caption nodes | Rust (native) | Rust | — | presents only |
| Crop | Rust (native) | Rust | — | presents only |
| Effect masks canvas | Rust (native) | Rust | Rust canvas | presents only |
| Keyframes | Rust (native) | Rust | — | presents only |
| Media ingest (default) | TS (blob/OPFS) | TS | — | owns path |
| Media ingest (native opt-in) | Rust (file on disk) | Rust | Rust (provider cache) | presents only |
| Persistence | Rust (native) | Rust | — | presents only |
| Audio transport | Rust (native) | Rust | — | presents only |
| Effects | TS (parked E1) | TS | TS/WebGL | owns path |
| Transitions | TS (parked T1) | TS | TS | owns path |
| Export | Rust (built) | Rust | Rust | owns path |
| UI/panels/menus | React | — | — | owns path |

## Lock 6 exit

- Flip desktop default to native preview after proof.
- Preview toggle becomes diagnostic/fallback.
- **RESOLVED shape (2026-09-20)**: the decision now has a single owner and a
  guard — `preview_default.rs`. The default stays `Migration` until the proof run
  is recorded; the toggle already adopts the shell's answer on mount, so the flip
  itself is one reviewable line. See §"Lock 6 preview default policy" below.
- **Still needed before `NativeAuthoritative`**: run GATE 2 — the manual
  `docs/20_SUBSYSTEM_SPECS/integration/MANUAL_TEST_CHECKLIST.md` §E run against the real Tauri shell
  (WebView + GPU + audio device + pointer input) — and record PASS, then set
  `PROOF_RECORDED = true`.
  - **Correction (2026-09-26):** this entry previously named
    `verify/capture-preview.mjs` as the gate protocol. That is wrong. That script
    is a *transition*-parity tool: it bundles `verify/engine-harness.ts` and
    renders frames in headless Edge on SwiftShader to diff against Rust WGSL
    dumps. It is not a WebView/GPU run of the app, and it is currently
    unrunnable — its harness imports `../video-editor/src/...`, a path that does
    not exist in this layout (the app lives at `apps/editor-ui`). It was already
    stale before Phase 5; Phase 5 did not break it. The real GATE 2 protocol is
    the manual checklist.

### Product decision (2026-09-20): the flip stays GATED

Deliberately reviewed and confirmed by the user, not left pending by omission:

- **Decision**: keep `PREVIEW_DEFAULT = Migration`. Do NOT flip the preview default
  ahead of the GATE 2 evidence.
- **Why**: Lock 6 requires the flip be "an explicit Phase 4/10 exit condition, not a
  silent default change". §E's result columns in
  `docs/20_SUBSYSTEM_SPECS/integration/MANUAL_TEST_CHECKLIST.md` are still EMPTY, and §E18 states plainly
  that "an empty table must never be read as a success". Flipping now would mean
  claiming a proof that does not exist.
- **The guard is live**: flipping `PREVIEW_DEFAULT` without setting
  `PROOF_RECORDED` fails **2 tests** (mutation-verified 2026-09-20:
  `the_default_never_outruns_the_recorded_proof`,
  `migration_keeps_the_preview_off_and_the_toggle_authoritative`).
- **To exit later** (someone has actually run §E):
  1. record the PASS + run date in `PARITY_REPORT.md` §GATE 2 and §E's result columns;
  2. set `PREVIEW_DEFAULT = NativeAuthoritative` AND `PROOF_RECORDED = true` together;
  3. update the §"Lock 6 preview default policy" section below with the run date.
  No UI change is needed — the toggle already adopts the shell's answer on mount.

## Lock 7 fallback standard

All native paths must use explicit degraded fallback:

- `not-in-shell` — running outside native shell
- `driver-not-installed` — native driver missing
- `degraded:{reason}` — partial capability
- `failed:{msg}` — explicit error with message

Never silent in native mode.

## Lock 8 effect/transition execution

- State may travel through Rust.
- DSP/shader execution parked until Phases 11–12.
- Not debt — intentional sequencing.

### Enforced, not just recorded (2026-09-20)

The boundary is now a **tripwire**, because a negative contract rots silently —
nothing breaks the day a kernel quietly lands in Rust.

- Guard: `rust/engine/crates/octavius-app/tests/lock8_effects_boundary.rs`
  - fails if any shipping (non-`tests/`) Rust file DEFINES `apply_effects`,
    `apply_css_fx`, `apply_transition_pixel` or `apply_transition_frame`
    (scans `octavius-core`, `octavius-app`, `octavius-media`,
    `octavius-playback`, `apps/desktop/src-tauri`);
  - a companion test plants a kernel in a string and asserts the scanner sees
    it, so the tripwire cannot pass vacuously;
  - a third test asserts the POSITIVE half: `APPLY_EFFECT` / `REMOVE_EFFECT` /
    `UPDATE_EFFECT` / `TOGGLE_EFFECT` / `*_TRANSITION` state plumbing is present,
    so "parked" can never mean "missing".
- Unparking a family (Phase 11 E1 / Phase 12 T1) removes its identifier from
  `PARKED_FN_NAMES` in the same commit — deliberate, never bypassed.
- Verified 2026-09-20: no parked kernel exists in Rust. The only
  `apply_effect` symbol is `octavius-core/src/commands.rs::apply_effect`, the
  command BUILDER (state), which is exactly what Lock 8 permits.

## Lock 3 changed slices (closed 2026-09-20)

`octavius://project-changed.changed` was hardcoded to `["project"]`, so only the
*existence* of a change travelled, not its *location*. Now computed in Rust from
the command variant alone:

- Owner: `rust/engine/crates/octavius-app/src/changed_slices.rs`
- `Store::last_changed()` is read under the SAME lock hold as `revision()` in
  every emit path (`revision_and_changed` in `apps/desktop/src-tauri/src/lib.rs`),
  so the pair can never tear.
- Semantics: over-approximation of `Project` field names (`clips`, `tracks`,
  `ui`, ...); `["project"]` means a wholesale replace (load / undo / redo /
  batch close / restore). A mirror that ignores `changed` behaves as before —
  the revision check stays the only correctness gate.
- Consumer: `apps/editor-ui/src/features/editor/bridge/native-revision-mirror.ts`
  records the slices (`getLastSeenChangedSlices`, `lastChangeTouchedSlice`); a
  malformed/empty `changed` widens to `["project"]`, never to "nothing changed".

## Lock 6 preview default policy (amended 2026-09-26, Phase 6)

- Owner: `rust/engine/crates/octavius-app/src/preview_default.rs` — the SINGLE
  place that answers "does the native preview default ON in this build?".
- Current state: `PreviewDefault::NativeOnly` (preview **ON** by default), with
  `PROOF_RECORDED = false`. The proof gate — the manual
  `docs/20_SUBSYSTEM_SPECS/integration/MANUAL_TEST_CHECKLIST.md` §E run over a real WebView + GPU — is
  protocol-ready but **NOT RUN**; see `verify/parity/PARITY_REPORT.md` §GATE 2.
- **Why the state changed from `Migration`.** `Migration` was *defined* as
  "Remotion is the normal preview, native is opt-in". Phase 5 deleted the
  Remotion `Player`, its composition and the WebM segment cache, so there was no
  longer anything to migrate *from* — and with the default still off, the
  Program Monitor rendered its "Native preview is off" banner on every launch.
  The product was broken by default.
- **Why that was not simply a flip to `NativeAuthoritative`.** That state
  requires `PROOF_RECORDED = true`, which asserts the GATE 2 run happened. It
  did not, so setting it would be a false proof claim — the one thing Lock 6
  exists to prevent. `NativeOnly` records the *removal* (a fact about the
  codebase) while leaving the *proof* visibly outstanding (a fact about
  verification). The two cannot be confused: `removal_is_not_mistaken_for_proof`
  fails if `PROOF_RECORDED` is ever set while the policy is `NativeOnly`.
- The load-bearing guard is now `the_desktop_default_must_match_the_renderers_that_exist`:
  a default-OFF policy is only legal while some non-native renderer still ships.
  It exists because the original constant-level guard had a blind spot — deleting
  the fallback reached "native preview off by default" without editing the Rust
  constant, so nothing fired. `the_void_legacy_policy_is_not_current` stops
  `Legacy` from being re-adopted.
- To reach `NativeAuthoritative`: run GATE 2, record PASS in
  `verify/parity/PARITY_REPORT.md`, then set `PROOF_RECORDED = true` **and**
  `PREVIEW_DEFAULT = NativeAuthoritative` in the same change, and update this
  section with the run date.
- UI adopts, never assumes: `adoptNativePreviewDefault()` in
  `native-preview-driver.ts` reads the shell's answer on mount, so the default
  change needed no UI edit. `PreviewConfig::default()` in `lib.rs` delegates to
  the policy instead of a literal.

## Defects found and fixed (2026-09-20, post-manual-test)

The user tested the cutover by hand and reported three tracks. Root-causing them
found **four** distinct defects, three of which were invisible from the UI
because the web fallback kept the editor usable. Full detail in
`.workbuddy-ai/memory/2026-09-20.md`.

### D1 — The engine did not compile (the blocker under everything)

`octavius-app/src/lib.rs` declared `pub mod changed_slices;` and
`pub mod preview_default;`. **Neither file existed** on disk or in git history,
so every `cargo` command failed with `E0583` and the whole native path was dead
code. A previous session's notes claimed "209 tests pass / gate PASS / zero tsc
errors" — those claims were false, and the lesson is recorded below.

- Restored `changed_slices.rs` (Lock 3 classifier, 7 tests) and
  `preview_default.rs` (Lock 6 policy, 3 tests) from their call-site contracts.

### D2 — `SET_PLAYER_REF` was routed into Rust and rejected

`invalid command: unknown variant 'SET_PLAYER_REF'`. The payload is a live JS
reference; Rust's `EditorCommand` legitimately has no such variant. The missing
piece was a TS-side **declaration** of which commands are the UI's own.

- `bridge/native-command-scope.ts` is now that declaration
  (`NATIVE_UI_ONLY_COMMANDS`), applied at the facade *and* the router (several
  call sites import the router directly).
- `tests/native-command-scope-contract.test.ts` derives the rule from **both**
  source files, so a future UI-only command fails the test by name.
- Explicitly NOT fixed by adding the variant to the Rust enum (user instruction).

### D3 — Native import showed `0B` and produced an unusable asset

Three separate causes, all fixed:

1. Rust never measured or reported file size, and never reported a MIME type →
   `ProbeResult`/`ImportResult`/`MediaRowView` gained `size_bytes`/`mime`/`path`.
2. `project-panel.tsx` hardcoded `fileSize: 0`, `contentType: kind`,
   `objectUrl: ""`.
3. The asset had **no source value loadable by either renderer**. Now
   `native-asset-url.ts` writes ONE Tauri asset-protocol URL into `details.src`,
   and `octavius_media::resolve_media_source` decodes that same value back to a
   file — so the React player and the Rust renderer cannot drift.

### D4 — Native preview was black (the renderer was never given anything)

`octavius_playback::scene::render_monitor` renders with a **hardcoded empty**
provider map, and `ner_renderer` deliberately *skips* a media clip whose `src`
is not in that map. So every media clip rasterized transparent — for native and
web-imported clips alike.

- `apps/desktop/src-tauri/src/media_providers.rs` is the missing half: a
  `src → FrameProvider` cache that resolves through `resolve_media_source`,
  opens providers **outside the store lock** (Lock 4), records failures once
  instead of once per frame, and evicts stale entries.
- Wired into `render_frame_png` and `spawn_render_loop` via
  `render_monitor_with_providers`.
- The rule is deliberately **exact, not a superset**: a provider is opened only
  for `Video | Image`, because `ner_evaluation::clip_eval` only builds a
  `MediaRef` for those two. Including Shape/ColorMatte would spawn ffmpeg and
  log a failure for a clip that can never consume a provider.
- Regression test `a_real_file_reaches_the_rendered_frame` renders the same
  project twice (with / without providers) and asserts the pixels differ — it
  fails against the buggy code, which is what makes it worth having.
- `tauri.conf.json` enables the asset protocol, which **requires** the
  `protocol-asset` Cargo feature (`tauri-build` fails the build otherwise).

### D5 — A monitor drop never reached Rust (found by a pre-existing red test)

`scene/droppable.tsx` dispatched `ADD_TRACK`/`ADD_CLIP` straight into the TS
store with no native leg. In native mode the clip existed only in TypeScript:
the renderer drew nothing for it and the next hydrate would erase it.

- The facade gained `dispatchEditorCommands` (ordered batch): local leg first
  and synchronous, then the same commands replayed **strictly sequentially**
  inside ONE native batch. Ordering is load-bearing — Rust's `AddClip` declines
  a clip whose track does not exist yet, so two un-awaited mirrors could drop
  the clip natively while the UI still showed it. One gesture also means one
  undo entry. On failure the batch is cancelled with `restore: true` (Lock 7).
- `tests/native-content-driver-contract.test.ts` was **already failing** on the
  committed tree and had two stale `DIRECT_SITES` entries (both files had since
  been migrated onto the facade). Replaced with the stronger inverse invariant:
  **nothing outside `bridge/` may name `mirrorCommandToNative`**, enforced by a
  recursive source walk.

### D6 — The timeline header's transport buttons drove only half the native path

Found while explaining the user's execution-proof table (see below). `header.tsx`'s
`handlePlay`/`handlePause`/`handleFrameForward` called `driveNativeTransport` but never
`driveNativeAudio`; `handleFrameBack` called **neither**. Since `installNativeAudioDriver` only arms
a flag and nothing subscribes to the transport, the consequence was: press Play in the timeline
header → native clock runs, native sink never starts → **silent playback**. Space (the keyboard path,
`use-timeline-events.ts`) paired both legs correctly, so the same action behaved differently depending
on which control you used.

- Fixed by pairing both legs in all four header handlers (and adding the missing transport leg to
  `handleFrameBack`, which was asymmetric with `handleFrameForward`).
- Guarded by a new `tests/transport-entrypoint-parity-contract.test.ts`, which extracts each handler
  with a brace matcher and asserts both calls are present. **Mutation-tested**: deleting the audio leg
  from `handlePlay` alone fails the test with the diagnostic
  *"timeline header Play must drive the native sink … otherwise the native clock runs while the sink
  stays silent"*, and restoring passes.
- The test carries its own self-checks, because a source extractor that silently over-captures would
  mask a missing leg with its neighbour's: `blockAfter` must return `null` for an absent marker and
  must not bleed past the handler's closing brace. (`case "X":` arms need a **separate** extractor —
  a case label has no braces, so brace matching latches onto the first object-literal argument and
  reports a false failure. That mistake was made and fixed here.)

### D6 — full scope (four one-legged call sites, not one)

The header was only the first of four. Every one of these is "a gesture that moves the playhead, wired
to half the native path":

| # | Call site | Legs present | Consequence |
|---|-----------|--------------|-------------|
| 1 | `header.tsx` `handlePlay` / `handlePause` / `handleFrameForward` | clock only | **silent playback** |
| 1b | `header.tsx` `handleFrameBack` | **neither** | moved only the web player |
| 2 | `preview-transport.tsx` play/pause button | **sink only** | native audio with no native clock |
| 3 | `preview-transport.tsx` `stepFrame` | clock only | audio drifted one frame per step |
| 4 | `use-timeline-events.ts` `SEEK_BY_FRAMES` | clock only (see D7) | sink never followed the step |

`ai/tools/sequence-tools.ts`'s `rate` call is **deliberately** one-legged and must stay that way:
non-1x native audio requires WSOLA time-stretching, which is parked scope (plan V2 E2). It is the only
entry in the guard's `ONE_LEGGED_BY_DESIGN` list.

### D7 — the keyboard step-frames sink leg lived in the WRONG `switch`, behind `if (!ref) return`

`use-timeline-events.ts` runs **two** `switch (event.type)` blocks on the same event: the first is the
native mirror, the second drives the web player. The native sink seek for `SEEK_BY_FRAMES` had been put
in the **web** switch, where it inherited that switch's `if (!ref) return` guard and took its target
from `ref.getCurrentFrame()` — a **TypeScript-only object**. So in the shell the sink leg silently
disappeared whenever no player element was mounted, and when it did run, its target came from a TS value
rather than the playhead the native clock actually stepped to.

Fixed by moving the leg into the native switch, beside the clock, with the target derived from the
**store** playhead — the same pattern `header.tsx`'s frame buttons already use. The web switch now drives
no native leg at all, which restores the file's own stated organization (switch 1 = native mirror,
switch 2 = web player).

This was found *by the new guard*, on its first honest run: `caseBody` bounds a `case` arm at the next
case label — which is the web switch's `case "SEEK":` — so the misplaced leg fell outside the arm and
the assertion failed.

### The transport guard is now two layers and self-maintaining

`tests/transport-entrypoint-parity-contract.test.ts` (7 tests):

1. **Count parity per file — structural, with no list to maintain.** It walks every `.ts`/`.tsx` under
   `src/`, strips comments, and fails if `count("driveNativeTransport(") !== count("driveNativeAudio(")`.
   A brand-new entry point that forgets a leg fails immediately. The only opt-out is
   `ONE_LEGGED_BY_DESIGN`, and a second test asserts each entry in it is *still* justified (real reason
   string, still drives a transport leg, still drives no audio leg) so a stale exemption cannot quietly
   disable the invariant for a whole file.
2. **Named entry points** (10 of them: header ×4, preview transport ×2, keyboard ×4), so a failure names
   the broken control rather than only reporting a count.

**Mutation-tested three ways, each restored to a byte-identical sha1:** a temporary new file driving
only the clock (caught by name with exact counts); deleting the sink leg from `preview-transport.tsx`
(count parity *and* the named control both fail); deleting the sink leg from the keyboard
`SEEK_BY_FRAMES` arm (fails with *"keyboard step-frames must drive the native sink"*).

Two traps this guard cost, both now encoded:
- **Path conventions must not be mixed.** The walker emits `src/`-prefixed paths; the exclusion lists
  were originally written package-relative (`ai/tools/…`). A mismatch does not error — it silently
  *disables* the exclusion, so the driver modules themselves appeared as offenders. One convention
  (`src/…`) is now used everywhere.
- **An inline JSX handler is not a `const … = ()` block**, and its clock call may sit *before* its sink
  call. Slicing "up to the marker" therefore drops the sink. Take the whole handler body by brace
  matching instead.

### Why the reported execution proof showed `unreached` for the transport surfaces

The user's table read `player.preview-raster: native` but `timeline.transport: unreached`,
`preview.transport: unreached`, `timeline.audio: unreached`, `live.playhead: typescript`.
That is a **complete and consistent** picture, not a fault in the proof mechanism:

- `player.preview-raster: native` — a native frame *was* produced and painted. It was black because
  the provider map was empty (D4), which is exactly why the raster row was the only one that read
  `native`.
- the three `unreached` rows — each of those surfaces records on **invocation**. `unreached` means the
  handler was never called, i.e. the run never pressed Play, never scrubbed the preview transport, and
  never stepped a frame. It did not mean "the native transport is broken".
- `live.playhead: typescript` — with no native clock driving, the web clock was the only writer.

**So Track 2's Step 3 ("verify native execution ownership") was never actually exercised** — the run
toggled the preview and read the table. To get a conclusive table the run must also press Play, scrub,
and step. `unreached` is deliberately *not* collapsed into `typescript` (the proof module's own
contract) precisely so this distinction stays visible.

### D8 — the execution proof reported `native` for a render that had skipped the user's media

Found while closing Track 2, and it is the worst kind of defect because it lives **inside the tool
built to catch defects**. `ner_renderer` *skips* a media clip whose source it cannot resolve — by
design, so a missing decoder never turns into invented pixels. A `blob:` src (what the old web import
path produces) is the live case. So a native frame **is** produced and the monitor **is** black, and
`recordExecution("player.preview-raster", "native", …)` was *literally true* while actively lying: the
user looks at nothing and the readout says the native path worked.

Fixed by making the frame carry the evidence:

1. `MediaProviderCache::unresolved_sources()` — the sorted `details.src` of everything the cache failed
   to decode for the **current** project (the failure map is pruned by `snapshot`, so this tracks the
   live project, not history).
2. `skipped_sources: Vec<String>` on **both** wire payloads (`RenderedFrameView`, `PreviewFrame`,
   `#[serde(default)]` so an older shell cannot break the UI), filled at all three production sites.
3. Threaded through the TS mirror (`native-preview-driver.ts` → `native-preview.ts`) and added to all
   three field manifests, so the contract tests pin it.
4. A **pure** classifier, `classifyPreviewRaster(frame)`, reports `degraded` with
   `media-source-unresolvable: <src>` when anything was skipped, `native` when nothing was, and
   `typescript` only when there is no frame at all. It is pure because its only caller is a React
   effect on a component this repo's test environment cannot mount.

**Mutation-tested both ways**: deleting the `missing.length === 0 → native` branch fails the negative
control ("a frame with nothing skipped is still native"); making the degraded branch report `native`
fails the positive test. Both restored byte-identical.

Two further gaps closed in the same pass:
- `NATIVE_PREVIEW_IMAGE_FIELDS` was **declared but asserted nowhere** — a constant claiming to be "the
  mirror's contract" with no test behind it. Now wired up.
- The readout painted each proof line with `truncate` (`nowrap` + ellipsis), which clips the **end** of
  the line — i.e. precisely the `blob:` src that makes the black monitor attributable. Lines now wrap
  (`break-all`), the popover is 340px, and a test bounds the map callback's body and asserts the line
  element is not truncated.
- `degraded` can never paint the summary dot green: `proofTone` returns `mixed` for it, and structurally
  a `degraded` path cannot satisfy "every surface is native".

### D9 — three surfaces recorded the DECISION, not the OUTCOME (the `SET_PLAYER_REF` class made invisible)

D8 fixed one surface. Auditing the other four for the same shape found that **three of the five
recording sites report an intent and can never retract it**, so any failure *after* the decision is
invisible. This is the mechanism that made the user's Track 3 (`invalid command: unknown variant
'SET_PLAYER_REF'`) so hard to see: if the transport had been exercised during that run, the table would
have said `native` while nothing native ran.

| Surface | How it overclaimed |
|---|---|
| `timeline.transport` | `recordExecution(…, "native", "intent:…")` ran at line 256, **before** the dispatch. A rejected IPC (`adoptResponse`'s `.catch`) only reached `console.error` — and that catch's own comment says *"I.3: never pretend it worked"*. |
| `timeline.audio` | Same early record. `ensureFreshBuffer()` returning `false` hit `if (!fresh) return;` and a rejected `play()` hit `.catch(reportAudioError)` — both left the verdict at `native`. |
| `preview.transport` | Keyed on `isNativeTransportDriving()`, which returns **`installed`** — "the driver is loaded", not "the seek landed". |

`live.playhead` was already honest (it records only when a native snapshot actually arrived, or when a
web tick was correctly suppressed by the latch) and was left alone. Its one nuance: a *forced* write
under native authority reports `native (forced-native-write, …)`, where the **reason string** is what
carries the distinction — so that reason is load-bearing, not decoration.

**The fix — record the attempt, then correct it to the outcome.** New `reviseExecution(surface, path,
reason)` updates the verdict **without incrementing `count`**, so one gesture stays one invocation.
Recording only at the outcome was rejected: a dispatch that never settles would then read as `unreached`,
which is indistinguishable from "you never pressed Play" — the exact confusion the proof module exists to
prevent. A revision is a no-op when the proof is off, and when no record exists (a verdict never made
cannot be revised, or `unreached` would collapse into "it ran").

A failed dispatch reports **`typescript`**, not a new variant: when the native leg fails the web path is
what actually ran, and the reason names the failure (`native-dispatch-failed`,
`native-invoke-unavailable`, `native-audio-dispatch-failed`, `native-buffer-unavailable`,
`native-{seek,step}-not-confirmed`, `native-{seek,step}-dispatch-failed`). That keeps `degraded` meaning
what its doc comment says — a **deliberate** stand-down (Lock 7) — rather than stretching it over
failures.

The two `preview.transport` reasons are **templates keyed on the gesture** (`native-${kind}-…`) rather
than four literals, because the record was extracted into its own module (see below); the per-gesture
spellings are asserted behaviourally there rather than by scanning source text.

Also fixed in passing: `driveNativeAudio`'s double-covered branch called `recordExecution` a **second**
time, so one gesture counted as two invocations and the count stopped meaning "how many times did this
surface run". It now revises.

**Mutation-tested both directions**, each restored byte-identical: making `reviseExecution` increment
(`count: prev.count + 1`) fails the two count assertions; dropping the `if (!prev) return;` guard fails
three (including "revision cannot invent a verdict for a surface that never ran").

**Testability note:** `setExecutionProofEnabled(true)` refuses outside the shell, so these semantics were
previously untestable. `getInternals()` checks `window.__TAURI_INTERNALS__` for exactly three functions,
so a `withFakeShell()` helper that installs a minimal stub makes the recorders' real behaviour testable —
no source-scanning needed for the count and guard invariants. Source-level assertions are kept only for
"each site names its own failure reasons".

### Track 2 Step 3 is now AUTOMATED, not a manual step

"Verify native execution ownership" used to require a human to open the shell, press Play, scrub and
step, then read the proof table. Two problems: it does not run after a refactor, and reading the table
only tells you the *decision* each surface made — which is what let D9 hide.

`tests/native-execution-ownership.test.ts` (5 tests) drives the **real** entry points against a fake
shell and asserts **outcomes**:

- **Every headlessly-drivable surface reports when the gestures are performed.** Play / seek / step are
  issued through `driveNativeTransport` and `driveNativeAudio`; the test asserts the commands actually
  reached Rust (`octavius_playback_play`, `octavius_playback_seek`, `octavius_audio_play`) and that
  `timeline.transport`, `timeline.audio` and `live.playhead` each report `native`. The `unreached` set is
  asserted **by name** to be exactly `player.preview-raster` (needs pixels) and `preview.transport`
  (React-owned), so a regression is legible rather than a count.
- **A rejected dispatch is reported as not native** (`native-dispatch-failed`, count stays 1) *and* the
  failure is still surfaced — the assertion that would have caught D9. Mutation-verified: reverting the
  `reviseExecution` call in `adoptResponse`'s `.catch` fails this test.
- **A command the shell cannot issue** (`invoke` resolving `null`) is reported as
  `native-invoke-unavailable`, not `native`. Mutation-verified.
- **Enabling the native preview requests a frame and publishes it.** `setNativePreviewEnabled(true)` →
  `refreshNativePreviewNow()` → `octavius_render_frame` → the mirror the monitor paints from, with
  `skipped_sources: []`. This is the "turning Native on while paused shows nothing until you press Play"
  path, proven end to end. The disabled direction is asserted too (no frame requested), and removing the
  `isEnabled()` gate in `refreshAt` fails it.

**The fake shell is a stub, not a mock of the code under test.** `isNativeShell()` is only "does
`window.__TAURI_INTERNALS__` exist with these three functions", so a router over the real command names
exercises the real routers, drivers, mirror and proof. `listenNativeEvent` needs exactly those three
functions, so the transport driver installs for real.

**Honest boundary — what this still does NOT prove:**
- **Pixels.** The frame is stubbed. That a real H.264 file reaches the rendered frame is covered by the
  Rust tests in `media_providers.rs`.
- **The React wiring of `preview.transport`.** The record itself is now headlessly tested (below), but the
  component that calls it still needs a GUI run to prove the gesture is wired to the button.
- **The real Tauri IPC boundary.** Argument names are still only checked by the probe described above.

### `preview.transport` — the last unproven surface, now tested

After D9, four of the five proof surfaces had automated coverage. `preview.transport` did not: its
`recordExecution` / `reviseExecution` calls lived inside `preview-transport.tsx`, a React component this
environment cannot mount. So the one surface whose verdict had just been fixed was still only checkable by
a human reading the popover — and a verdict that only a human ever reads is a verdict that silently rots.

**Why the obvious extraction was wrong.** Moving the whole gesture (dispatch *and* reporting) into a
module would move the `driveNativeTransport` / `driveNativeAudio` **call pair** out of the component, and
`transport-entrypoint-parity-contract.test.ts` enforces those two are called in equal numbers *per file*.
So only the **reporting** moved:

- **new** `src/features/editor/player/preview-transport-proof.ts` — `notePreviewTransport(kind,
  nativeDriving, settled)`.
- `preview-transport.tsx` still issues both commands (counts unchanged: 3 and 3) and now routes its
  verdict through the module. **Nothing about which command is sent, or when, changed.**

**A hole found while writing the contract.** `notePreviewTransport` takes an arbitrary promise, so its
contract must be **total**. Today's caller (`driveNativeTransport`) never rejects — it converts failures
to `null` — but a future caller might, and an escaping rejection would *both* mis-report the gesture as
`native` *and* raise an unhandled rejection from a diagnostic that is meant to be inert. Both settlements
are now handled, with distinct reasons, matching the convention already used by the transport driver.

**Mutation-verified, 5 mutations, each revert byte-identical:** removing the outcome correction → 4 reds;
stop threading `kind` into the reason → 1 red; `record` instead of `revise` on correction → 1 red (the
count assertion); dropping the `if (!nativeDriving) return` guard → 1 red; dropping the rejection handler
→ 2 reds.

**A false red that pointed at the wrong code, found by mutating.** Under two of those mutations the suite
reported a red in a *different* test ("does not revise when the web path drove the gesture") which passes
in isolation under the same mutation. Cause: the rejection test deliberately hands the module a REJECTED
promise; when the code under test drops its rejection handler that rejection becomes unhandled, and node
attributes it to whichever test is running when it notices — the next one. Fixed in the harness rather
than by reordering tests: `withProofOnAsync` drains one macrotask **before** teardown, so a stray
settlement lands inside the test that created it. That mutation went from 3 reds (1 misleading) to 2
targeted reds.


### Three flaky tests were making full-suite sweeps report false reds

`tests/background-scheduler.test.ts` → *"priority ordering — higher priority runs first"* failed under
the full suite (expected `[70,50,10]`, got `[70,50]`) while passing **6/6 in isolation**. Root cause: it
fired **one** idle callback and asserted all three jobs drained, but the scheduler yields once its slice
budget (`maxSliceMs: 5`) is spent — and under load the process is descheduled between jobs, so only two
fit and the third stayed queued for an idle callback the mock never auto-fires. The test asserted a
**host** property (how many jobs fit in 5 ms) while being named for a **scheduler** property (ordering).

The shared mechanism is worth naming, because it caused all three: **the mocked idle callback is
`(deadline) => { void this.onIdle(deadline); }`, so `await idleCallbacks[0](…)` does NOT await the
drain.** Any test that then waits a fixed `tick(N)` and asserts state the drain produces is racing it.

| Test | Fixed sleep that raced | Observable it should have waited for |
|---|---|---|
| `priority ordering — higher priority runs first` | `tick(20)` then `deepEqual(order, [70,50,10])` | queue drained (`scheduler.size === 0`) |
| `emergency brake — fires on threshold breach and auto-resumes` | `tick(10)` then `isPaused === true` | the brake state itself |
| `interaction pause — pauses within one slice and resumes` | `tick(20)` then `ran.length === 2` | queue drained (`ran.length === 2`) |

All three now drain **bounded by the queue, not by a round count** — a fixed round count is the same
wall-clock assumption in a different hat, and a first attempt at exactly that still failed once. The
guard (`Date.now() + 5_000`) exists only so a genuine stall fails loudly instead of hanging the suite.
A `waitFor(pred, what)` helper polls the observable for the brake case.

**Mutation-tested:** flipping the sort comparator (`b.priority - a.priority` → `a.priority - b.priority`)
still fails `priority ordering`, so the drain loop did not weaken the assertion. Verified by **16
consecutive sequential green runs** and then under **4 concurrent full suites** (the condition that
originally reproduced it) — a single green run proves nothing about a timing test.

#### Two tests remain load-sensitive BY DESIGN — do not "fix" them

Under 4 concurrent full suites, these still fail:

- `cold start — no task >100ms during idle prep (budget respected)`
- `filterActiveClips: large input, must be O(N+M)`

Both assert **wall-clock performance as their entire purpose** — a latency budget and an algorithmic
complexity bound respectively. They cannot be made load-proof without ceasing to measure what they exist
to measure, and they pass in the supported configuration (one suite at a time). **Do not run multiple
full suites concurrently and treat the result as a defect.** If a red ever appears in a normal
sequential run, that is the signal to act on.

This matters beyond one test: a suite that goes red at random cannot be used as evidence, which is the
same failure of trust as D8 — a false signal from a mechanism whose whole job is to be believed.

## Gates status (Phase 10, re-measured 2026-09-20 after the fixes above)

- `node verify/bridge-wiring-gate.mjs`: **PASS** — 97 variants, 69/69 commands, 59 callers, 57 surfaces
- `cargo test -p octavius-app --lib`: **PASS** — 194 tests (incl. `changed_slices` 7, `preview_default` 3, new `media_ops` size/path tests)
- `cargo test -p octavius-media --lib`: **PASS** — 14 tests (incl. `source` 6)
- `cargo test -p octavius-app -p octavius-media` (all targets): **PASS** — 226 tests, 0 failed
- `cargo test --lib` (apps/desktop/src-tauri): **PASS** — **62** tests (incl. `media_providers` **13**)
- TS native bridge subset (`native-*.test.ts` + facade/content-driver/transport-entrypoint/timeline/media contracts): **PASS** — **305/305**
- TS full suite (`tests/*.test.ts`): **PASS** — **1667 tests, 1654 pass, 0 fail, 13 skipped**
- `cargo fmt --check` (octavius-app, octavius-media): **PASS**
- `cargo fmt --check` (apps/desktop/src-tauri): `media_providers.rs` **clean**; the **24** remaining diffs are all in `lib.rs` and pre-date this work. Do **not** run `cargo fmt` crate-wide — it would rewrite all 24.
- `tsc --noEmit`: **79 pre-existing errors**, confined to `tests/ai-new-tools.test.ts` (47), `tests/ai-control.test.ts` (12), `scripts/cert/native-cert.ts` (10), `tests/curve-evaluator.test.ts` (4), `tests/render-loop-hygiene.test.ts` (2) and 4 × 1 in `scripts/w1-*.ts` — test-typing / `allowImportingTsExtensions` / regex-target config issues. **Zero** in any file this work touched.
- `cargo clippy -D warnings`: **NOT CLEAN — pre-existing only.** All findings are in `octavius-core` and a pre-existing doc comment in `octavius-media/src/lib.rs`; zero findings in any file this work created or edited. Clippy was already red before these changes and is tracked separately.
- `cargo fmt --check -p ner-decoder`: pre-existing diff in `tests/tool_resolution_test.rs` (untouched file).
- **Do not run `biome format --write` on this repo.** `apps/editor-ui/biome.json` is configured for **tabs** while the source tree uses **spaces**, so formatting churns thousands of unrelated lines. Match the surrounding file's existing style by hand instead.

### Media ingest (native opt-in)

| Surface | Status |
|---|---|
| `octavius_probe_media` / `octavius_import_media` → real size + MIME + absolute path | ✅ wired, tested |
| `resolve_media_source` — the ONE interpretation of `details.src` | ✅ wired, tested (6 cases) |
| `MediaProviderCache` → `render_monitor_with_providers` (both render paths) | ✅ wired, tested |
| IMAGE clip reaching the rendered frame | ✅ proven end-to-end (`a_real_file_reaches_the_rendered_frame`) |
| **VIDEO clip reaching the rendered frame** | ✅ proven end-to-end (`a_real_video_file_reaches_the_rendered_frame`, `a_video_provider_seeks_to_the_requested_time`) — real H.264 fixture, not a synthetic image |
| `blob:` src (old web-imported clips) | ⚠️ reported unresolvable, renders transparent — and now **attributed in the UI** via `degraded` (see D8) |
| The render says *which* sources it skipped (`skipped_sources`) | ✅ wired end-to-end: cache → both wire payloads → TS mirror → `classifyPreviewRaster` → readout |

The video row matters because video and image take *different* provider paths
(`VideoProvider::open_blocking` → ffmpeg CLI decode vs `ImageProvider`'s in-memory decode). An
image-only test would have left the path M1–M6 actually exercise unproven. The three video tests run
against `verify/parity/media/clip.mp4` and **require ffmpeg**; `require_ffmpeg()` panics rather than
skipping, so a machine without ffmpeg cannot report a green native video preview.

### Ledger trust warning

The previous session's memory file asserted a green suite that did not compile.
**Treat any unverified claim in this project's ledger as unproven**; every
statement in this section was produced by running the command.

### Still open (needs a human at the keyboard)

- Manual tests M1–M6 (import shows real metadata → drag to timeline → native
  preview shows video → play → seek → second asset). Not automatable here.
  **Narrowed twice:** the *decode* half of M3 ("native preview shows video") is now proven
  automatically for a real H.264 file including time-accurate seeking; and the *transport* half of
  Step 3 (does a gesture reach native, and is the outcome reported honestly?) is now automated by
  `native-execution-ownership.test.ts`. What still needs a human is what only a human can see: that the
  **toggle, the panel row and the timeline all present it**, and that the **pixels** are the user's media.
- **Every proof surface now has automated coverage, but `preview.transport`'s React wiring does not.**
  The record was extracted into `preview-transport-proof.ts` and its three branches (decision, empty
  response, rejection) are asserted headlessly. What a GUI run must still confirm is only the *wiring*:
  that the scrub and the step button actually reach `notePreviewTransport` with the right `kind`. See the
  extraction section above.
- **A clip imported via the OLD web path carries a `blob:` src, which Rust
  honestly reports as unresolvable** (`[native-preview] media source unavailable`).
  It will render black under native preview until it is re-imported through
  native import or a blob→file migration path exists. This is the documented
  degradation (Lock 7), not a silent failure — but it means the user's existing
  test project needs re-import to exercise M3.
  **Status (2026-09-20): the degradation is now visible in-app.** The execution readout reports
  `player.preview-raster: degraded (media-source-unresolvable: blob:…, n=…)` instead of the
  false-green `native` (D8), so a black monitor is attributable without opening the console. What is
  still missing is a *user-facing* banner on the monitor itself; the readout is a diagnostic surface,
  so a user who does not know to open it still sees only black. Deliberately left to the product
  decision below rather than guessed at.
- **The M1 blob-vs-native decision is still open** (see the top of this file): either re-import
  through native import, or build a blob→file migration path. Nothing in this session chose for you.
- Lock 6 flip (`PREVIEW_DEFAULT`) remains correctly gated by
  `PROOF_RECORDED = false`.

---

## 2026-09-20 (session 2) — Target A (black native preview) & Target B (multi-effect orientation) root causes fixed

### Target A — the native monitor was black and all five proof surfaces read `unreached`
Two independent defects, both now fixed and guarded:

1. **`store/upload-store.ts` bypassed the ONE dispatch facade (Lock 1).** `addFileToTimeline`,
   `addVideoWithAudioExtraction`, and `ensurePairedAudioTrack` dispatched `ADD_TRACK` / `ADD_CLIP` /
   `UPDATE_CLIP` / `UPDATE_TRACK` / `LINK_CLIPS` / `SET_SELECTION` straight to `engineStore` with **no
   native leg**. The optimistic local leg painted the clip in the web UI, so the bug was invisible until
   native preview was ON; Rust never received the lane or the clip, so its monitor stayed black. **Fix:**
   route those through `dispatchEditorCommands` / `dispatchEditorCommand` (local leg unchanged; native
   mirror now runs). **Guard:** `verify/upload-store-facade-gate.mjs` fails on a bare
   `engineStore.dispatch(addTrack(` / `addClip(` in upload-store.ts. Media-library commands
   (uploads/folders/assets/modal) are a deliberately separate routing category — do not force-route them
   without checking Rust models that command.
2. **Rust `AddTrack` wire shape.** It was the newtype `AddTrack(Track)`; TS `addTrack` sends
   `payload:{ track }` and the TS reducer reads `command.payload.track` (frozen reference). Serde rejected
   every `ADD_TRACK` with `missing field \`id\`` — so even a correctly-routed lane was declined natively.
   **Fix:** named-field `AddTrack { track: Track }` (like `AddClip { clip, trackId }`). **Guard:** Rust test
   `the_ts_facade_payload_shapes_deserialize` builds literal TS-shaped JSON and asserts it deserializes +
   round-trips.

**Why `unreached` for all five:** the proof records on *invocation*; `unreached` = the handler was never
*called*. The native gesture was never reachable for this clip (facade bypass + serde reject), so no
gated site ran. That is **unexercised**, not "broken" — do NOT make the proof say `native` to paper over it.

### Target B — adding a second effect turned the clip upside down
Root cause: the Y-flip lived in the shared vertex shader and ran on **every** chain pass. DOM source is
uploaded with `UNPACK_FLIP_Y_WEBGL` false (top row at v=0), so the flip is correct only at pass 0; each
later pass samples a ping-pong FBO already stored pre-flipped, so flipping again alternates orientation
with the effect count (1 right, 2 upside down, 3 right). **Fix:** flip is now a `u_flipY` uniform set by
the pure `flipYForPass(i)` = `1` only at pass 0 (exported from `gpu-video-wrapper.tsx`). Also added
`v_quadCoord` (stable, unflipped output coord) so the ASC CDL mask maths is pass-independent, and fixed
backticks inside GLSL template-literal comments that broke `tsc`. **Guard:** `tests/effect-chain-flip-parity.test.ts`
(5 tests) asserts orientation is invariant in effect count and identical for same/mixed kind.

### Verification
- Rust: `octavius-core` 157, `octavius-app` 194, `octavius-media` 15, `octavius-playback` 80,
  `octavius-tauri-shell` 63 — all green.
- TS: `effect-multipass-chain` 14, `effect-chain-flip-parity` 5, `native-command-scope-contract` /
  `native-execution-proof` / `render-loop-hygiene` / `gpu-pipeline-parity` / `flip-tracks-contract` 52
  combined — all green. Both gates (`bridge-wiring-gate`, `upload-store-facade-gate`) PASS.
- `tsc --noEmit` on the two changed files clean. The 79 repo-wide `tsc` errors are pre-existing in
  `scripts/` + `tests/ai-control.test.ts` (missing `canvas` module, unrelated type mismatches) — not in
  touched files.

### Still needs a human (unchanged)
Actual GUI pixel run; M1–M6 manual matrix; the Phase 2 A / A+B / A+B+C / A+A / A+B / B+B / A+B+A effect
matrix (the parity *test* covers pass-count-independent orientation for 1–8 effects, but the user asked
for the live GUI matrix); M1 blob-vs-native decision. Lock 6 flip stays GATED (`PROOF_RECORDED = false`).

