# Native Parity Memory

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
| Media ingest | TS (blob/OPFS) | TS | — | owns path |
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
- **Still needed before the flip**: run GATE 2 (`verify/capture-preview.mjs`,
  real WebView + GPU) and record PASS, then set `PROOF_RECORDED = true`.

### Product decision (2026-09-20): the flip stays GATED

Deliberately reviewed and confirmed by the user, not left pending by omission:

- **Decision**: keep `PREVIEW_DEFAULT = Migration`. Do NOT flip the preview default
  ahead of the GATE 2 evidence.
- **Why**: Lock 6 requires the flip be "an explicit Phase 4/10 exit condition, not a
  silent default change". §E's result columns in
  `apps/desktop/MANUAL_TEST_CHECKLIST.md` are still EMPTY, and §E18 states plainly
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

## Lock 6 preview default policy (closed 2026-09-20)

- Owner: `rust/engine/crates/octavius-app/src/preview_default.rs` — the SINGLE
  place that answers "does the native preview default ON in this build?".
- Current state: `PreviewDefault::Migration` (preview off by default, toggle is
  the opt-in). The proof gate (`verify/capture-preview.mjs` over a real WebView +
  GPU) is protocol-ready but **NOT RUN** — see `verify/parity/PARITY_REPORT.md`
  §GATE 2 — so the flip is correctly withheld.
- The flip is one line + a recorded proof: change `PREVIEW_DEFAULT` and set
  `PROOF_RECORDED = true` together. A Rust test
  (`the_default_never_outruns_the_recorded_proof`) FAILS if the default becomes
  authoritative while the proof is unrecorded — the silent-default mistake Lock 6
  forbids.
- UI adopts, never assumes: `adoptNativePreviewDefault()` in
  `native-preview-driver.ts` reads the shell's answer on mount, so a future flip
  needs no UI change. `PreviewConfig::default()` in `lib.rs` now delegates to the
  policy instead of a literal `false`.

## Gates status (Phase 10)

- `node verify/bridge-wiring-gate.mjs`: PASS — 97 variants, 69/69 commands, 59 callers, 57 surfaces (re-measured 2026-09-20)
- `cargo test -p octavius-app`: PASS (incl. new `changed_slices` 6, `preview_default` 3, `lock8_effects_boundary` 3)
- `cargo check` (apps/desktop/src-tauri): PASS
- New TS contract tests: `native-authority-contract` 5, `editor-dispatch-facade-contract` 11 (+4 Lock 2), `native-revision-mirror-contract` 4 (Lock 3), `native-preview-driver-contract` 17 (+4 Lock 6)
- Manual cold-open→edit→play→scrub→save→reload: still recommended before Phase 11 unpark
