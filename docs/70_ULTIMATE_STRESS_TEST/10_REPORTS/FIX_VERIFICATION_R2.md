# Fix verification — R2

Date 2026-11-26. All changes are uncommitted. Verified commands and exact results below.

## 1. Fixed: project hydrate `missing field placement`

**Change:** `rust/engine/crates/octavius-format/src/lib.rs` — bare project JSON now migrates
legacy transitions that omit `placement`. Derived with the reducer's own rule:
incoming clip present → `BETWEEN`, otherwise `OUT`. Added regression test.

**Verification:**
```
cargo test --manifest-path rust/engine/Cargo.toml -p octavius-format --lib
test result: ok. 13 passed; 0 failed
new test: legacy_transition_without_placement_loads_and_keeps_semantics ... ok
```

## 2. Fixed: hidden `native declined APPLY_EFFECT`

**Change:**
- `engine-provider.tsx` — `useEngineDispatch` forwards `onNativeError` to the facade.
- `effects-tab/part_02.tsx` — video, preset and audio Apply handlers now pass the handler
  and render a red `role="alert"` banner instead of logging only to console.

**Verification:**
```
pnpm --dir apps/editor-ui typecheck:browser     -> clean
node --import tsx --test tests/editor-dispatch-facade-contract.test.ts \
  tests/native-effect-contract.test.ts tests/audio-effect-apply-chain.test.ts
tests 36, pass 36, fail 0
```

## 3. Fixed: native preview `DecodeError` (fixture root cause)

**Root cause:** the fixture gave clips `display.to` up to 505 s while the generated source
files are 120–900 s, so the decoder was asked for frames past end-of-file. It also assigned
subtitle files (M37/M38) to video clips and 5.1 PCM (M26) to audio clips.

**Change:** `tools/driver_p04_timeline.mjs` now reads `INVENTORY_R2.md`, resolves media paths
under `07_RAW/<RUN>/media`, caps `trim.to` and `display.to` to the real source duration,
excludes M37/M38 from video, and uses stereo M28 instead of M26 for audio.

**Verification:**
```
40 real frame steps after re-injecting the corrected fixture:
{"errors":0,"decode":0,"result":"Pass"}
07_RAW/<RUN>/steps/R2-VERIFY-DECODE.json
```

## 4. Fixed: export cancel did not reach the pipeline

**Change:** `commands/export.rs` — `ExportQueue` holds live `CancellationToken`s; the worker
registers/removes the token; `octavius_export_cancel` cancels the token as well as flagging
the manager, so a job stuck between progress callbacks can still be stopped.

**Verification:**
```
cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml -> finished, 0 errors
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml export --lib
test result: ok. 6 passed; 0 failed
worker_clock_tests::queued_exports_run_one_at_a_time_and_can_be_cancelled ... ok
```

## 5. Fixed: export always rendered the whole sequence

**Change:** `octavius_export_start` now accepts optional `rangeInMs`/`rangeOutMs`; the UI
adapter passes the computed work area from `snapshot.startFrame/endFrame`. The worker clamps
the range to the natural end and uses `submit_range`.

**Verification:** shell log after rebuild:
```
Starting export: 3600 frames at 30fps (1920x1080) -> ...R2_native_export.mp4
```
3600 frames = the requested 120 s at 30 fps, not the 486,000-frame whole sequence.

## 6. NOT FIXED — still failing

Native export still does not produce an output file. The bounded range works, but the
pipeline logs `MEDIA_DECODE provider_found=false` for some clips (M26.wav, M44.mp4,
M32.jpg in the last attempt) and never reaches output promotion. No watchdog/RAII
settle guard was added, so a stalled job still has no terminal failure event.

**Verification of failure:** `R2_native_export_range4.log` — job id returned, `bytes: 0`,
`result: Fail` after the bounded 15-minute wait.

The harness still marks steps Pass despite console errors in the old phase drivers; only
the new measurement driver implements the "any console error = Fail" rule.

## Conclusion

4 of 6 defects are fixed and verified. Export completion and export observability (watchdog)
remain open. Do not claim production readiness.
