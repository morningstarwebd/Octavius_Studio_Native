# ROLLBACK

## Recovery commands

```powershell
# Journal-based restore of tool-managed splits (never deletes user-modified outputs)
py tools/split_oversized_files.py --restore <backup-dir>

# Registry batch splits (hand-crafted module restructure) — restore via git
git checkout <base-commit> -- apps/editor-ui/src/features/editor/data/adopted-transitions.ts
git clean -fd apps/editor-ui/src/features/editor/data/adopted-transitions

# Same pattern for the two other registry files
git checkout <base-commit> -- apps/editor-ui/src/features/editor/ai/capability-map/categories/media-effects.ts
git clean -fd apps/editor-ui/src/features/editor/ai/capability-map/categories/media-effects

git checkout <base-commit> -- apps/editor-ui/src/features/editor/ai/capability-map/categories/project-system.ts
git clean -fd apps/editor-ui/src/features/editor/ai/capability-map/categories/project-system
```

Substitute `<base-commit>` with any commit containing the pre-split state (e.g. `2a69f1fb` for the pristine adopted-transitions.ts).

## Backup inventory

| Backup directory | Contents | Status |
|---|---|---|
| `.split_backup_20261109_110525` | journal + originals of the three pilot files (attempt #2) | Restore **executed** 2026-11-09 (full pilot rollback); origins re-verified byte-identical |
| `.split_backup_20261109_111542` | journal + original video-transitions.ts | **ACTIVE** — holds pristine original (restored byte-identical) |
| `.split_backup_20261109_113927` | journal + originals (B-split attempt A) | Restore executed; originals re-verified |
| `.split_backup_20261109_115356` | journal + originals (B-split attempt B) | Restore executed after generator fix |
| `.split_backup_20261109_120749` | journal + originals (B final) | **ACTIVE** — lumetri-types.ts + css-keyframes.ts pristine originals |

## Rules applied this cycle

- Never deleted a `.split_backup_*` directory.
- Journal-based restore is limited to tool-managed splits. The registry batch splits (adopted-transitions, media-effects, project-system) were performed by a hand-crafted module restructure; their rollback is the standard git-restore pattern shown above. This is intentional — journals from the automated tool would not cleanly track a manual splice.
- Rolls are used against plan failures only; gate failures trigger rollback+investigation, not suppression.
