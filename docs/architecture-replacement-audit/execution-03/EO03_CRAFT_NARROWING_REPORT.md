# EO03-CRAFT — Manifest-Only Feature Narrowing (resumed leg)

**Date:** 2026-12-18
**Phase:** EO03-CRAFT, resumed after EO03-TEPA-A closure (gate: `EO03-TEPA-A measurements → EO03-CRAFT decision`).
**Scope:** the documented manifest-only candidate change. No source `cfg` refactor, no attribution file edit, no commits.

---

## 1. Change

| File | Before | After |
|---|---|---|
| `rust/engine/crates/octavius-audio-lab-core/Cargo.toml` | `craft-audio = { …, features = ["decode", "encode", "peaks", "serde"] }` | `["decode-native", "pcm-encode", "peaks", "serde"]` |
| `apps/desktop/src-tauri/Cargo.toml` | `craft-audio = { …, features = ["encode"] }` | `["pcm-encode"]` |

Product usage is unchanged: Audio Lab uses `craft_audio::AudioBuffer` and float32 WAV encode/decode only (`apps/desktop/src-tauri/src/commands/audio_lab.rs:131-145`).

## 2. Feature-graph effect

Verified with `cargo tree -e features`:

- **Engine** (`-p octavius-audio-lab-core -i craft-audio`): before — `decode` (+ `symphonia`), `encode` (+ `lossless-encode`, `flac-encode`, `aac-encode`, `alac-encode`, `mp3-encode`, `ac3-encode`, `eac3-encode`, `opus-encode`, `vorbis-encode`). After — `decode-native` (`aac-decode`, `ac3-decode`, `alac-decode`, `mp3-decode`, `mpa-decode`, `opus-decode`, `vorbis-decode`), `pcm-encode`, `peaks`, `serde`. No `decode`, no `encode` family, no `symphonia`.
- **Shell**: same resulting feature set via feature unification (`decode-native` from `octavius-audio-lab-core`, `pcm-encode` direct).
- **Lockfiles**: `apps/desktop/src-tauri/Cargo.lock` drops 17 packages (`symphonia 0.6.1` and its 14 sub-crates, `regex-lite`); only `symphonia 0.5.5` remains. `rust/engine/Cargo.lock` still lists `symphonia 0.6.1` because `craft-audio` is a workspace member with that optional dependency; it is not in the `octavius-audio-lab-core` graph and is not compiled for it. Removing the lock entry entirely would need `craft-audio` to leave the workspace or a source `cfg` refactor — out of scope for this leg.

## 3. Verification

| Check | Result |
|---|---|
| `cargo tree --offline --manifest-path rust/engine/Cargo.toml -p octavius-audio-lab-core -e features -i craft-audio` | narrowed set as §2; 0 `symphonia 0.6.x` nodes |
| `cargo tree --offline --manifest-path apps/desktop/src-tauri/Cargo.toml -p craft-audio -e features -i craft-audio` | narrowed set as §2 |
| `cargo check --offline --manifest-path rust/engine/Cargo.toml -p octavius-audio-lab-core --all-targets` | exit 0, 1m38s; 2 pre-existing `unexpected_cfgs` warnings in `craft-audio` (`ui`, `screen-testing`) |
| `cargo test --offline --manifest-path rust/engine/Cargo.toml -p octavius-audio-lab-core --lib` | **15 passed; 0 failed** |
| `cargo check --offline --manifest-path apps/desktop/src-tauri/Cargo.toml` with `LIBCLANG_PATH=C:\Users\jishu\AppData\Roaming\Python\Python312\site-packages\clang\native` | **exit 0**, 1m58s (warm 43s); warnings only; `craft_audio::encode(Wav, Float32)` and `craft_audio::decode(.., "wav")` resolve |

Environment notes (not caused by the change):
- Shell check first failed at `whisper-rs-sys` bindgen (`LIBCLANG_PATH`, KI-03), then at `skia-bindings` (prebuilt download returned HTTP 502; no LLVM for full build). Restored the cached `skia-binaries-…tar.gz` from an earlier build's `OUT_DIR/.cache` into the failed build's cache (build cache only, no repo file) and the check passed.
- `cargo test -p craft-audio --lib --features "decode-native,pcm-encode"` cannot build in this checkout: `craft-audio/src/lib.rs:897` declares `mod integration` pointing at `crates/craft-audio/tests/main.rs`, which is absent from the vendored crate. Pre-existing packaging gap, unrelated to the feature change. WAV parity is covered indirectly by the shell check and by the unchanged WAV code path (`read/wav.rs` under `decode-native`, `write/pcm.rs` under `pcm-encode`).

## 4. Attribution (KI-06) status

Not changed by this leg. The working tree already carries an uncommitted modification (test and baseline, mtime 2026-12-17 21:41) that removes the four `filmcraft-main/` notice requirements; the editor attribution test passes (1/1). EO02 recommended restoring the pinned notices instead. Preserved untouched and recorded in `KNOWN_ISSUES_AND_BLOCKERS.md` KI-06; the decision is not taken here.

## 5. Remaining

- Attribution decision (KI-06) — human/coordinator.
- Further `craft-audio` reduction (removing native codecs, `craft-media` container features, `craft-xml`, the engine lock entry) needs a source `cfg` refactor; not authorised by EO03.
- `craft-audio` missing `tests/main.rs` in the vendored copy is a separate packaging defect.
