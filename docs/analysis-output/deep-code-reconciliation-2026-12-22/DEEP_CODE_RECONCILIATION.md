# Deep Code Reconciliation - Main Report

**Date:** 2026-12-22 · **Branch:** `production-readiness` · **HEAD:** `0402ce46d`
**Working tree at start:** 77 entries - 49 tracked files modified, 28 untracked, 0 staged. These are external changes; none were made, reverted or attributed by this examination.

## 1. What this pass established

| # | Finding | Class |
|---|---|---|
| 1 | The persistence contradiction is resolved, but only by recognizing that **the tree changed during the session**: `encode_project_file` was bare JSON when first read; it now calls `encode_enveloped(FORMAT_PROJECT, CURRENT_SCHEMA_VERSION, true)` (`octavius-format/src/lib.rs:133-135`, current working tree). `save_project_atomic` calls it (`persistence_ops.rs:78`). The qualification claim is correct for the current tree; the pipeline examination captured the earlier state. | CONFIRMED (source, current) |
| 2 | VCS remains a disabled product surface: Rust gate `VCS_ENABLED == false` in non-test builds (`state/core.rs:43-46`, checked at `:569`), TS `VCS_ENABLED = false` (`native-vcs-client.ts:29`, `invokeVcs` returns `null` at `:37`). | CONFIRMED (source) |
| 3 | The recovery session **is created in production**, but only inside a VCS command (`commands/vcs.rs:645`); `mark_clean` (`recovery.rs:254`) and `shutdown` (`:275`) still have no production caller. | CONFIRMED (source) |
| 4 | `ShutdownCoordinator` (`process_lifecycle.rs:175-227`) is **unwired** - its only user is its own test (`:235`). | CONFIRMED (source) |
| 5 | `PreviewRenderService::shutdown` exists (`preview_render/service.rs:567`, holder `:189`) but has **no shell caller**; there is no `Drop` impl for it. It is an incomplete graceful-shutdown path, **not a proven leak** - the process exits after `RunEvent::Exit`, so workers die with it. | CONFIRMED (source); leak NOT established |
| 6 | Export **does** have a real cancellation path: `ExportQueue.cancel_tokens` (`commands/export.rs:587-589`), pipeline tokens checked at frame boundaries (`:747-768`), removed on completion (`:1277`). What is missing is an **exit-time invocation** - `app.rs` holds no reference to the export queue. | CONFIRMED (source) - corrects the earlier "no cancellation path" claim |
| 7 | The TS reducer handles **95** command case arms; the Rust registry declares **118** strings. **24** commands have no TS reducer arm (masks, keyframes, roll/slip/slide, overwrite, clipboard, shape-add); **1** TS arm has no Rust registry entry: `SET_SCENE_MOVEABLE_REF` - a field the parity comparator drops by construction. | CONFIRMED (extracted from source) |
| 8 | The null-envelope crash is real at the current tree: `native-content-driver.ts:425-429` checks `envPending` but dereferences the awaited `env.fence` without a null guard. | CONFIRMED (source) |

## 2. Contradictions resolved

| Contradiction | Resolution |
|---|---|
| Bare JSON vs versioned envelope | Both were true at different times. Current working tree writes the envelope; `decode` (`format/lib.rs:162-175`) still accepts envelope, legacy envelope and bare JSON. The committed HEAD version may differ from the working tree and was not re-read as a separate copy. |
| Recovery session "not created" vs created | Created at `vcs.rs:645`; only its `mark_clean`/`shutdown` are uncalled. |
| Export "no cancellation" vs cancellation exists | Tokens exist and are honoured at frame boundaries; exit-time cancellation is what is missing. |
| Preview shutdown "leak" | Not established. No Drop, no caller - but process exit reclaims. Classified as incomplete graceful shutdown. |

## 3. Confirmed defects vs unverified

**Confirmed (source):** the TS null-envelope dereference; the unwired `ShutdownCoordinator`; the unwired preview shutdown; the missing exit-time export cancellation; the VCS dual switch; the recovery `mark_clean`/`shutdown` gap; the TS-only `SET_SCENE_MOVEABLE_REF`; the 24 Rust-only commands.

**Unverified / not reproduced:** the 5 playback audio failures (test identities unavailable in the permitted documents), the text-shadow failure, the cross-dissolve failure, save-copy, and the exact Dec 22 identities of the shell failures. No test was executed in this assignment.

## 4. Minimal corrections (proposed, not implemented)

1. `native-content-driver.ts:428-429` - fail closed on a null envelope (`if (!env) return { status: "offShell" };`).
2. Invoke `ShutdownCoordinator::request_shutdown` from `RunEvent::Exit`, then call the preview holder's `shutdown()` and cancel all export tokens.
3. One VCS switch source; keep VCS and recovery as separate capabilities.
4. Add the missing `mark_clean`/`shutdown` calls on the recovery session at project close/save.
5. Extend the parity canonicalizer to assert `sceneMoveableRef` instead of dropping it.

## 5. Remaining risks

- The working tree is being modified concurrently; every line reference here must be re-read immediately before editing.
- The committed HEAD and the working tree differ; qualification results describe the working tree.
- No runtime verification was possible for the failure groups without the Dec 22 report identities.

## 6. What the code actually does - the smallest causes

- **The largest failures come from small ownership mistakes:** one unchecked `await` (frontend), one missing guard call (lifecycle), one struct-update override (ripple delete), one missing lock-set validation (ripple trim).
- **The system's authority is sound:** Rust owns project state, and the frontend is a mirror - but the mirror implements 95 of 118 semantics and the comparator hides one of them.
- **Persistence is stronger than the earlier examination stated:** the envelope exists in the current tree, and the loader still accepts legacy shapes.
