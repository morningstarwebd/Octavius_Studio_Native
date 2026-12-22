# W3 - Source Selection Qualification: EXPORT always resolves the original

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · **Branch:** `production-readiness`
**Agent:** B (Wave One) · **Status: QUALIFIED at the resolver level**

This record covers the EXPORT half of source selection at its single source of
truth, `resolve_clip_asset_for_selection(project, clip, assets_dir, selection, registry)`
in `apps/desktop/src-tauri/src/media_providers/resolution.rs`. It proves the
policy the resolver documents:

- export always resolves the original;
- preview follows an active, `Ready`, present persisted proxy;
- a selected-but-missing proxy is a typed error for preview only;
- stale / failed / inactive proxies fall back to the original;
- the runtime `AssetRegistry` is only a legacy fallback and is never consulted
  for an asset that carries a persisted `MediaAsset.proxy`.

## 1. What was added

Five focused tests in
`apps/desktop/src-tauri/src/media_providers/tests/asset_record_tests.rs`, reusing
the module's existing helpers (`scope_test_root`, `project_assets_dir_for`,
`write_png`, `clip_with_asset`, `project_with_assets`, `media_asset`) plus two
local helpers (`proxy_fixture`, `runtime_registry_entry`,
`export_selection_fixture`).

No production code was changed. `resolution.rs` was read only.

## 2. Evidence table

All results measured on this host with
`CARGO_TARGET_DIR=D:\octavius-tauri-target`.

| # | Test | What it proves | Measured result |
|---|---|---|---|
| 1 | `export_selects_the_original_while_an_active_ready_proxy_is_present` | With an active, `Ready`, on-disk proxy, preview selects the proxy (fixture is genuinely eligible) while export selects the original. | PASS |
| 2 | `export_selects_the_original_in_every_persisted_proxy_state` | Export selects the original and never errors in every state: active `Ready`, inactive `Ready`, active `Missing`, active `Stale`, active `Failed`, and `Ready` with the file vanished. | PASS |
| 3 | `persisted_proxy_metadata_and_export_selection_survive_save_and_reload` | A `serde_json` project round-trip preserves `MediaAsset.proxy` exactly; preview and export selections are unchanged after reload; all four lifecycle states round-trip and keep export on the original. | PASS |
| 4 | `preview_with_a_missing_selected_proxy_errors_while_export_returns_the_original` | A selected `Missing` proxy (and a `Ready` proxy whose file vanished) makes preview return `AssetResolutionError::SourceNotReadable`, while export in the same state returns the original with no error. | PASS |
| 5 | `the_runtime_registry_is_ignored_when_the_asset_carries_a_persisted_proxy` | With a runtime registry bound to different existing files (decoy original + active decoy proxy), preview still follows the persisted proxy and export still resolves the original; with the persisted proxy inactive, preview falls back to the original, never to the registry. | PASS |

## 3. Exact commands and results

From `D:\Octavius_Studio_Native`:

```
$env:CARGO_TARGET_DIR='D:\octavius-tauri-target'; cargo test -q --manifest-path apps/desktop/src-tauri/Cargo.toml -p octavius-tauri-shell --lib proxy -- --test-threads=1
```

**Result: 19 passed, 0 failed, 0 ignored; 1360 filtered out** (1.77 s).
The 19 include all 5 new tests (confirmed with `-- --list`).

```
$env:CARGO_TARGET_DIR='D:\octavius-tauri-target'; cargo test -q --manifest-path apps/desktop/src-tauri/Cargo.toml -p octavius-tauri-shell --lib asset_record -- --test-threads=1
```

**Result: 14 passed, 0 failed, 0 ignored; 1365 filtered out** (0.07 s).

The pre-existing tests in the same module
(`proxy_selection_prefers_the_active_proxy_for_preview_only`,
`persisted_proxy_is_authoritative_for_selection_and_survives_reload`,
`preview_snapshot_decodes_the_active_proxy_while_export_keeps_the_original`)
also pass, so the new evidence agrees with the earlier coverage.

## 4. Defects found

None in `resolution.rs`. The observed behaviour matches the documented policy:
export short-circuits before any proxy validation, and the registry branch is
only reached when the asset carries no persisted proxy.

## 5. Remaining limitations

- These are resolver-level selection tests, not a full export-pipeline E2E:
  they prove which PATH export selects, not that the muxed output decodes to
  the original's pixels.
- They run against real temporary files on disk, but not against a real
  project open/save path through the shell's persistence layer; the reload is a
  serde round-trip of `Project`.
- Preview decoding of the selected proxy is covered separately by
  `preview_snapshot_decodes_the_active_proxy_while_export_keeps_the_original`.
