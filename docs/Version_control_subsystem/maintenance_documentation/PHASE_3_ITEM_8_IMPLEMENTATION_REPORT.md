# Octavius Studio VCS — Phase 3, Item 8: Audio — Implementation Report

**Date:** 2026-11-09 · **Scope:** Clip-local audio fades (`clip.details.fadeInMs`, `clip.details.fadeOutMs`); audio gain/mute/volume/effect-rack/automation **relationships** to pre-existing subsystems (reuse, not duplication).

**Status:** IMPLEMENTED; independently audited: **not yet — the consolidated Items 6+7+8 audit is the next milestone** (user directive). Suite green.

---

## 1. Executive Summary

Phase 3, Item 8 delivers `AudioAdapter` ("audio"), owning exactly two schema paths — the flat detail keys that the web UI and the native app actually write (`details.fadeInMs`, `details.fadeOutMs`). Gain volume (`details.volume`), mute (`details.muted`), automation envelopes (keyframe tracks), audio effect racks (`clip.applied_effects`) and track mute (`track.muted`) are **reused** under their existing owners with explicit relationship notes; AudioAdapter never writes them. Channel/routing/pan/stereo configuration is **not represented anywhere in the project model** and was deliberately NOT invented (would violate backward compatibility, rule 9). Timing is clip-local f64 milliseconds, exactly like `clip.display`/`clip.trim`; no sample-rate or rational-timebase conversion is defined at persistence level (rational `SequenceTimebase` governs frame grids, not clip-local durations).

## 2. Ownership matrix (2 paths, single owner)

| Schema path | Type | Merge | Notes |
|---|---|---|---|
| `clip.details.fadeInMs` | Number / Duration, ClipLocal ms | Scalar (details bag presence merge) | Flat key written by TS UI + `octavius-app::audio_ops`. Absent = no fade. |
| `clip.details.fadeOutMs` | Number / Duration, ClipLocal ms | Scalar (details bag presence merge) | Same. |

Demarcation (explicit):
- `clip.details.volume` / `clip.details.muted` → **ClipTransformAdapter** (Item 3). AudioAdapter reads neither; no validation overlap (0–200 clamp is theirs).
- Gain/volume automation & ducking lanes → **KeyframeAdapter** (Item 5) — `keyframes_by_clip[clip]["volume"]` (ducking) and `["effect.{effectId}.{param}"]` (effect lanes). Frozen UI behavior (`REMOVE_EFFECT` does not prune tracks) leaves inert residue; deliberately NOT gate-flagged.
- Audio effect rack → **EffectAdapter** (Item 4) — `clip.applied_effects`.
- Track mute / pairing → **TrackAdapter** (Phase 2) — `track.muted`, `track.paired_track_id`.
- Channel/routing/pan/stereo → **not in the project model** — no adapter can own what doesn't persist. Documented out of scope.
- Legacy nested `details.audio.fadeInMs` (declared "FullySupported" in `clip_schema.rs`): **no writer anywhere** (TS UI, native app, playback all use flat keys). The stale declaration was corrected to the flat paths this Item. It was never adapter-owned; the two merge tests using `details["audio"]` remain valid presence-merge examples.

## 3. Files created / modified

### New files
| File | Lines | Responsibility |
|---|---|---|
| `src/schema/audio_schema.rs` | ~40 | `AUDIO_SCHEMA` — 2 typed descriptors |
| `src/schema/audio_schema` wired in `src/schema/mod.rs` | — | module |
| `src/adapter/audio.rs` | 223 | `AudioAdapter` — adapter contract; `write_order = 10`; gate validator |
| `tests/audio_adapter_test.rs` | ~150 | 10 tests: registry/boundary/read/validation/merge/gate/rollback/restore/write |
| `docs/.../PHASE_3_ITEM_8_IMPLEMENTATION_REPORT.md` | this file | — |

### Modified files
| File | Change |
|---|---|
| `src/schema/mod.rs` | `pub mod audio_schema;` |
| `src/schema/clip_schema.rs` | Stale manifest-lite declarations corrected: `clip.details.audio.fadeInMs/fadeOutMs` → flat `clip.details.fadeInMs/fadeOutMs` (nothing ever wrote nested; keeps the coverage report truthful) |
| `src/adapter/types.rs` | `SubsystemId::AUDIO = "audio"` |
| `src/adapter/mod.rs` | `AudioAdapter` registered as 10th in canonical factory (duplicate registration panics); re-export + docs |
| `src/lib.rs` | `AudioAdapter` re-export |
| `tests/{clip_transform,effect,keyframe,mask,transition}_adapter_test.rs` | registry-count assertions 9 → 10 |

No reducer/merge changes were required for fades: details-bag keys already merge presence-aware with typed `ScalarDivergence` conflicts in production (`merge_json_object`), and fades die atomically with the owning clip.

## 4. Validation rules (all gate-participating)

| Code | Severity | Rule |
|---|---|---|
| `AUDIO_FADE_IN_INVALID` / `AUDIO_FADE_OUT_INVALID` | Error | present fade must be JSON number, finite, ≥ 0 |
| `AUDIO_FADE_IN_EXCEEDS_DURATION` / `AUDIO_FADE_OUT_EXCEEDS_DURATION` | Warning | fade > display duration (renderer falls back to full ramp) |
| `AUDIO_FADES_OVERLAP` | Warning | fadeIn + fadeOut > display duration |

Warnings never block publication; Errors do.

## 5. Tests & exact results

| Command | Exit | Result |
|---|---|---|
| `cargo test -p octavius-vcs --test audio_adapter_test` | 0 | **10/10 passed** |
| `cargo test -p octavius-vcs -p octavius-core -p octavius-format` | 0 | **506 passed; 0 failed** |
| `python check_line_limits.py` | 0 | 148 scanned; 141 compliant; 7 warnings; **0 violations** |

Per-crate: vcs **288**, core **206**, format **12** = **506** (previously 496; delta +10).

## 6. Merge semantics

Production three-way merge (`three_way_merge`) handles `fadeInMs`/`fadeOutMs` as details-bag keys: independent adds on different keys merge cleanly; same-key divergent edits raise `clip.details.fadeInMs|fadeOutMs` `ScalarDivergence` conflicts (ours kept; publication blocked); delete-vs-modify keeps the modifier. Verified by dedicated tests (independent + same-key conflict). Selective restore round-trips via `plan_restore`/`write` (`clip.details` FieldChanged).

## 7. Known limitations (honest)

1. **No independent audit yet.** Items 6+7+8 consolidated audit is next.
2. **Save/restore lifecycle & fresh-process reopen** of audio fade entities: not separately E2E-verified (unit + integration + gate only). Covered by the consolidated audit.
3. **Orphaned automation lanes** (`effect.{id}.*` keyframe tracks whose effect was removed) are inert by frozen UI contract; no gate rule exists for them (would over-fire on video lanes; would block valid projects).
4. **`save_version` writes `<project_id>.octavius`; `restore_version` does not read it** — pre-existing cross-cutting VCS integration defect, tracked in INDEX; unrelated to Audio.
5. Item 5 advisory **A3** (write-order coupling) still open; to be addressed at/after the consolidated audit boundary.

## 8. Git state

Working tree contains all Item 6/7/8 work plus prior uncommitted work. HEAD unchanged at `189f806e`. Nothing staged, committed, reset, or pushed.
