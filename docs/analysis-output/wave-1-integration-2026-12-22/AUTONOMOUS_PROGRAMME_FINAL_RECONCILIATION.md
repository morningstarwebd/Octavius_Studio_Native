# Autonomous Programme - Final Reconciliation

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · **Branch:** `production-readiness`
**Method:** the programme's six reports were read, then each major claim was re-checked against the current working tree. Source is evidence; reports are claims.

## 1. Delivered work verified in source

| Claim | Verified evidence | Status |
|---|---|---|
| Id mapping with client temporary ids | `dispatch_fenced.rs:56-72` (`IdMapping`, `EntityKind`), `:330-357` (split mapping), unit test `:584` | VERIFIED |
| Atomic delete request | `reducer/clips.rs:8-11` - returns false if the request is empty or any id is missing | VERIFIED |
| Receipt idempotency | `dispatch_fenced.rs:202-210` - stored receipt replay, `IdReused` on payload mismatch | VERIFIED |
| Batch undo/redo guards | `dispatch.rs:596-610`, tests `:2256-2257` | VERIFIED |
| Hidden-track gate | `clip_eval.rs:153-156` | VERIFIED |
| Compound clip expansion | `render-graph/src/builder.rs:1135-1149` | VERIFIED |
| Opacity applied once | `builder.rs:319-325,344` | VERIFIED |
| Oversized frame admission | `preview_loop/delivery.rs:11-16,357` | VERIFIED |
| Ripple lock validation / flag preservation / history quarantine | `trim.rs:213-227`, `planner.rs:554-555`, `history.rs:732-739` | VERIFIED |
| Sequence output patterns | `runtime/src/native_config.rs:39-51`, test `:85-92` | VERIFIED |
| Bootstrap integrity | `bootstrap/src/install.rs:9-27` (size cap + SHA-256) | VERIFIED |
| Ctrl+S saves the project | `navbar.tsx:109-116` | VERIFIED |
| Graceful exit wiring | `app.rs:709-711` `ExitRequested` + `prevent_exit`, `:720,749` preview shutdown, `:729` recovery shutdown | VERIFIED |
| WorkerSupervisor | `process_lifecycle.rs:175+` with admission, survivors, `WouldBlockRuntime` tests | VERIFIED |
| Leased blob registry | `octavius-media/src/blob_registry.rs` exists (untracked new file) | EXISTS - not exercised by me |
| Time conversion module | `octavius-core/src/time_convert.rs` exists (untracked new file) | EXISTS - not line-audited |

## 2. Test-result discrepancies

The programme's own documents disagree with each other:

- `POST_UNIFICATION_QUALIFICATION_REPORT.md`: **NO-GO**, 19 failures (5 TS, 5 audio, 8 shell, 1 text-shadow).
- `FINAL_ACCEPTANCE_REPORT.md`: **CONDITIONAL PASS** after fixes.

Both are consistent if the fixes landed after the qualification report. Independent runs in this session:

| Suite | Result |
|---|---|
| `octavius-core --lib` | 341/341 |
| `octavius-app --lib` | 294/294 (1 ignored) |
| `octavius-vcs three_representation` | 4/4 |
| `octavius-playback track_chain` (serialized) | 6/6 |
| `octavius-tauri-shell --lib` | **1,357 passed; 1 failed; 2 ignored** |

## 3. The eight shell failures

Seven now pass after the Wave 0 corrections in this programme (save-copy envelope helper, decoder site assertion, scene-FPS contract, content-duration separation). One remains:

- `a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` - residual **17.468** against the asserted two-layer law with tolerance `< 2.0` (the earlier qualification recorded 17.539; the small change is not yet explained and may indicate a fixture or timing difference). Cause NOT established.

## 4. Was the final source tested after modification?

My final shell run (1,357/1,358) was executed after the last source change in this programme (the worker-clock fixture). The programme's own final report was written before later external changes; its suite counts are therefore historical and are not treated as current.

## 5. Verdict

The programme's core claims are substantially true in source. The two open discrepancies are the cross-dissolve failure and the unreconciled VCS representation question (now 4/4 passing). Its CONDITIONAL PASS verdict is accepted as a statement about the automated suites, not about the live product (WebView2 launch and clean-machine install remain blocked).
