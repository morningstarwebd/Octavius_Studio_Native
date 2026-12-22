# Test and Qualification Results

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
EXECUTED = run in this session · REPORTED = another programme's claim · BLOCKED = environment.

## Executed

| Command | Result |
|---|---|
| `node --import tsx verify/timeline-parity.mjs` | **PASS** - identity scenario (mappings, revisions, history depth, unknown-id decline, hydration, save/reload identity), comparator policy self-test, 144 operations × 8 rates, 0 diffs |
| `cargo test -p octavius-core --lib` | 341 passed, 0 failed |
| `cargo test -p octavius-app --lib` | 294 passed, 0 failed, 1 ignored |
| `cargo test -p octavius-vcs --test three_representation_test` | 4 passed, 0 failed |
| `cargo test -p octavius-playback --test track_chain_test -- --test-threads=1` | 6 passed, 0 failed |
| `cargo test -p octavius-core wire_time` | 6 passed, 0 failed |
| `node --import tsx --test tests/null-envelope-contract.test.ts` | 2 passed, 0 failed |
| `npx tsc --noEmit` (editor-ui) | exit 0 |
| `cargo test -p octavius-tauri-shell --lib -- --test-threads=1` | **1,357 passed, 1 failed, 2 ignored** - remaining: cross-dissolve |

## Reported (not re-run here)

Full editor TS suite 4,153/4,153 · `ner-evaluation` 436/436 · `ner-audio` 125/125 · `ner-runtime` 60 lib + 89 integration · `ner-gpu --lib` 38/38 · `ner-preflight` 3/3 · `octavius-media` 38/38 · `octavius-format` 24/24 · bridge wiring 274/274.

## Blocked

| Gate | Reason |
|---|---|
| Live WebView2 editing/preview/playback | Shell window creation stalls (`HWND=0`) on this host; no UI automation harness |
| Clean-machine MSI install/upgrade/uninstall | No VM hypervisor; stale MSI; packaging excluded |
| Full playback suite | 8 GB host cannot run it single-process |
| Real audio device qualification | Environment |
| Performance qualification | Requires a running GUI and fixed fixtures |
