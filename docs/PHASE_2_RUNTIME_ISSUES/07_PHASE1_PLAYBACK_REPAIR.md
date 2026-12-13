# Phase 1 — Playback Transport & Preroll Repair (Issue #1)

Date: 2026-12-12. Investigator/implementer: OpenCode.
Baseline revision: `188b9d771` (codex/phase2b-color-matte, code = Phase 2B `9b3701d`, incl. 2A `a7fca5f9d`).
Final revision: `4eff921754a05b13cf65c529a52372692a7a6ec0`
(`fix(playback): pending-aware transport intent and preroll latency logging`).
This report is committed separately on top of the fix commit.

## Confirmed root cause(s)

1. **Silent pending window (UI truth gap).** Native `transport_play_checked`
   (`state/transport.rs:89-184`) arms preroll and returns `playing:false` by design;
   promotion happens in the playback clock on frame-ready or the 500 ms
   `PREROLL_MAX_WAIT` (`state/core.rs:34`, `playback_clock.rs:169-229`).
   During that window both transport buttons rendered an idle Play icon with no
   pending/buffering indication, so legitimate anticipation time read as
   "nothing happened" (Codex live trial: 746 ms / 1,302 ms intermediate states).
2. **Audio leg bypass of pending-aware intent.** `preview-transport.tsx` audio leg
   branched on store `isPlaying` only (`isPlaying ? pause : play`). Inside the
   preroll window that sends audio-play while the (driver-corrected) transport
   toggle sends pause — split intent across legs.
3. **No latency attribution.** Promotions and pause-cancels of armed prerolls
   emitted no elapsed-time logs, so gesture→playing delay could not be split
   into native segments from logs.

## Previously suspected causes — disposition

- **Preroll lost wakeup: already fixed before this baseline.** Verified in current
  code: generation-snapshot-first ordering (`playback_clock.rs:283-305`), edit
  retarget split + history-restore path (`state/core.rs:778-821`,
  `promote_playback_preroll` identity check `:751-761`). Matches
  `PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md` §5/§7.3/§7.7 (FIXED 2026-12-01).
  No new lost-wakeup reproduction in this phase's test campaign (below).
- **Second Play during preroll swallowing intent: handled by pre-existing PRA-06 logic.**
  Native returns paused snapshot while armed (`transport.rs:118-120`); frontend
  driver converts toggle→pause while `nativePlayPending`
  (`native-transport-driver.ts:482-484`); header Space/button are pending-aware
  (`header.tsx:578,763`). Native pause clears the arm (`transport.rs:301`).
  This phase pins that behaviour with new tests (below) rather than changing it.
- **Decode-timeout stalls causing dropped commands:** not supported by Codex's
  measured trial (0 decode timeouts in `tauri-codex-issue1.log`, independently
  re-verified). A separate earlier session did log a 4.6 s paused-still decode
  (4K software path) — pipeline saturation is real but was not correlated with
  a specific lost command. **Remains unresolved as a latency contributor.**
- **Keyboard focus guard:** Space is correctly suppressed in text inputs/overlays
  and Source panel (`surface-shortcut-guard.ts:47-61`). In the first Phase 1
  desktop session, user space presses after seeking produced **zero** native
  transport logs (only 2 seeks logged) — consistent with presses landing in a
  text-target focus or being consumed frontend-side. Not separately proven;
  see Runtime evidence.

## State machine — before / after

Before: Paused --Play--> [preroll armed, UI shows Play, silent] --promote(≤500ms+frame)--> Playing.
Toggle inside window: frontend latch already converted to Pause; Program Monitor
audio leg diverged (play). No pending indication anywhere.

