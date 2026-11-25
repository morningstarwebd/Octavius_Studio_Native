# P07 — Independent audit (separate session) and remediation

## Verdict

Initial audit: **FAIL** (2 high, 3 medium, 1 low). All seven findings were remediated and the
affected guards mutation-checked RED→GREEN. Two re-audits then found three new defects
(double-encoded glyphs, an inverted-mark clamp panic and stale marks across clip changes); all were
remediated and re-verified. Final independent verdict: **PASS** — no remaining findings.

## Findings and remediation

| # | Severity | Finding | Code path | Remediation |
|---|---|---|---|---|
| 1 | HIGH | `drop_intent` sent the *window length* as `duration_ms` with absolute In/Out. `commit_external_drop` clamps In/Out to `duration_ms`, so the inserted clip was silently truncated (e.g. trim 1000–6000, window 5000 → new trim 1000–5000). | `source_monitor_model.rs` `full_duration`, `drop_intent` | `duration_ms` now carries the full media duration (`details.duration` → `source_duration` → `trim.to`); new engine contract test `engine_keeps_the_full_requested_source_range` asserts `clip.trim == 1000..6000` after `commit_external_drop`. Mutation F RED(2)/GREEN. |
| 2 | HIGH | Mark In/Out dispatched global timeline marks, leaking source state into `project.ui` and offsetting marks by `trim.from + display.from`. | `source_monitor.rs::apply_source_action`, `panels.rs` state | Marks are now component-local (`InteractivePanel::source_mark_in/out`), source-absolute, passed into `from_project`. React keeps the same state locally. |
| 3 | MEDIUM | Unmute dispatched `SetProjectMasterVolume { volume: 100.0 }`; the engine clamps to 0–4, so a user's master volume was silently overwritten (and 100 clamps to 4× gain). | `source_monitor.rs::ToggleMute` | No command dispatched; mute is panel-local only. Mutation: removing the local toggle has no global side effect by construction. |
| 4 | MEDIUM | Audio insert accepted image/adjustment/colormatte sources that React disables. | `SourceMonitorDto::can_insert`, renderer button `enabled` | `Audio` is limited to `video`/`audio`; `Video` to `video`; buttons use `can_insert`. Mutation G RED/GREEN. |
| 5 | MEDIUM | Timecodes/counter used absolute source time, offsetting every frame by `trim.from * fps`. | `SourceMonitorDto::frame`, `timecodes`, `frame_count` | All frames are zero-based from the media start via `relative()`. Mutation H RED/GREEN. |
| 6 | MEDIUM | Tests encoded the buggy `duration_ms` and never exercised the engine. | `source_monitor_model_tests.rs` | Assertion changed to full duration; engine-level `commit_external_drop` contract test added. |
| 7 | LOW | Mute glyph identical in both states, no visual feedback. | renderer | `◖` (unmuted) / `◗` (muted). |

## Verified after remediation

- `cargo test --manifest-path apps/native-gpui/Cargo.toml` → `133 passed; 0 failed` at P07 sign-off
  (later suites include P08 tests).
- `cargo build --manifest-path apps/native-gpui/Cargo.toml` → `Finished dev profile ... in 31.90s`.
- Mutations F/G/H all RED→GREEN (see `verify/P07_source_monitor_test.txt`).
- Line limits: model 243, model tests 168, renderer 296 — all ≤320.
- Production path confirmed: handler → `EngineBridge::drop_media` → `commit_external_drop` → Store.

## Residual limitations (unchanged, documented Deferred)

No GPUI click-driver E2E; real WAV/WebM extraction; pointer-drag full-source insert; native media
element mute (panel-local state only). Selected-clip source binding remains a native-only mapping
because React's source is drop-local.
