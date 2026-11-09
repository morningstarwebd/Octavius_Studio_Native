# ROLLBACK

## Recovery commands (journaled restore; never deletes user-modified files)

```powershell
py tools/split_oversized_files.py --restore <backup-dir>
```

## Backups from this effort

| Backup directory | Contents | Status |
|---|---|---|
| `.split_backup_20261109_110525` | journal + originals of the three pilot files (attempt #2) | Restore executed 2026-11-09 (full pilot rollback); origins re-verified byte-identical |
| `.split_backup_20261109_111542` | journal + original video-transitions.ts | **Active** — holds the pristine video-transitions original |
| `.split_backup_20261109_113927` | journal + originals (first attempt at the two contract-blocked files) | Restore executed; originals re-verified before the re-split below |
| `.split_backup_20261109_115356` | journal + originals (B splits with unfixed facade format) | Restore executed after generator fix |
| `.split_backup_20261109_120749` | journal + originals (B splits, final state) | **Active** — holds pristine originals of currently-split lumetri-types.ts + css-keyframes.ts |

Restored originals were `git hash-object`-verified byte-identical to HEAD each time.

## Rolls held today

- If any of video-transitions, lumetri-types, css-keyframes need undoing: `py tools/split_oversized_files.py --restore .split_backup_20261109_111542` (choice video-transitions) / `--restore .split_backup_20261109_120749` (choice for the other two) — created files removed by hash, originals copied back byte-identically.
- Backup of environment/harness state (not tracked): the two patched Rust parity tests are part of the tree, not this journal.

## Rules applied this cycle

- Never deleted a `.split_backup_*` directory.
- Rolls are used against plan failures only (gates/integrity) — not to "clean up" unexpected results: the 2 Rust-gate failures were DIAGNOSED and the gate was FIXED at the source read site, then re-run, instead of rolled back blindly (the split itself was correct; the contract-discovery step had missed a file class).
