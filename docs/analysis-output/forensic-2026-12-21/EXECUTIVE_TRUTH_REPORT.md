# Executive Truth Report

**Date:** 2026-12-21
**Repository:** `D:/Octavius_Studio_Native` · branch `production-readiness` · HEAD `e0e39ab8d` · working tree dirty (77 modified tracked files, 41 untracked, 0 staged). Nothing was reset, cleaned, staged or committed.
**Investigation:** read-only forensic pass. Source is truth; documents are claims. Every runtime number below was executed in this session on this machine unless labelled historical.

---

## 1. What Octavius Studio actually is

Octavius Studio Native is a **real, large, hybrid non-linear video editor**: a Next.js/React/TypeScript UI, a Tauri 2 Windows shell (~275 IPC commands), a Rust editing engine (`rust/engine`, 15 packages) holding the authoritative project state, and a Rust export/render stack (`rust/export`, 20 packages) sharing evaluation and rendering between preview and delivery.

It is **not** a professional production-ready editor today. Its architecture is stronger than its product integration: the authority chain is sound and the render/audio cores are real, but several shipping behaviours are silently wrong, a number of advertised product surfaces are compiled-but-unreachable, and the verification story is far thinner than the test count suggests.

## 2. Measured scale (this repository, this session)

| Fact | Measured |
|---|---|
| Files (excluding `.git`, `node_modules`, `target`, build output) | **10,109** |
| Text lines in the tree | **2,538,829** |
| Rust | 1,760 files · **658,239** lines (617,408 non-blank) |
| TypeScript / TSX | 1,073 / 384 files · **202,847 / 84,121** lines |
| JSON / Markdown | 1,156,795 / 235,014 lines |
| Rust files over 400 / 1,000 lines | **549 / 112** (project standard is 400) |
| Largest Rust file | `octavius-playback/src/audio_session.rs` · **11,325 lines** |
| Rust test attributes (`#[test]`, `#[tokio::test]`) | **6,638** |
| TS test files | **376** |
| Cargo packages | engine **15**, export **20** |
| Tauri IPC commands | **275 defined = 275 registered**, 0 duplicates; 118 `EditorCommand` variants |
| AppState fields | **72** |

**On the "approximately 1.7 million lines" premise:** it is not supported as a locally-authored source figure. The whole tree is ~2.54M text lines, but ~1.16M are JSON (mostly generated inventories/assets) and 235k are Markdown. Source-like lines total ~978k, including vendored Rust (`cpal`, `rnnoise`) and the FilmCraft donor tree. A 2026-12-13 forensic report reached the same conclusion independently.

## 3. What genuinely works (runtime evidence)

Executed this session (details and logs in `BENCHMARK_BASELINE.json`):

- **Editor TypeScript suite:** 4,150 tests / 54 suites - **4,145 passed, 5 failed** (284 s). `tsc --noEmit` is clean.
- **Tauri shell library suite:** 1,358 tests - **1,348 passed, 8 failed, 2 ignored** (26 s).
- **Engine:** `octavius-core` 324/324 · `octavius-app` 290/291 (1 ignored) · `octavius-media` 36/36 · `octavius-format` 27/27 · `octavius-preview-cache` 74/74 · playback frame cache 24/24.
- **VCS library:** 623 passed, **4 failed** across 81 targets (`octavius-vcs`).
- **Render/export:** `ner-renderer` 473/473 · `ner-evaluation` 435/436 · `ner-gpu` executor 74/77 (2 load flakes, both pass isolated) · `ner-gpu` lib 38/38 · `ner-render-graph` 12/12 · `ner-runtime` 58/58 (including real FFmpeg end-to-end exports with caption-to-pixel and audible-audio assertions) · `ner-audio` 124/124 · six small crates 157/157.
- **Bridge wiring gate: PASS** (275/275 commands, 238 UI callers, 212 allow-listed). **Timeline parity: PASS** (120 operations, 8 rates, 0 diffs).

Total executed: **≈8,286 tests, 18 failures**, of which 2 are load-sensitive GPU flakes that pass in isolation. The rest are reproducible.

What is genuinely complete and credible: the Rust-authoritative command model with revision/epoch fencing and idempotent receipts; the CPU/GPU render core with real GTX 1650/Vulkan parity evidence; the audio DSP and streaming export path; the VCS library internals; and the IPC security fundamentals (single-use project-I/O tokens, Rust-owned export paths, keyring secrets).

## 4. What is broken or silently wrong (P0/P1)

