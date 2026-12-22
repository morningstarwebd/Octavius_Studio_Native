# PREMIUM QUALITY ENGINEERING OPPORTUNITIES

What would make Octavius feel and perform like a professional NLE, derived from the defects
and architecture found in source. Each item states the quality standard, the current state,
the engineering decision and the expected benefit. No item is a feature request for its own
sake.

## 1. One render semantics (highest leverage)

**Standard:** a frame looks the same in preview and export, on GPU or CPU, for every effect,
transition, mask and nested clip.

**Current:** CPU and GPU are independently maintained kernels. Source-identified divergences:
merged-clip GPU path (wrong entries/effects/opacity), mask coordinate space under
rotation/flip, additive blend, 54 effect kinds approximated by 7 generic family shaders,
3 transitions advertised as GPU-supported with no GPU arm.

**Engineering decision:** declare one reference implementation (CPU) and enforce GPU parity as
a contract: per-kernel golden frames for every effect/transition kind; parity tests that
**fail** when no adapter is available instead of silently passing; an explicit
`Approximated` capability flag surfaced in the UI/export preflight for any family shader.
Then either implement dedicated GPU kernels for the high-traffic kinds or route them to CPU
deterministically.

**Benefit:** removes the largest class of "looks different after export" defects and makes
the effect catalogue trustworthy. **Cost:** high (kernel work + test infrastructure).

## 2. Colour pipeline: one truth, then HDR

**Standard:** one documented colour convention from decode to display/export; HDR delivered
when the source is HDR.

**Current:** SDR Rec.709 output only; two PQ normalisations (100-nit vs 203-nit); global
grading and Lumetri disagree on exposure/contrast/white-balance units; user LUT has no
render-graph stage; BT.709 decoded with the sRGB curve.

**Engineering decision:** (a) pick one PQ/white-point convention, delete the other, and add a
cross-module test; (b) define one parameter contract for grading controls (stop-based
exposure, etc.) and port both kernels to it; (c) add a first-class LUT node to the render
graph; (d) extend the frame contract with HDR metadata and a Rec.2100 output path (the colour
library already supports it).

**Benefit:** professional colour fidelity and HDR delivery; removes user-visible semantic
drift between two panels that look the same. **Cost:** medium-high.

## 3. Precision profiles as a real contract

**Standard:** a "quality" mode either renders correctly or refuses clearly.

**Current:** the FP16 quality profile qualifies only 6 transition kinds and has no CPU
fallback; GPU/CPU mask semantics differ; two FP16→RGBA8 conversions exist at the preview
boundary.

**Engineering decision:** complete the FP16 transition set or publish the exact qualified
list in the UI and preflight; unify the preview-boundary conversion; test every profile ×
transition combination.

**Benefit:** quality mode becomes dependable rather than a trap. **Cost:** medium.

## 4. Playback quality and honesty

**Standard:** smooth, in-sync playback with visible, accurate diagnostics.

**Current:** one render worker, newest-wins ring, video-anchored sync, strong Rust
instrumentation, but final WebView paint latency unmeasured; speculative prime compiled out;
paused-variant warm is a stub; Source monitor uses a dt clock with blocking decode.

**Engineering decision:** build the measurement first (end-to-end frame latency from the
existing instrumentation), then restore speculative prime and the paused-variant warm, and
move Source-monitor decode off the UI-clock path.

**Benefit:** improves perceived responsiveness where it is actually limited, without guessing.
**Cost:** medium.

## 5. Audio path parity

**Standard:** the same mix renders identically through the realtime and export paths.

**Current:** two render paths with different resamplers; RNNoise only in Audio Lab while the
export rack uses a different denoiser; forced alignment unused; LLM caption refiner is an
identity stub.

**Engineering decision:** one resampler for both paths with a bit-parity test at non-native
rates; document which denoiser is canonical or expose both by name; remove or implement the
stubs.

**Benefit:** trustworthy audio output; removes silent quality differences between monitoring
and delivery. **Cost:** medium.

## 6. Export reliability

**Standard:** what you choose is what you get, and the file is valid or the export fails loudly.

**Current:** extension collapse to `.mp4` for MXF/AVI/FLV/TS/Ogg/EXR/DPX/Targa; sequence
exports cannot pass the single-file save dialog; bake job can substitute a `lavfi` placeholder
and report success; `AccelMode` accepted but never read; presets/`ExportPause` advertised with
no implementation; two pipelines and three job-state owners.

**Engineering decision:** fix output path/extension mapping and sequence export; make
placeholder substitution an explicit error; delete or implement advertised options; retire
the legacy WS pipeline or the new one (one job-state owner).

**Benefit:** export trust is the core professional contract. **Cost:** low-medium.

## 7. Editing-core correctness

**Standard:** every edit either changes the project or is a clean no-op; undo matches intent.

