# Gate A — Freeze Request to Concurrent Worktree Owner

**Prepared:** 2026-12-15 (read-only identity capture; no source modified)
**To:** Owner of the concurrent edits in this worktree (identity currently UNKNOWN — see baseline §2/§3)
**From:** Source Monitor Phase 1 qualification session
**Evidence base:** `SOURCE_MONITOR_PHASE1_BASELINE.md` (frozen, sha256 in §3 below — do not rewrite)

---

## Why you are receiving this

The Source Monitor Phase 1 implementation is built and compile/contract
verified, but it cannot be desktop-qualified yet: the worktree is being
edited concurrently, so there is no stable identity to qualify against.
Qualifying a moving target would produce evidence about a mixture of two
sessions' work. This request asks you to freeze the relevant parts of the
tree until the eight-step desktop qualification (Gate C) is done.

## What we are asking you to confirm

1. **No further edits** to these paths during qualification:
   - `apps/editor-ui/src/features/editor/layout/editor-areas.tsx`
     (Audio Meters panel removal + `previewBaseSize` rewrite are currently
     present and will be qualified *as-is* — we will not restore them).
   - The deleted prior Source Monitor files (11 files under
     `apps/editor-ui/src/features/editor/panels/source-monitor-*.ts(x)` plus
     2 contract tests, present at HEAD, deleted in worktree).
   - The current untracked Source Monitor replacement
     (`panels/source-monitor/`, Rust `source_monitor*` files).
2. **Port 3000 / PID 30544 ownership resolved:** identify the process
   (executable, parent, purpose), and confirm it is either stopped by you
   or safe to leave running. We will not terminate it ourselves — it owns
   live sockets and is invisible to process queries from our session.
3. **Worktree frozen:** no further modifications anywhere in this tree
   until qualification completes (or, if edits are unavoidable, they are
   announced in advance so the baseline can be re-captured).

**Please do not** restore the deleted implementation, delete the current
replacement, overwrite the layout, stash, reset, or commit as part of
this freeze. Both histories must be preserved until their relationship
is understood and Gate D dispositions them.

## Identity to freeze against (captured 2026-12-15, read-only)

- HEAD: `1b45ba323787fa8beaf7aa337e97a1b06266a785`
- Branch: `rename/catalogue-rebrand`
- Working tree: 326 modified / 61 untracked / 28 deleted
  (untracked count 61 includes the baseline report itself)
- Key file hashes (SHA-256):

| File | SHA-256 |
|---|---|
| `layout/editor-areas.tsx` | `02d5dd6d9cb9091dae982a4e997283ca22e772b8f99756eef272d3df3cd76b09` |
| `src-tauri/src/source_monitor.rs` | `4d228b982b8b12b6e26ab4f27a789bf1139b4e866f9c33f1eeeaa750bfd99c8e` |
| `src-tauri/src/commands/source_monitor.rs` | `774967c92b6a362d6464d622adaf18e0b7aa7022bbcb2fcec9822cf4b737d88e` |
| `src-tauri/src/commands/source_monitor_dto.rs` | `3f7c21ebb74473237d82273c69e5a2e449fdbc3d5a833409876a4f843e179853` |
| `src-tauri/src/commands/source_stream.rs` | `01dd5d29a0443193558d1dbd1c99523e0e05330e45614f3d44dd5ce8d54b5f50` |
| `panels/source-monitor/SourceMonitor.tsx` | `912ec1463b60e93e1ffa36f03a99395c859597a7d15f612fd49bff9170203f40` |
| `panels/source-monitor/source-monitor-store.ts` | `5deff64758c3500b189370f02e48f3f11462ade82b2d120d08bbd17317e2b6d4` |
| `player/preview-context.ts` | `3acbf82d1e0331cb6b86b2be426d56770f56936a16a0bb230164169e3cce1441` |
| `player/webgpu-preview-canvas.tsx` | `3d2fb6e0e089e22d2ebec3cbc6394eada1d558ebd2c82eb2233aafcb9d705352` |
| `SOURCE_MONITOR_PHASE1_BASELINE.md` (frozen evidence) | `d3fe622e8ed1d2143e54b1abd5c0670db406b71ffedf3a753ab32dc4a26757bd` |

## What happens when you confirm

1. Fresh read-only recapture: HEAD, branch, full dirty-tree inventory,
   hashes of the files above — appended as new evidence, baseline report
   untouched.
2. Confirm no concurrent edits occurring and :3000 disposition resolved.
3. Regression tests re-run against the frozen identity (Gate B records
   the disposition of the 4 editor-ui + 2 bridge-gate failures).
4. Desktop qualification: launch the standard app, execute all eight
   steps, record screenshots/logs/observations in
   `SOURCE_MONITOR_PHASE1_RUNTIME_QUALIFICATION.md`.
5. Final disposition in `SOURCE_MONITOR_PHASE1_FINAL_DISPOSITION.md`;
   Phase 2 remains blocked until Gate D accepts Phase 1.

## Explicit non-actions during the freeze

No new Tauri instance launched by us until your confirmation · PID 30544
not terminated by us · no deleted files restored · no layout/sizing
changes · no Phase 1b/2/3 work · PREV-001 untouched (separate workstream).

**Reply requested:** confirmation of items 1–3 above (or ownership
transfer for the concurrent edits), after which Session 2 proceeds
against the frozen identity.
