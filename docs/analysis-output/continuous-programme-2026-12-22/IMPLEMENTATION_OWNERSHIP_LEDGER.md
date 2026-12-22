# Implementation Ownership Ledger

**Date:** 2026-12-22 · **Rule:** one active owner per production file. Hashes are SHA-256 (first 16) at the last capture and must be re-read before any edit.

| File | Owner domain | Current hash | Status |
|---|---|---|---|
| `octavius-app/src/dispatch_fenced.rs` | A - commands/transactions | `b5d3aa45e4ad2283` | Transferred |
| `bridge/native-content-driver.ts` | A - bridge | `7a96e71fc00a6721` | Transferred (3 null guards by this programme) |
| `engine-core/reducer.ts` | B - timeline/TS mirror | `6ec74732f3bae405` | Transferred |
| `octavius-core/src/time_convert.ts` | B - time | `93ecca83a1edd2cf` | Transferred (untracked new file) |
| `octavius-core/src/history.rs` | B - history | `b2240e6b6995ed1f` | Transferred |
| `octavius-core/src/commands.rs` | B - commands | `018c75fa8905e5c1` | Transferred |
| `process_lifecycle.rs` | D - lifecycle | `b9f59023c0385814` | Transferred |
| `app.rs` | D - lifecycle | `41d01fd29c617fc5` | Transferred |
| `commands/project.rs` | E - persistence | `5e4ccb0b6ebe18cb` | Transferred |
| `octavius-media/src/blob_registry.rs` | C - media | `039501b88772509c` | Transferred (untracked) |
| `audio_session.rs` | F - audio | `c5bdc021f960f7ec` | Transferred |
| `keyframes.rs` | B - keyframes | `475b5d351b911994` | Transferred |
| `verify/timeline-parity.mjs` | A - harness | `(changed by this programme - see below)` | Owned by this programme |
| `octavius-app/examples/parity_runner.rs` | A - harness | `(changed by this programme - see below)` | Owned by this programme |

## Changes made by this programme

| File | Change | Post-change hash |
|---|---|---|
| `parity_runner.rs` | Added fenced mode: receipts/fences/undo fences + real persistence round-trip step | re-read before next edit |
| `verify/timeline-parity.mjs` | Identity scenario (mappings, revisions, history depth, unknown-id decline, hydration, save/reload identity) + comparator policy self-test | re-read before next edit |

## Ownership rules

- An unexpected hash change invalidates the baseline; reconcile, never overwrite.
- Shared boundary files (`snapshot`, `protocol`, receipt types) change only with the affected domain owner's review.
- No commits, staging, branch changes or resets.
