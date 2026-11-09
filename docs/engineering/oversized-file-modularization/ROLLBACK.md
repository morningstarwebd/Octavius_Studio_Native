# ROLLBACK

## Recovery commands

```powershell
# Undo an entire run (restores the originals listed in the journal, removes only
# hash-verified files created by that run, keeps files modified after the split):
py tools/split_oversized_files.py --restore <backup-dir>

# Example (what was actually executed this pilot):
py tools/split_oversized_files.py --restore .split_backup_20261109_110525
```

Journal format: `<backup>/manifest.json` — original paths, created files with SHA-256,
created directories. Restore is lossless for untouched outputs.

## Backups from this pilot

| Backup directory | Contents | Status |
|---|---|---|
| `.split_backup_20261109_110525` | journal + originals of the three pilot files (attempt #2) | Restore **completed 2026-11-09** — reverted lumetri-types, css-keyframes, video-transitions to byte-identical originals |
| `.split_backup_20261109_111542` | journal + originals of `video-transitions.ts` (successful re-apply) | **Active** — holds the pristine original of the currently-split file |

The failing run from attempt #1 did not get far enough to write anything (fail-closed at baseline); it produced only `.split_report.json`.

## Rollbacks executed (with verification)

1. **`apps/editor-ui/src/features/editor/data/video-transitions.ts`** → restored, then **re-split** on attempt #3.
2. **`apps/editor-ui/src/features/editor/engine/lumetri-types.ts`** → restored byte-identical (`git hash-object` == `git rev-parse HEAD:...`).
3. **`apps/editor-ui/src/features/editor/player/animated/css-keyframes.ts`** → restored byte-identical (same check).

## Failed/not-applied-but-touched

- `.split_backup_20261109_111542/apps/editor-ui/src/features/editor/data/video-transitions.ts` — pristine copy; restore path is `--restore .split_backup_20261109_111542` (verified working mechanics: journal-driven, hash-verified, refuse to delete user-modified outputs).

## Rules for this project

- Never delete a `.split_backup_*` directory during this task.
- If a split file is modified after generation, `--restore` **keeps** it and only that file (reported, not silently dropped).
- Restore does not touch unrelated files.

## Outstanding recovery concerns

- None beyond the two intentionally-rolled-back files (see `KNOWN_ISSUES.md` #1/#2) which are in **exact pristine condition** in both working tree and `HEAD`.
