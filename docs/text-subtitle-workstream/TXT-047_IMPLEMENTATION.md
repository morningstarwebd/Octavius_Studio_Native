# TXT-047 — Native synchronization (verification; GUI leg blocked)

Baseline `f462f3cac546` (ledger 377); freeze identity `50c6d979419a`.

## Chain traced (all present and correctly wired)

UI dispatch → `bridge/dispatch-facade.ts` forwards via content router
(`octavius_dispatch`, single literal site) → Rust store applies →
shell publishes `octavius://project-changed {revision, changed}` →
`native-revision-mirror.ts` (monotonic watermark) →
`editor.tsx:178` subscription → `noteNativeProjectRevision`
(debounced leading-drag + trailing-final refresh, rev-keyed) →
scrubber (`native-preview-scrub.ts`): dedup **only** when rev>0 and
(playhead, rev, size, interactive) identical; seeks/transports
always render interfering no-ops excluded.

## Findings

1. **No freshness defect in the dedup/revision design.** Trailing
   skip for already-rendered revisions is pinned intended behaviour
   (`native-preview-revision-contract.test.ts:143-195`, re-verified
   passing). Changing it would break the pinned contract and needs
   a product decision — not taken here.
2. **TXT-035 stale B1 frame explained by fixture method, not sync:**
   a raw `localStorage` seed bypasses the dispatch facade and Rust
   authority; the shell snapshot correctly kept its prior project.
   UI-originated edits take the facade path above by construction.
3. **GUI re-qualification BLOCKED (exact blocker):** panel tab
   switching is inert in the current shared-tree build (concurrent
   session layout edits, 21:09; hit-testing correct, programmatic
   `.click()` also ineffective — TXT-045 evidence). The deterministic
   B1 monitor fixture (TXT-041 R10) requires panel interaction;
   store-direct dispatch bypasses the facade and would not test the
   sync path. GUI leg therefore **NOT TESTED** this slice — to be
   re-run when the concurrent layout work lands.

## Evidence

- New `tests/txt047-native-sync.test.ts` (wiring invariants +
  refresher dedup behaviour) + revision-contract/gesture/drag
  suites: **26/26 pass**.
- No source changes (test-only slice); golden/Rust untouched.