**Current:** no-op roll/slip/slide create undo entries; `is_undoable` and `OperationClass`
disagree; three speed models; `SPLIT_CLIP.temporaryIds` ignored; trim drops transitions below
100 ms though the minimum is 0.5 ms; unknown transition kinds accepted.

**Engineering decision:** one classification authority for undoability (test all 118
commands); return "no change" from no-op ops; unify the speed model in one function; honour
temporary ids; align thresholds; validate transition kinds in the reducer.

**Benefit:** undo quality and edit predictability. **Cost:** low-medium.

## 8. Persistence and recovery

**Standard:** no data loss, no false "dirty", no silent protection gaps.

**Current:** boot hydrate skips the publication gate and leaves `saved_revision = 0` vs
revision 1; no Rust autosave timer; recovery start failure silently discarded; `clean_exit`
never persisted; a clean leftover session can be offered as a crash candidate.

**Engineering decision:** advance `saved_revision` on hydrate (or document why not); move the
autosave cadence into Rust; log/notify recovery start failures; persist `clean_exit` before
deleting the directory or classify by lock only.

**Benefit:** removes the "snapshot of an unmodified project" and missing-crash-protection
classes of bug. **Cost:** low.

## 9. Undo scalability

**Standard:** an undo step is O(touched content), not O(project).

**Current:** exact inverses for only 7 command variants; everything else whole-project
snapshots under a 120-entry / 64 MiB cap.

**Engineering decision:** extend the delta-based history to the remaining high-frequency families
(effects, keyframes, masks, transitions) using the existing `Clips`/`Patch`/`Split` entry kinds.

**Benefit:** undo depth and edit latency on large projects. **Cost:** medium-high.

## 10. Test integrity and CI

**Standard:** green means evidence.

**Current:** GPU/parity tests silently pass without an adapter; 378 frontend test files are
not run by CI; only 3 effects and 2 transitions are parity-covered; three Tauri command
modules have zero tests.

**Engineering decision:** require adapters (or skip with a failing summary), add UI tests to
CI, broaden parity coverage, test the untested command modules.

**Benefit:** prevents false confidence; catches regressions like KI-01 earlier. **Cost:** low-medium.

## 11. Typography and text quality

**Standard:** broadcast-quality text layout and consistent rendering.

**Current:** rustybuzz shaping + ab_glyph rasterisation, 991 faces; known text-glyph golden
drift recorded historically; caption templates 31.

**Engineering decision:** fix the golden drift with a pinned rasteriser contract; add
subpixel/colour-fringe policy; verify caption export fidelity per template.

**Benefit:** professional-looking titles and captions. **Cost:** low-medium.

## 12. Interaction consistency

**Standard:** one menu system, one drag system, one shortcut registry, persistent layout.

**Current:** 4 context menus, 3 drag mechanisms, 12 registered shortcuts vs 29 ad-hoc
listeners + 34 JSX handlers, panel sizes not persisted, <1024 px drops core panels.

**Engineering decision:** adopt one primitive per concern; make the shortcuts dialog derive
from the real map; persist split sizes; define a compact layout that keeps the timeline.

**Benefit:** the editor feels designed rather than accreted. **Cost:** medium.

## 13. Architecture hygiene

**Standard:** no duplicate authorities, no dead legacy surfaces.

**Current:** TS and Rust reducers, two grading engines, two snap engines, Slint-era modules
with no consumer, unused ops modules, duplicated `#[cfg(not(test))]` attributes, one command
registered twice.

**Engineering decision:** keep the TS reducer only as an explicitly-labelled optimistic
projection with a generated parity suite against Rust; delete Slint-era and unused modules;
fix registrations.

**Benefit:** reduces maintenance cost and divergence risk. **Cost:** low-medium.

## 14. Differentiators worth investing in (not mere parity)

These are areas where Octavius's architecture could exceed the incumbents if completed:

1. **Transactional editing core** (single writer, fences, receipts, batch rollback) — a
   foundation for reliable agent-driven editing and collaboration.
2. **Embedded content-addressed VCS with semantic merge** — currently disabled; enabling it
   would give project versioning that Resolve/Premiere do not document.
   (Product decision required.)
3. **Local-first AI** with no mandatory paid APIs.
4. **Deterministic rational time** throughout.

Investment in these is justified only after the correctness items above, because a
differentiator built on divergent render paths inherits the same credibility problem.

## 15. Priority ordering by quality impact

1. Render parity contract (§1)
2. Export reliability (§6)
3. Colour single-truth (§2)
4. Persistence/recovery gaps (§8)
5. Editing-core correctness (§7)
6. Test integrity (§10)
7. Precision profiles (§3)
8. Audio parity (§5)
9. Undo scalability (§9)
10. Playback measurement (§4)
11. Interaction consistency (§12)
12. Typography (§11)
13. Architecture hygiene (§13)

This order follows user-visible correctness and trust, and places architectural cleanup last
where it has no immediate quality effect.