After: Paused --Play--> [preroll armed, UI shows buffering spinner + "Buffering
playback" label on Monitor and timeline buttons] --promote--> Playing (Pause icon).
Any toggle inside window (button/Space) = cancel pending start on **both** legs
(transport pause clears arm natively; audio pause paired). Promotion remains
identity-checked; a pause-cancelled arm can never promote (stale-promote no-op test).

## Exact files changed (fix commit 4eff92175, 8 files, +212/−16)

- `apps/desktop/src-tauri/src/state/core.rs` — promote log with `elapsed_ms` since arm.
- `apps/desktop/src-tauri/src/state/transport.rs` — pause-cancelled-armed-preroll log with arm age.
- `apps/desktop/src-tauri/src/tests/worker_clock_tests.rs` — 3 new tests (below).
- `apps/editor-ui/src/features/editor/player/native-transport-driver.ts` —
  `subscribeNativePlayPending` + central `setNativePlayPending` (all latch writes routed
  through it); intent/applied pvLog timestamps (`t=`, `intent_age_ms=`).
- `apps/editor-ui/src/features/editor/scene/preview-transport.tsx` — pending subscription;
  buffering spinner + label; toggle **and audio leg** branch on `isPlaying || playPending`.
- `apps/editor-ui/src/features/editor/timeline/header.tsx` — pending subscription;
  header button pending title + pulsing icon.
- `apps/editor-ui/tests/native-transport-driver-contract.test.ts` — subscription + surface tests.
- `apps/editor-ui/tests/transport-entrypoint-parity-contract.test.ts` — marker updated to
  pending-aware call; handler must include `isPlaying || playPending`.

Note: `native-transport-driver.ts` (628 lines pre-change), `header.tsx` (1,023),
`transport.rs` (931) were already over the 400-line guideline before this phase;
additions are small and local. No splits performed (scope discipline).

## Tests added and results

New Rust (`worker_clock_tests`):
- `rapid_play_pause_play_preroll_keeps_only_latest_intent_p1` — Play→Pause→Play: pause
  clears arm, second play re-arms, promotion of latest intent plays.
- `second_play_during_preroll_keeps_single_arm_p1` — redundant Play keeps one arm,
  same deadline/identity, promotes exactly once.
- `stale_promote_after_pause_does_not_start_playback_p1` — promote with pre-pause
  identity after cancel is a no-op; stays paused.

New frontend (`native-transport-driver-contract.test.ts`):
- subscription notifies `[true, false]` on latch set/release;
- preview-transport surface pending-aware (source contract);
- header surface labels pending (source contract).
Existing PRA-06 tests (toggle-during-preroll routes pause, refused-play latch,
header/timeline-events pending predicates) retained and passing.

Results (this machine, current source):
- Frontend: driver-contract **47/47**; parity **8/8** (after marker update);
  native-transport-contract **22/22**; historical-transport **4/4**;
  native-preview-scrub **39/39**.
- Rust: `worker_clock` **49/49**, `transport_tests` **38/38**, `preview_pipeline` **94/94**.
- TypeScript: `pnpm typecheck` exit 0. Production webpack build exit 0
  (compiled 66 s, TS 62 s; BUILD_ID `xp_e5NIBa38TI8ZvI48Qo`).

## Runtime verification procedure and evidence

Recipe: production build (above) served by `next start` on 3212 via
`tauri dev` + diag config (identifier `studio.octavius.editor.phase2diag20261212`),
isolated APPDATA/LOCALAPPDATA/TEMP/WEBVIEW2 under
`C:\Users\jishu\.codex\diagnostics\octavius-phase2-20261212`, GStreamer/libclang/cargo
PATH fixes, `OCTAVIUS_HWACCEL=none`. Logs: `tauri-phase1.log` (session 1),
`tauri-phase1c.log` (session 2). Original UAT project/cache never opened.

Session 1 observations (user-driven, 4K `303976.mp4` timeline):
- Normal single presses: playback started (user: "working, a bit slow… better than previous").
- After ruler seek to 9.82 s, repeated Space (5–6×) produced **no native transport
  log lines** (only the 2 seeks logged) — presses never reached native transport
  handlers in that window. One paused-still decode took 4.6 s (`fetch_us=4600041`).

Session 2 (controlled single presses after ruler click): user reported
"It's fine now" for normal play/pause. App closed cleanly (shutdown_diag).
No arm/promote log lines were captured in either session's logs, so the new
native elapsed logs did not fire in captured form — see Latency below.

## Measured latency breakdown

| Segment | Evidence | Value |
|---|---|---|
| Preroll arm → promotion | Code (500 ms bound) + Codex live trial 746 ms total click→Pause-label | ≤500 ms native bound; total observed 746 ms |
| Pause preparation (Space→label) | Codex live trial | 1,302 ms intermediate state (cause split unmeasured) |
| Paused-still 4K decode (session 1) | Native log `fetch_us=4600041` | 4.6 s (one-off, software path) |
| Frontend intent→applied | New `intent_age_ms` pvLog instrumentation | Added; **not yet captured** in a desktop session (console-side) |
| Native promote elapsed | New `preroll promoted elapsed_ms` log | Added; **not yet captured** (no promote lines in session logs) |

Honest status: instrumentation is in place and transition-only, but a clean
promote-elapsed sample was not obtained in the two short user sessions.
The >500 ms remainder (frame delivery + adoption + audio start) is therefore
attributed by construction, not yet by captured numbers.

## Remaining risks and limitations

- Multi-press after seek still feels unresponsive: by-design toggle semantics
  (each press alternates intent) + possible text-focus Space suppression +
  slow 4K software decode. Needs a dedicated session with focus state recorded
  per press to separate guard effects from transport effects. **Not declared fixed.**
- Pending spinner duration on 4K software decode can still reach the 500 ms
  forced bound; hardware-accel path unmeasured (diag forced `none`).
- Lost-wakeup class: fixed pre-baseline; regression tests pass, but no new
  120-attempt startup matrix was run in this phase.
- Desktop verification used dev shell + production frontend (`next start`),
  not the installed bundle. Gate 3 (installed-build) still outstanding per programme.

## Acceptance criteria — explicit status

| Criterion | Status |
|---|---|
| Confirmed transport-state behavior during preroll | ✅ Code-traced + pinned by tests (arm/pause/promote/stale-promote) |
| Regression tests for rapid/repeated commands | ✅ 3 Rust + 3 frontend added; suites green (above) |
| No swallowed Pause intent | ✅ Native pause clears arm; frontend toggle/audio legs pending-aware; tests pin both |
| No reproduced lost-wakeup failure in defined campaign | ✅ worker_clock 49/49 incl. boundary-interleaving tests (pre-existing fix verified present) |
| Measured latency breakdown | ⚠️ **Partial** — instrumentation added; clean desktop capture of promote elapsed not yet obtained; Codex trial totals (746/1,302 ms) retained |
| Desktop playback/pause/resume/seek/end-of-sequence | ⚠️ User-confirmed working for normal single-press use; seek+rapid-press pain documented above, not declared fixed |
| Evidence tied to exact revision/build | ✅ Baseline `188b9d771` → fix `4eff92175`, BUILD_ID `xp_e5NIBa38TI8ZvI48Qo`, this report |

Issue #1 is **not** declared fully production-qualified. The pending-intent and
visibility defects are repaired and test-pinned; residual latency-after-seek
remains open for a focused follow-up session. Stop here per programme — Issue #3 next, on approval.

**Post-report hash check (2026-12-12 22:39):** Original UAT project still
`8814C4F0…` ✅. Real shared-cache index changed again: `76E6B29F…` → `86B53FCD…`
(same size 577,996 bytes, written 22:35:54). Correlation: a non-diagnostic
`octavius-tauri-shell` instance (pid 26892, started 22:35:50, not launched by
this phase's diag recipe) wrote the real index 4 s after start. The diag runs
in this phase wrote only the diag index (7,185 bytes at 22:29:53). Current real
cache baseline is therefore `86B53FCD58FC6CA7C422BD11DAD40DF5494F7DEB06554013E79134E88E4A3BEA`.
Also note: the user's "fine now" desktop confirmation may have been given partly
on that non-diagnostic instance rather than the fixed diag build (started
22:35:50); treat desktop evidence accordingly — session 1 (fixed diag build)
remains the primary runtime evidence for this fix.
