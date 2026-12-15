# Typography Rework — Phase 0B Renderer Qualification

## Gate status

1. Phase 0B changes no production code.
2. Phase 0B fetches no new dependency binaries.
3. Phase 0B preserves all Phase 0 evidence unchanged.
4. Phase 1 stays blocked behind this gate.

## Candidates

| Candidate | Evidence level | Result |
|---|---|---|
| A. Skia (skia-safe) | Desk evaluation only | Fetch approval pending |
| B. CanvasKit (WebGL) | Desk evaluation only | Fetch approval pending |
| C. Vello (wgpu) | Desk evaluation only | Fetch approval pending |
| D. Existing renderer | Measured baseline | 82 OK, 5 DEGRADED, 8 BROKEN |
| E. Hybrid PoC (rustybuzz + ttf-parser + tiny-skia) | Measured offline | Shaping correct, paint slower |

## Measured prototype results

1. The isolated crate lives at `tools/typography-bench/`.
2. The crate builds offline from cached crates only.
3. TYPO-F08 shapes 13 chars into 11 glyphs with rustybuzz.
4. TYPO-F09 shapes 14 chars into 10 glyphs with rustybuzz.
5. Current paint breaks the नमस्ते conjunct visibly.
6. New paint renders नमस्ते and क्षत्रिय correctly.
7. F01 Latin paint averages 5.21ms per 1080p frame on the new path.
8. F01 Latin paint averages 0.29ms per frame on the current simulation.
9. The 4K new-path frame averages 19.36ms.
10. New-path timing includes one face parse per call.
11. Current-path timing excludes shaping work entirely.
12. RMS values include a baseline origin offset between simulations.
13. Significant-pixel rates stay below 2 percent on all six fixtures.

## Integration findings

1. Export and GPUI both pin wgpu 0.19 (`rust/export/Cargo.toml:76`).
2. Current Vello releases need a newer wgpu major version.
3. Vello adoption therefore forces a wgpu upgrade decision.
4. CanvasKit draws through WebGL and shares nothing with WebGPU.
5. CanvasKit coexistence costs remain unmeasured without a fetch.
6. skia-safe GPU backends remain unmeasured without a fetch.
7. GPUI already pulls cosmic-text and rustybuzz transitively.
8. Export locks already carry rustybuzz and ttf-parser transitively.
9. tiny-skia 0.11.4 already sits in the local cargo cache.
10. No candidate ships a Devanagari font file in this repo.

## Fetch approval list

1. `skia-safe` plus prebuilt Skia binaries (large download).
2. `vello` plus transitive crates (source download).
3. `canvaskit-wasm` npm package (WebAssembly download).
4. One OFL Devanagari font file for repo fixtures.
5. Approval allows isolated `tools/` crates only.

## Limitations

1. Editor preview captures at 1080p and 4K remain pending.
2. Animated caption fixtures remain unmeasured in the prototype.
3. Gradient and glow fixtures remain unmeasured in the prototype.
4. GPU readback and upload costs remain unmeasured.
5. p50 and p95 latency need sustained playback runs.
6. Memory measurements need dedicated instrumentation runs.

## Recommendation

1. You adopt the hybrid shaping path first.
2. rustybuzz plus ttf-parser fix shaping and face resolution.
3. tiny-skia paint needs batching work before production use.
4. You run the Skia prototype after fetch approval.
5. You decide Vello only after the wgpu upgrade question.
6. You keep the existing renderer as control throughout.

## Decision

1. Full-resolution editor evidence does not exist yet.
2. Two candidates lack any measurement.
3. GPU integration costs lack measurements.
4. The qualification gate therefore fails.
5. Phase 1 remains blocked until reviewers approve fetches.
