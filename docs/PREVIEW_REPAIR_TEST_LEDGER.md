# Preview Repair — Test and Verification Ledger

Append-only. Every verification run records the exact command, profile, result and commit context.

## 2026-11-19 — Phase 0 telemetry implementation

Baseline HEAD: `f2ad82252672dddb592867194a57064d213466f5`. Implementation commit: `592b89ccb5c76a13288b7a0b4abfb45f98ccf757`.

| # | Command | Working dir | Profile | Result | Notes |
|---|---|---|---|---|---|
| 1 | `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features` | repo root | dev | exit 0 after fixes | 3 initial compile errors in telemetry module corrected; final check clean apart from pre-existing warnings |
| 2 | `cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features resource_telemetry` | repo root | dev (lib test) | 4 passed, 0 failed | Initial module before PDH path fix |
| 3 | same, with `-- --nocapture` | repo root | dev (lib test) | diagnostic run | Revealed `PDH_MORE_DATA` constant was wrong (Win32 234 vs HRESULT 0x800007D2); fix applied |
| 4 | same, targeted | repo root | dev (lib test) | 6 passed, 0 failed | After PDH fix, PID parsing fix and module split |
| 5 | `cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features` | repo root | dev (lib test) | **1107 passed, 0 failed, 1 ignored** | Full affected suite; baseline was 1101 |
| 6 | `pnpm --dir apps/editor-ui build:tauri` | repo root | release frontend | exit 0 | Static artifact generated |
| 7 | `pnpm --dir apps/desktop tauri build` | repo root | release | exit 0 (second attempt) | First attempt failed transiently in `beforeBuildCommand`; direct command and retry succeeded |
| 8 | release smoke with `OCTAVIUS_PREVIEW_PERF=1`, `OCTAVIUS_RESOURCE_TELEMETRY=1` | repo root | release | alive after 12 s, sampler started, 0 ERROR lines, graceful close | PID 29740; log in `%TEMP%\octavius-release-telemetry-smoke.log` |

Verbatim test tail (run #5):

```
test result: ok. 1107 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 43.72s
```

Verbatim targeted tail (run #4):

```
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 1102 filtered out; finished in 0.61s
```

**Not executed:** packaged 720p/4K GUI matrix (blocked — requires authorized manual interaction). No GUI result is claimed.
