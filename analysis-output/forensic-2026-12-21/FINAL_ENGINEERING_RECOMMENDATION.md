# Final Engineering Recommendation

**Date:** 2026-12-21 · **Repository:** `D:/Octavius_Studio_Native` at HEAD `e0e39ab8d`, working tree dirty.
**Basis:** the forensic investigation in this directory. No implementation is authorised by this document.

---

## 1. Verdict

Octavius Studio is a **large, real NLE with a sound authority architecture and an unproven product surface**. The Rust `Store` is a genuine single writer, the render core is shared between preview and delivery, and the audio pipeline is the strongest large subsystem. But silent wrong-pixel defects exist on the default GPU path, the timeline has transaction-integrity bugs, several advertised features are unreachable, delivery validation cannot prove content, and release qualification is thin.

It is **not** production-ready, and it is **not** a rewrite case. The architecture is worth keeping; the problem is many implementations of the same concepts without executing equivalence gates.

## 2. What to preserve (do not touch without regression evidence)

| Asset | Why |
|---|---|
| Rust `Store` as sole writer + revision/epoch fencing + idempotent receipts (`dispatch_fenced.rs`) | This is the strongest correctness idea in the product. |
| One UI write path (`dispatch-facade.ts`) and the typed 118-command registry | Single boundary; parity is possible because of it. |
| Shared `EvaluationEngine` → `RenderGraph` → `RenderPipeline` for preview and export | One pixel semantic is achievable. |
| wgpu GPU renderer with `Rgba8Fast`/`Rgba16FloatQuality` and the canonical frame contract | Real, measured 0-1 LSB parity on GTX 1650/Vulkan. |
| GStreamer preview / FFmpeg export split | Deliberate single provider per path (documented). |
| Audio DSP, streaming export, master true-peak limiter | 124/124 audio tests; export/preview limiter parity tested. |
| VCS library internals (DAG, merge, fault-tolerant publication) | 623 passing tests, fail-closed design. |
| IPC security fundamentals: tokenized project I/O, Rust-owned export paths, keyring secrets, path containment | Verified in source. |
| Adopted third-party components (FilmCraft-derived, RNNoise, cpal fork) and their attribution | Project decision AD-05; never remove without provenance review. |

## 3. What to unify (one owner per concept)

1. **Media inventory.** `uploads`, `media_assets` and the filesystem have independent writers and no deletion/GC. One typed inventory keyed by content identity; `uploads` becomes a view.
2. **Time domains.** Display ms, source ms, frames, rational timebase and seconds are mixed. One canonical rational time in the engine, f64 ms only on the wire, typed newtypes for source/display/frame, one conversion module with a golden matrix.
3. **Parity gate.** The current harness covers 120 operations and canonicalizes away fields that hide known divergences. Every semantic the TS mirror implements must be in the script or a dedicated cross-language test.
4. **Transition/effect capability table.** 23 unreachable arms (compiler-confirmed), five contradictory allowlists. One generated table: kind ↔ string ↔ backend tier.
5. **Keyframe sampler.** Three implementations drift. One numeric core consumed by UI, engine and evaluator.
6. **Render semantics.** CPU is the more complete reference today; every GPU clip type must pass a pixel golden against it, or route explicitly to CPU.
7. **Dispatch entry.** Fenced, unfenced, clipboard and VCS direct invokes. One entry with explicit operation classes and ordering.
8. **Persistence authority.** Five mechanisms. Declare: user file = document, recovery journal = crash only, VCS = history, LocalStorage = last resort. Remove or wire the rest.
9. **VCS/recovery switch.** One source of truth, not a Rust constant plus a TS copy.

## 4. What to replace

- **Presence-based export validation** → decode multiple frames, compare content, verify audio duration/non-silence, verify requested codec/container.
- **One-shot preview resampler** → the streaming, flushed, delay-compensated resampler the export path already uses.
- **Whole-buffer sequence export** → streaming frame output with a `%06d` pattern, or remove sequence formats.
- **LocalStorage-only cross-launch persistence** → a real, tested recovery path (or explicitly remove the unreachable native one).
- **Unbounded AI provider responses** → byte- and line-bounded streaming with a live timeout.
- **Heavy synchronous IPC** → `spawn_blocking` with thin handlers.

## 5. What to remove (after proving no dynamic consumer)

Dead render caches (`RenderGraphCache`, `TransitionCache`, `renderer::parallel`), legacy `CpalSink`, native autosave ring, `BatchMemberGuard`, `preview_render::reap`, phantom `audioMeters` key, `octavius_compute_scopes` (or wire it), the unreachable legacy MenuItem/ControlItem family, the dead caption words event bus, and the empty crate directories (`octavius-audio-session`, `octavius-audio-transit`, `octavius-compat`, `octavius-plugins`, `bitstream`, `h264-backend`, `h264enc`).

## 6. Root causes behind recurring problems