| ID | Finding | Evidence |
|---|---|---|
| D-01 | Merged/compound clips render **fully transparent on the GPU path** (CPU renders them). | Source, independently re-verified |
| D-02 | **Hidden video tracks still render**; preview and export never read the flag. | Source, independently re-verified |
| D-37 | Bundled **FFmpeg is GPLv3** with no corresponding-source offer found. | Licence file + bundle config, verified |
| D-03 | Ripple trim moves clips on **locked** tracks. | Source, verified |
| D-04 | **Undo during an open batch** corrupts history. | Source, verified |
| D-05 | Ripple delete wipes track **solo** and **applied effects**. | Source, verified |
| D-12 | **Image-sequence export cannot work** in the Tauri path (no `%` pattern) and buffers the whole render in RAM first. | Source, verified |
| D-15 | Export validation is presence-based: black/wrong content, wrong codec/container and short audio pass. | Source |
| D-18 | Audio session preparation 2.4-3.5 s typical, rebuilt on every structural edit, no window reuse. | Historical instrumentation; mechanism source |
| P-N1 | **4 MiB delivery gate drops every frame larger than 1024×1024** even with zero bytes in flight. | Source + arithmetic, verified by lead |
| R-N1 | **Opacity applied twice on GPU** for text/caption (and shape/matte with a dest rect). | Source mechanism verified; no pixel test |
| R-N7 | FP16 quality profile supports 7 transition kinds, but preflight gates none → mid-export failure. | Source verified |
| N-01 (export) | Missing-source guard uses window **length** as an absolute time → marked-range exports can silently contain missing footage. | Source arithmetic verified |
| D-22 | Extracted-audio dedupe returns **seconds as `duration_ms`** → companion trim collapses. | Source |
| D-27 | **VCS and native crash recovery unreachable** in release builds (kill switches off). | Source verified |
| D-28 | **Ctrl+S silently does nothing** (bound to the disabled VCS client, `preventDefault`). | Source verified |
| D-17 | No preview parity oracle; `PROOF_RECORDED=false`. | Source verified |
| D-41 | CI runs a minority of suites; the release gate builds no artifact; the release-gate workflow and script are **untracked**. | Source verified |
| D-43 | Caption accuracy unmeasured (real-audio eval ignored, no model/audio committed). | Source |

## 5. Built but not reachable

VCS product surface (34 commands registered, both switches off) · native crash recovery (Rust commands functional, gated by the TS VCS switch) · roll/slip/slide (reducers exist, no UI producer) · proxy/optimized media (library only) · media removal/GC (no command) · workspace save/load · audio meters · the legacy MenuItem/ControlItem family · `octavius_compute_scopes` · native autosave ring · several dead render caches.

## 6. What is missing

Proxy generation end-to-end · media deletion and garbage collection · a preview parity oracle · measured caption accuracy · live UI/WebView2 end-to-end tests · clean-machine install/upgrade evidence · a real release artifact · 10-bit/HDR delivery formats · cross-project media dedupe · a storage budget for project media.

## 7. Verification truth: what a green suite proves

The Rust and TS suites prove logic-level contracts per crate and pure helpers. They do **not** prove:

- live UI behaviour (zero browser-level specs exist);
- preview/export pixel parity (the golden manifest is native-GPU self-comparison);
- audio fidelity or loudness parity (no such test);
- crash recovery (unreachable), VCS product path (disabled), multi-format media (two H.264 MP4s, one WAV and a PNG are the only fixtures);
- packaged/bundled application behaviour, installation, or upgrade;
- the full export workspace or the full playback suite (the latter cannot run single-process on this 8 GB host).

The CI gate additionally runs only: bridge wiring, canonical parity subset, engine metadata, timeline parity, four engine `--lib` packages and five shell filter groups.

## 8. Documentation drift (measured)

- `Readme.md`: claims **249** IPC commands (measured 275), 12 engine / 18 export crates (measured 15 / 20 packages), 54 AppState fields (measured 72), and a bridge gate "FAIL 56 problems" (currently **PASS**).
- `KNOWN_ISSUES_AND_BLOCKERS.md` KI-21: audio_session 10,289 lines (measured 11,325); 371 files >400 (measured 549).
- Prior audit D-42: "29 pre-existing editor failures" - current run shows **5**.
- Prior audit's "34 s audio prep" and "+3.5 dB Hann gain" do not hold up (no evidence in the repo; the correct Hann² figure at 50% hop is 0.5-1.0 gain, mean 0.75).

## 9. Position against professional editors

Capability comparison only (Premiere Pro and DaVinci Resolve are not installed here; Adobe's hardware-decode help page returned HTTP 403 and the Resolve manual PDF was not parsed). Against documented product behaviour, Octavius has the architectural ingredients of a professional NLE (authoritative state, shared render core, real audio pipeline) but lacks the correctness guarantees, media lifecycle, proxy workflow, delivery formats, and release qualification that define professional reliability. Open-source references (Kdenlive/MLT, Shotcut) show a useful contrast: they concentrate multimedia complexity in one proven framework, while Octavius owns its engine and currently carries several competing implementations of the same concepts.

No performance comparison is claimed. Octavius's own measured baseline: startup setup-exit **4.5-11.5 s** (preview service binding dominates, 3.2-8.5 s after the governor), first IPC-ready **5.3-149.7 s** in recorded runs (two exceeded the 120 s watchdog); preview cache reconcile hashes **689 files / 220.9 MB** twice at startup.

## 10. Release position

**Not release-ready.** The blockers are: silent wrong pixels on the default GPU path (D-01, D-02, P-N1, R-N1), timeline data-integrity defects (D-03/04/05), delivery trust (D-12, D-15, N-01), dead advertised surfaces (VCS, recovery, sequence export, Ctrl+S), and licensing (D-37).

The smallest safe sequence is in `FINAL_ENGINEERING_RECOMMENDATION.md`: render truth → timeline integrity → delivery truth → media/persistence lifecycle → audio windowing → lifecycle/shutdown → CI/release qualification → licensing/security.

## 11. Limitations of this report

No live application launch was performed; no Premiere/Resolve execution exists; the full playback suite is unrunnable on this 8 GB host; caption accuracy and proxy workflows need assets that are not in the repository. Every unverifiable item is listed in `UNVERIFIED_AND_BLOCKED.md`. No percentage score is asserted as measurement.
