# EXCLUSIONS

## Excluded by standing policy (not auto-split)

| Category | Where | Reason |
|---|---|---|
| Generated font data | `apps/editor-ui/src/features/editor/data/fonts/*` | generated registry tables; manual review only |
| Tests | `tests/`, `*.test.ts`, `*.test.tsx`, Rust `tests.rs` | behavior contracts; separate review workflow (`--include-tests` gate exists but unauthorized here) |
| Vendor | `vendor/` | third-party source; never mechanically split |
| Examples / scripts | `examples/`, `scripts/` | invocation contract; separate review ("native-cert.ts" class) |
| `filmcraft-main/`, `native/`, `verify/` | n/a | outside granted scope |
| CSS/SCSS, docs, binary, `.d.ts`, C headers | various | untouched by this project |

## Blocked this pilot (investigated, rolled back or refused)

| File | Lines | Status | Why |
|---|---:|---|---|
| `apps/editor-ui/src/features/editor/engine/lumetri-types.ts` | 530 | **ROLLED BACK** | source-text contract test pins this path (`tests/hsl-feather-contract.test.ts`); restore byte-identical |
| `apps/editor-ui/src/features/editor/player/animated/css-keyframes.ts` | 546 | **ROLLED BACK** | source-text contract test pins this path (`tests/degraded-transitions-parity.test.ts`); restore byte-identical |
| `apps/editor-ui/src/features/editor/data/adopted-transitions.ts` | 924 | **BLOCKED for automation** | single array-literal declaration (`ADOPTED_TRANSITIONS`) > 500 lines; tool refuses by design |

## Not split yet (eligible, `PENDING`)

All remaining 272 eligible `>500` rows in `FILE_INVENTORY.csv` — deliberately untouched; awaiting pilot review.

## Not in scope (watchlist only)

All `400–500` line files in `FILE_INVENTORY.csv` (250 rows) — monitored, not splittable this project phase, per policy: >500 eligible; 400–500 monitor-only.

## `.split_backup_*` / `.split_report.json`

Tool artifacts, not source; kept untracked (see `.gitignore`). Not committed, not counted in the inventory.
