# WAVE ONE - Final Gate Status

**Date:** 2026-12-22 · **Baseline HEAD:** `5bec2329d` (branch `production-readiness`; the Wave One source work is committed) · **Declaration: WAVE ONE NOT COMPLETE**

This is the gate record required before any completion report. It is deliberately not the final completion report, because gates 4, 6-9 and 12 are not satisfied - they depend on runtime qualification on a Windows machine with a WebView2 GUI session, plus owner decisions.

| # | Gate | Status | Evidence |
|---|---|---|---|
| 1 | PA-12 fully reconciled | **IDENTITY + HISTORY INVENTORY COMPLETE (executable)** | 121/121 commands decided and pinned by `identity_inventory_is_complete_and_decided` (79 Preserve = 40 verified content + 37 non-applicable + 2 exceptions; 15 Create; 19 Delete; 8 CreateAndDelete). Revision/history audit executed for 19 families (split, move, delete, update_clip, trim, link, track add/remove/update, keyframe add/remove, transition apply/remove, effect apply/remove, upload add/remove, paste, cut) with exact undo/redo, plus rejection/no-op and clipboard tests. A real batch-redo selection defect was found and fixed. HIST-01 no-op policy advanced: `REMOVE_EFFECT`, `UPDATE_MARKER`, `RENAME_FOLDER` and `UPDATE_UPLOAD` now return false when nothing changed (no revision, no history entry) with missing-target/identical-value/real-change tests; TS still records phantom entries for three of them (recorded parity gap, TS not edited). Other unconditional-`true` arms (`MoveMarker`, `MoveFileToFolder`, `RemoveFolder`, `ClearMarkers`, `UpdateSourceMarker`, …) remain open. |
| 2 | TIME-01 TypeScript / D-07 complete | **COMPLETE (automated evidence)** | Shared source-time contract consumed by the live matte planner (`matte-plan.ts`); `computeSourceTimeAtFrame` covered by the analytic speed fixture in both runtimes; reverse mapping in display + matte goldens; duplicate-timestamp policy established and executed (Rust 3/3, TS 3/3); D-07 golden 1/1; TS time tests 45/45 |
| 3 | E5 proxy lifecycle | **PASS (executable evidence)** | All seven acceptance facts now have executable evidence: (1) generation - REAL ffmpeg encode through the production encoder/validator (`real_ffmpeg_encode_produces_a_validated_proxy_and_preserves_the_original`); (2) persistence - `MediaAsset.proxy` project field + `ATTACH_PROXY`/`DETACH_PROXY`/`SET_PROXY_ACTIVE` reduce with exact undo/redo; (3) reload - save/reload round-trip; (4) relinking - hash-verified path repair; (5) cancellation - REAL pre-cancelled encode killed with no temp/output; (6) recovery - orphan temp scan/cleanup, commit point is the single reducer attach; (7) cleanup - detach + temp cleanup never touch published proxies or originals. Preview/export selection is proven by the integrated test generation → persistence → reload → preview proxy → inactive/stale fallback → export original. Shell suite 1,372/1,372 (+2 ignored). Residual (not acceptance): no Tauri IPC/UI producer is registered for proxy jobs yet; blob-registry GC is not wired to detach. |
| 4 | W1-W8 acceptance matrix reconciled | **PARTIAL** | W1: canonical CPU/GPU parity + R-01 accepted, live preview blocked; W2: CLOSED (CMD-01, HIST-01, PA-12, TIME-01); W3: PASS with recorded limitations; W4: E5 CLOSED, persistence/recovery local evidence done; W5: export audio verified, live continuity blocked; W6: provider-level proven, live runtime blocked; W7: local recovery done, live kill/restart blocked; W8: regression suites + security done, release build DEFERRED, clean-machine MSI blocked |
| 5 | Representative export validation | **PASS with recorded limitations** | Combined multi-track fixture executed (`e2e_representative_multitrack_export`): 64x64/30 fps/24 frames/800 ms with cross-dissolve, caption lane, diamond mask, enabled global grading, timeRemap speed track, opacity keyframes, audio track+clip and a brightness effect; decoded output measured - 24 frames, 30.000 fps, 800.0 ms, audio stream present, decoded audio RMS 0.674, mask centre [254,0,0,255] vs corner [0,0,0,255], grading diff 30.2, caption variance 4335 decoded, transition red->blue progression, opacity fade 255->168. Source selection: 5 export-focused resolver tests (export never proxy in any state; registry ignored with a persisted proxy; metadata survives reload). Decoded audio: 16,000 samples/ch, RMS 0.677, 438.8 Hz, longest gap 1 sample. Torture comparison remains RED at MSE 341.7 vs threshold 300 - root-caused as inherent 4:2:0 codec loss (independent encode 385.3), threshold unchanged, not waived. Harness 9/10. Limitations: timeRemap has no pixel effect on a colormatte (evaluation/preflight only); audio clip exercises validity, the muxed sine exercises decoded audio |
| 6 | Crash-recovery proof | **PARTIAL (local persistence evidence done; live blocked)** | Local: 5 new tests in `persistence_ops.rs` - truncated file rejected loudly, failed save preserves the previous file, asset+clip+`MediaProxy` integrity across save/load, missing media file keeps the asset record, and a real `RecoverySession` snapshot scans/restores/discards (19 persistence tests pass). Report: `W7_RECOVERY_QUALIFICATION.md` with 9 prepared live kill/restart scenarios. Finding: the UI recovery dialog sources its data from `native-vcs-client`, which returns null while `VCS_ENABLED=false`, so the shipped UI never asks the independent Rust `RecoverySession` - open product decision. Live kill/restart qualification still requires the runtime machine |
| 7 | E6 live WebView2 qualification | **ENVIRONMENT-BLOCKED** | Shell stalls at `HWND=0` on this host; package prepared (`E6_E7_RUNTIME_QUALIFICATION_PACKAGE.md`) |
| 8 | E7 performance qualification | **ENVIRONMENT-BLOCKED** | Requires the same runtime; no measurements may be invented |
| 9 | Clean-machine installation | **ENVIRONMENT-BLOCKED** | No VM hypervisor; MSI stale |
| 10 | Required regression suites | **PARTIAL** | core 347/347 · app 301/301+1 ignored · media 46/46 · VCS lib 47/47 + media merge/adapter 21/21 · shell 1,380/1,380+2 ignored serialized (`--test-threads=1`; the cross-dissolve witness test is load-sensitive and passes alone and serialized) · full TS suite **4,162/4,162** (54 suites, 0 skipped, 264 s, executed here) · export e2e harness 9/10 with the torture comparison red by documented codec tolerance (threshold 300 preserved by owner decision) |
| 11 | Security and compatibility checks | **PARTIAL (SSRF closed; CSP reviewed)** | S-1 DNS-rebinding TOCTOU FOUND and FIXED in the production fetch path: every hop validates, pins the validated SocketAddr via reqwest `resolve` (TLS/SNI/Host stay hostname-based), follows redirects manually (max 5) with full revalidation - no unpinned lookup remains. Focused suite 7/7 (metadata/special-range SSRF vectors, redirect revalidation, pinned address). CSP reviewed and documented (`script-src 'unsafe-inline'`, broad `https:` connect/img, dev-only ws://localhost:3001) - tightening is a product decision. Report: `SECURITY_COMPATIBILITY_REPORT.md` |
| 12 | No mandatory criterion unverified | **NOT SATISFIED** | Gates 2, 5-9 remain |
| 13 | Exceptions justified | **ACCEPTED** | SET_KEYFRAME_TRACK(S) upsert; VCS disabled and the recovery UI stays gated (accepted exception, owner decision 2026-12-22); HDR out of scope; torture threshold 300 kept below the measured codec-inherent MSE 385 (accepted as a documented codec limitation, not waived, owner decision 2026-12-22); TS mirror keeps its phantom undo entries for UPDATE_MARKER/RENAME_FOLDER/UPDATE_UPLOAD (Rust authoritative, recorded exception) |
| 14 | Evidence recorded | **YES for executed work** | Ledgers: IMPLEMENTATION_PROGRESS, REMAINING_DEFECTS_AND_RISKS, PA12_SEMANTIC_CLASSIFICATION, KEYFRAME_01_FINDINGS |

## Owner decisions (recorded 2026-12-22)

1. **Torture-test threshold: ACCEPTED as a documented codec limitation, threshold stays 300.**
   Evidence: the residual is inherent 4:2:0 H.264 chroma loss (an independent encode of the
   identical frame measures RGB MSE 385.3; lossless controls are exact), not a renderer,
   muxer or decoder defect. Consequence: `e2e_torture_cpu_to_mp4` stays RED at 300 and is
   NOT waived - it is a recorded calibration limit. Reopen if a render-level difference is
   ever demonstrated or the test's encode configuration changes.

2. **VCS-gated recovery UI: ACCEPTED exception.**
   VCS stays disabled by product decision, so the shipped recovery dialog (which sources from
   `native-vcs-client`) remains a no-op even though the Rust `RecoverySession` is independent
   and locally tested (`W7_RECOVERY_QUALIFICATION.md`). No recovery UI expansion is done.
   Reopen only with a product decision to enable the recovery surface.

## Accepted milestones preserved (not reopened)

R-01 cross-dissolve (shell 1,380/1,380 serialized), CMD-01 command semantics, HIST-01 foundational policy, KEYFRAME-01 required scope, proxy E3/E4 provider-level, TIME-01 Rust, PA-12 audited families.

## External qualification handoff (next engineering milestone)

Local work is frozen. The remaining gates run ONLY on a runtime-capable Windows
machine:

1. **Prepare the machine:** Windows with a working WebView2 runtime, a Tauri
   runtime session (non-zero HWND), and a clean Windows VM for MSI testing.
2. **Execute:** E6 and E7 per `E6_E7_RUNTIME_QUALIFICATION_PACKAGE.md`; live W5
   audio continuity, W6 preview delivery and W7 kill/restart per
   `W7_RECOVERY_QUALIFICATION.md`; MSI install / upgrade / uninstall on the
   clean VM.
3. **Record:** every measurement in the packages' tables, then update this
   ledger and make the final Wave One completion decision.

No measurement is claimed until it is executed there.

Until then, no completion declaration is made. Nothing is staged, committed or pushed beyond the frozen baseline.