1. **Many writers, no single owner per domain.** Media records, track flags, project files and transitions each have several independent writers.
2. **Duplicate semantics without executing equivalence gates.** TS vs Rust, CPU vs GPU, preview vs export, UI vs engine keyframes. The gates that exist are narrow or self-referential.
3. **Capability built ahead of product wiring.** VCS, recovery, proxy, roll/slip/slide, workspaces and panels exist in code but are unreachable, gated by constants in two languages.
4. **Whole-buffer seams.** Audio prep, export sequences, resampling, readback - correctness and latency fail at the boundaries.
5. **Verification that proves the happy path.** Export validation, parity goldens and the CI gate all share this shape.

## 7. The smallest safe sequence

| Phase | Work | Why here | Exit evidence |
|---|---|---|---|
| **0. Guardrails** | Commit the release-gate workflow/script; fix or quarantine the 5 TS + 8 shell failures; expand the parity script to ripple/locks/batch/speed/reverse | Every later change needs a gate that can fail | CI runs the expanded gate; zero unexplained red tests |
| **1. Render truth** | D-01, D-02, R-N1, R-N7 (WP-01, WP-09) | Wrong pixels invalidate every export/media measurement | GPU/CPU pixel goldens per clip type; hidden fixture |
| **2. Timeline integrity** | D-03, D-04, D-05, D-06, D-10, D-11 (WP-02) | Editing data loss must stop before persistence work | Reducer + parity tests per defect |
| **3. Delivery truth** | D-12..D-15, EXPORT-N1/N2/N3/N5/N6/N18 (WP-03) | An export that can be wrong silently is a release blocker | Negative validation fixtures; sequence export works or is removed |
| **4. Media & persistence lifecycle** | D-22..D-26, MEDIA-N1, PERS-N1/N2, VCS-N2, D-27..D-31 (WP-04, WP-07) | Both media and VCS persist user data; do them together | One inventory, delete+GC, reopen round-trip, three representations agree |
| **5. Preview & audio seams** | PREV-N1, AUDIO-N1/N6, D-18..D-21 (WP-05, WP-06) | Experience and A/V correctness after truth | Prep budget, window continuity, 1080p delivery, device formats |
| **6. Lifecycle & startup** | D-32, D-33, D-34 (WP-08) | Resource leaks and stale markers | Repeated start/stop leaves nothing behind; one reconcile |
| **7. CI & release** | D-41, D-42; installer; clean-machine test (WP-12) | Cannot claim release without it | Full suites in CI; installed artifact on a clean VM |
| **8. Licensing & security** | D-37, D-38, D-39, D-40, D-36 (WP-13) | Legal/supply-chain release blockers | Notices + source offer; verified updates; hardened fetch |
| **9. Dead surface removal** | WP-14 | Last, so nothing needed by earlier fixes is deleted | Full suites green after each batch |

Phases 1 and 2 can run in parallel; Phase 3 depends on 1; Phase 4 depends on 2; Phase 5 follows 3/4; Phase 7 follows all correctness work.

## 8. Direct answers to the required questions

1. **What is wrong with the entire application?** Its authority architecture is sound but its product integration is not: silent render defects, timeline integrity bugs, unreachable advertised surfaces, weak delivery validation, incomplete media lifecycle, and verification that proves only the happy path.
2. **What is wrong with each panel?** See `PANEL_SUBSYSTEM_MATRIX.md`. Every panel is statically reachable except the VCS/history/recovery surfaces, the legacy menu/control family and the audio meters; the Export workspace is reachable but loses project state; shortcut labels, Ctrl+S, caption regroup, caption listener cleanup and marker seek are defective.
3. **What is wrong with each subsystem?** See `DEFECT_REGISTER.json` (43 revalidated + 41 new recorded + 91 lower-severity referenced) and the per-area evidence.
4. **Which architectural decisions cause recurring problems?** §6 above.
5. **What is unnecessarily complicated or duplicated?** 11,325-line `audio_session.rs`, three keyframe samplers, five persistence mechanisms, two reducers, five transition allowlists, multiple media records, legacy export/sink/cache paths, two VCS switches.
6. **Major performance bottlenecks?** Startup preview double reconcile (~220 MB re-hashed on the main thread; setup-exit 4.5-11.5 s measured historically), audio prep (2.4-3.5 s per structural edit), per-block audio allocations, 165 main-thread IPC commands, full-file hashing per probe with no consumer, sequence export RAM buffering, main-thread base64 readback, main-thread ONNX inference.
7. **Largest cross-system impact?** Render truth (wrong pixels feed export, preview, validation and captions) and the media record ownership model (media, persistence, VCS and undo all depend on it).
8. **Which changes first?** Phase 0, then render truth and timeline integrity in parallel.
9. **What should be unified?** §3.
10. **What should be replaced?** §4.
11. **What should be removed?** §5.
12. **What should be preserved?** §2.
13. **What is still unknown?** `UNVERIFIED_AND_BLOCKED.md` - notably live UI/runtime behaviour, real performance under load, caption accuracy, VFR impact, SSRF exploitability, the root cause of the VCS three-representation mismatch, and any Premiere/Resolve comparison.

## 9. Honest bottom line

The distance to a professional editor is not 1.7 million lines of despair; it is a bounded set of ownership decisions plus a verification programme. The repository already contains the hard parts: an authoritative command model, a shared render core with real GPU evidence, and a substantial audio and VCS foundation. The shortest credible path is to stop maintaining several truths for the same fact, and to make every remaining pair prove equality by execution.
