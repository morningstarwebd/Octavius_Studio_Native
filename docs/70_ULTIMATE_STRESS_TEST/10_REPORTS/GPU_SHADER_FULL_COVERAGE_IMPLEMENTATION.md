# GPU Shader Full Coverage — implementation report

**Date:** 2026-11-27  
**Plan:** `GPU_SHADER_FULL_COVERAGE_PLAN.md`  
**Status:** implemented and verified on the real integrated export path  
**Commit:** not committed in this step

## 1. What changed

### Coverage (76 kinds)

| Change | File |
|---|---|
| 16 plain kinds aliased to the existing generic CSS-FX shader | `gpu/src/executor/effects/shader.rs`, `params.rs` |
| 54 kinds with new family WGSL bodies (7 families: colour, key, geometry, blur, spatial, stylize, motion) | `gpu/src/executor/effects/coverage.rs`, `coverage_shaders.rs` |
| Matching uniform packing for every new kind (`p0..p19`) | `coverage.rs::pack_extra_params` |
| GPU capability registry extended from 51 to 121 kinds | `preflight/src/capability/profiles_backends.rs` |
| Shader dispatcher falls through to the coverage module instead of `bail!` | `shader.rs` |
| Public coverage query `has_shader_for(kind)` | `gpu/src/executor/effects/mod.rs`, `gpu/src/lib.rs` |

Files kept within the repo's line limits: `coverage.rs` 296 lines, `coverage_shaders.rs` 169 lines, `params.rs` 272 lines. `shader.rs` (1,253 lines) and `profiles_backends.rs` (453 lines) were already over the limit before this work.

### Pinned CPU-only kinds

`protocol/src/effect_backends.rs` pins six kinds with written reasons:

- `posterize-time`, `echo` — need neighbouring frames
- `simple-text`, `timecode`, `clip-name`, `metadata-burnin` — need glyph rasterisation

No kind is both CPU-only and GPU-shader-backed (guard asserts this).

### Backend selection / routing

| Change | File |
|---|---|
| `gpu_gaps_are_per_frame_cpu_capabilities()` generalises the transition-only hybrid rule to pinned effects | `preflight/src/capability/types.rs` |
| Backend selection uses the new predicate (live + legacy job paths) | `runtime/src/pipeline.rs`, `runtime/src/job.rs` |
| Per-frame routing sends only frames with pinned CPU-only effects to the CPU compositor | `renderer/src/pipeline.rs::cpu_only_effect_in_frame` |
| GPU→CPU error fallback retained as last defence | unchanged (`renderer/src/pipeline.rs:1219`) |

## 2. Verification (observed output)

- `cargo check -p ner-gpu -p ner-preflight -p ner-runtime -p ner-renderer` — clean.
- `cargo test -p ner-gpu --lib` — **16 passed, 0 failed**, including naga parse+validate of all 122 shader kinds.
- `cargo test -p ner-preflight --test export_capability_parity` — **8 passed, 0 failed**.
- `cargo test -p ner-preflight --lib` — **2 passed, 0 failed** (hybrid predicate).
- Affected crates combined — **649 passed, 0 failed** (16 + 48 + 2 + 8 + 60 + 447 + 8 + 44 + 16).

Five stale preflight tests that asserted "these kinds must force CPU" were updated to the new GPU-supported contract (60/60 preflight suite passes).

### Mutation checks

| Guard | Broken state | Restored state |
|---|---|---|
| Hybrid predicate | test `hybrid_predicate_accepts_pinned_cpu_only_effects_and_transitions` **FAILED** | passes |
| GPU registry ↔ shader generator | `gpu_registry_matches_shader_generator` **FAILED** | 8/8 pass |

## 3. Export verification — first GPU run (real events + shell log)

Rebuilt Tauri shell: `D:\octavius-tauri-target\debug\octavius-tauri-shell.exe` (2026-11-27 00:08:45).

- Terminal state via `octavius_export_status`: job `a86e1023-c50c-4588-843a-f5a0c602e7a9`, `status=Done`, `progress=1`, `error=null`, 3,839 frames / 128 s.
- Output: `exports/gpu_full_export.mp4`, 41,065,096 bytes, SHA-256 `AAA04D273C1BF8F29157C6B54C37DEBA3F6F64788D248A637AFBEC4FE85404C6`.
- Backend mix sampled from `logs/tauri_shell_qc5.log` for that job: **270 GPU / 2 CPU** frames; zero `Backend forced to CPU by preflight` lines. The 2 CPU frames are the pinned temporal/text kinds (per-frame routing working as designed).
- Frame verification (`verify_full_catalog.mjs`): 640 features, all masks/text/subtitles distinct; **2 effect frames were black** — `posterize` and `move`.

### Defect found by that verification

A new GPU rendering regression test (`gpu_effects_keep_an_opaque_source_visible`) proved `posterize` turned an opaque red source entirely black. Root cause: the legacy GPU posterize shader quantised **normalised 0..1** colours with a `255.0` step. Fixed to `step = 1.0/(levels-1.0)` with a clamp. The same class was fixed in `video-limiter` (luma clamp used `255.0` scaling). The regression test now passes for `posterize`, `move`, `gaussian-blur` and `edge-glow`.

A second export still had one black frame: `move`. The new regression test was extended with realistic mid-animation values (progress 0.5, pixel offsets -100→0) and reproduced the defect. Root cause: the evaluator sets `move_progress` and the CPU kernel offsets in **pixels** (`from + (to-from)*progress`); the GPU shader used only the raw difference as UV units (100 UV instead of ~0.04 UV). Fixed by packing from/to separately and dividing the pixel shift by texture dimensions. The regression test passes.

### Final GPU export (after both fixes)

- Job `fc72228e-a524-41ee-abbf-87c9598d029f`, terminal via `octavius_export_status`: `status=Done`, `progress=1`, `error=null`.
- Output `exports/gpu_full_export_v3.mp4`, 41,418,384 bytes, SHA-256 `0AE7032930D409BFBD53916E94568777AF028673786F939CC61BBC692F355077`.
- 3,839 frames / 128 s; measured from real frame-timing deltas: **7.44 fps** (previous CPU-dominated export: 3.94 fps).
- Backend mix sampled from `logs/tauri_shell_qc7.log`: **263 GPU / 2 CPU** frames; **0** `Backend forced to CPU by preflight` lines. The 2 CPU frames are the pinned temporal/text kinds.
- Frame verification: 640 features; **0 black frames**; effects 127 distinct hashes (one identity duplicate `twirl`/`offset`), masks 3/3, text 17/17, subtitles 455/455, animations render on text layers.

Final affected-crate suite after the last fixes: **650 passed, 0 failed**. Browser `typecheck:browser` clean.

## 4. Limitations

- The six pinned kinds still run on the CPU compositor; no previous-frame texture or glyph atlas was added.
- The family shaders are faithful in structure but not pixel-identical to every CPU kernel; cross-backend parity should be checked per family before claiming exact parity.
- The 7.44 fps measurement is a **development-environment / debug-Rust** baseline, not production performance. See `RELEASE_NATIVE_BENCHMARK_PLAN.md`; a release-native benchmark is running.
