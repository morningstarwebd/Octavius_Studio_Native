# Wave 1 Final Acceptance Report

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · **Verdict: PARTIAL PASS**

## 1. Delivered in this programme

- **Ownership transfer recorded** with per-file Git status and SHA-256, authorized by the coordinator.
- **Parity runner fenced mode** - receipts, fences and undo fences now flow from the real `dispatch_fenced` path.
- **Identity scenario executed** in the parity harness: client temporary ids → authoritative mappings → move → delete → undo → redo → hydration, all matched.
- **144-operation state parity** across 8 rates still passes.
- **Wave 0 shell corrections:** save-copy envelope helper, decoder site assertion, scene-FPS contract, content-vs-viewport duration. Shell baseline moved from 8 failures to 1.
- **Transfer reconciliation:** autonomous programme claims checked against source (14 verified), D-22 refuted, persistence contradiction resolved.

## 2. Not delivered

| Item | Status |
|---|---|
| CMD-01 exhaustive command descriptor | Not implemented |
| TIME-01 caller migration to one source-time map | Not implemented |
| HIST-01 per-command history policy | Not implemented |
| KEYFRAME-01 golden corpus / unification | Not implemented |
| PA-08, PA-10, PA-12 | Not implemented |
| Cross-dissolve root cause | Not established |
| Live WebView2 and clean-machine qualification | Environment-blocked |

## 3. Current measured state

```
octavius-tauri-shell --lib   1,357 passed / 1 failed / 2 ignored   (only cross-dissolve)
octavius-core --lib         341/341
octavius-app --lib          294/294 (1 ignored)
octavius-vcs three-rep        4/4
track_chain_test             6/6 serialized
timeline parity            144 ops × 8 rates + identity scenario  PASS
tsc --noEmit                exit 0
```

## 4. Honest assessment

The architecture is coherent and the automated foundation is substantially green. The remaining Wave 1 work is real and large: a complete command policy catalogue, a single time mapping across three languages' consumers, a keyframe corpus, and the remaining harness assertions. None of it requires a redesign; all of it requires careful, individually verified changes.

The cross-dissolve test remains the one unexplained shell failure. It must be investigated with captured frames and a reference equation - not by adjusting the tolerance.

## 5. Recommended next steps (in order)

1. Classify the common command universe and add clipboard/speed/reverse/merged to the harness (PA-12), then PA-08 field assertions.
1. Write the exhaustive `CommandSemantics` table (CMD-01) with no wildcard default.
2. Migrate `source_at_ms` and the TS overwrite mapping to `time_convert` with the shared golden matrix (TIME-01).
3. Derive the per-command history policy from CMD-01 (HIST-01).
4. Build the keyframe golden corpus before touching the samplers (KEYFRAME-01).
5. Cross-dissolve investigation with frame capture.
6. Then runtime and release qualification.

## 6. Release position

**NO-GO for release.** No production build, packaging or deployment was performed. VCS remains disabled by product decision. Nothing was staged, committed or pushed.
