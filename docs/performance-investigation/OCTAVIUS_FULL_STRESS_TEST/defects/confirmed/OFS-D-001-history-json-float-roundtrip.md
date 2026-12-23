# OFS-D-001 - Undo/redo can change floating-point values by 1 ULP

**Status:** CONFIRMED and REPRODUCED · **Class:** correctness (numerical) ·
**Severity:** low (1 ULP per round trip; violates exact-undo contract)
**Subsystem:** history / persistence - `octavius-core/src/history.rs`
snapshot serialization

## Reproduction

1. `cargo run -p octavius-app --example stress_campaign -- --level L0 --ops 2 --check-every 1`
2. The probe for op 1 (`KEYFRAMES` / `SetKeyframeTrack`) performs
   dispatch -> clone -> undo -> redo and compares full `Project` equality.
3. Observed: `redo did not restore the exact post-state`
   `[$.keyframesByClip.v0_3.opacity.keyframes[1].value: 0.4363473478339595 != 0.43634734783395956]`

Reproduced in every completed run (L0, L1, L2), on many different commands
(`KEYFRAMES`, `TRANSFORM`, `ADD_EFFECT`, `ROLL`, `SLIP`), always a 1-ULP
difference in an `f64` field.

## Root cause (proven)

- `History::push` stores a snapshot as a JSON **string**
  (`serde_json::to_string(project)`, `history.rs:663-666`); `History::restore`
  parses it back (`history.rs:712-720`). Undo/redo of snapshot entries
  therefore round-trips `Project -> JSON text -> Project`.
- Serialization is exact, but the parser is not correctly rounded for every
  `f64`. Probe (`stress_campaign --float-check`):
  `float-check 0.43634734783395956: json 0.43634734783395956 -> back 0.4363473478339595 equal=false`
  while `0.1`, `1.2345678901234567`, `3.141592653589793` round-trip exactly.
- The observed undo/redo diff is exactly this value, so the lossy step is the
  JSON parse inside the snapshot restore path.

## Impact

Undo/redo of numeric edits is not bit-exact; repeated undo/redo cycles can walk
values by single ULPs. No structural corruption was observed.

## Suggested correction (not applied during measurement)

Enable serde_json's `float_roundtrip` feature in the workspace, or keep
history snapshots in memory as `Project` clones instead of JSON strings.

## Required regression test

Exact-equality undo/redo after numeric edits on keyframe tracks, transforms
and effect parameters (the stress probe already exercises it).
