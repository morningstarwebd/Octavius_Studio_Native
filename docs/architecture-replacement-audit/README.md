# OCTAVIUS STUDIO — ARCHITECTURAL REPLACEMENT & ENGINEERING SIMPLIFICATION AUDIT

**Status:** read-only investigation report (untracked; no production code, manifests, lockfiles, or tracked docs modified)
**Repository:** `D:\Octavius_Studio_Native` @ `838c75a0f`
**Date:** 2026-12-16
**Predecessor:** `docs/quality-audit/*` (six quality-audit reports) — used only as a lead list; every architectural claim below was re-verified against source.

## Evidence legend

| Tag | Meaning |
|---|---|
| **[SRC]** | Source-confirmed at HEAD: file, line, or measured count from the tree |
| **[DOC]** | Documentation-supported (project docs, upstream project documentation) — not independently executed |
| **[REC]** | Engineering recommendation / architectural judgement |
| **[UNV]** | Unverified assumption — needs a spike, benchmark, or runtime measurement before commitment |

No build, test suite, benchmark, or media fixture was executed. Every line count, kind count and file:line reference is reproducible from the tree with `git`/`wc`/`grep`. No runtime performance or quality improvement is claimed as measured.

## Scope of the question

This audit does **not** ask "how do we improve each subsystem?" It asks:

> For every responsibility in Octavius, should the code that owns it **exist at all**, should a **proven technology own it**, should **duplicates be consolidated**, or does the custom implementation **genuinely earn its place**?

Decision vocabulary: **REMOVE · REPLACE · CONSOLIDATE · RETAIN · INVESTIGATE**.

## Headline findings

1. **The repository carries more dead or single-use mass than its product surface suggests.**
   - `vendor/transit` = **379,142 Rust lines** of an embedded DAW engine. The shell declares `transit-audio-backend` and `transit-audio-wasapi` in `apps/desktop/src-tauri/Cargo.toml:114-115`, but **zero source files reference `transit_`** — only the vendored `cpal` fork (`15,198` lines) is actually used. **[SRC]**
   - `craft-audio` (60,183 lines, 167 files) + `craft-media` (35,444 lines, 90 files) + `craft-xml` (3,116 lines) are reachable in the shell only through one call site: float32 WAV encode/decode in `commands/audio_lab.rs:132-143` and an `AudioBuffer` type alias in `octavius-audio-lab-core`. No file outside those crates references `craft_media`, `craft_xml`, or `craft_docpath`. **[SRC]**
   - Empty stub crates/dirs: `octavius-compat`, `octavius-plugins`, `octavius-audio-session`, `octavius-audio-transit`, `bitstream`, `h264-backend`, `h264enc`, `apps/native-gpui`, `filmcraft-main`, `Trimora_v2`, `native/cef-host`. **[SRC]** (dir listing)

2. **Every major processing responsibility has two implementations.**
   - Decode: GStreamer preview (`gstreamer_provider.rs`, 2,859 lines) vs FFmpeg-CLI-per-frame export (`video_provider.rs`, 994 lines, `-ss … -frames:v 1`). **[SRC]**
   - Audio: live `AudioSession` (`audio_session.rs`, 10,802 lines) vs offline `AudioMixer` (`audio/src/lib.rs`, 3,587 lines) + a second DSP stack `soundcraft-dsp` (9,420 lines). **[SRC]**
   - Text: Skia painter vs legacy painter, plus two advance models. **[SRC]**
   - Colour: `ner-color` transforms vs `renderer/src/grading.rs` u8 sRGB math + a GPU grading shader. **[SRC]**
   - Compositing: wgpu executor vs a 39,656-line CPU renderer with its own 128 effect kernels and 121 transition kernels. **[SRC]**
   - State: Rust `octavius-core` reducer vs TypeScript `reducer.ts` (2,324 lines / 90 KB) twin. **[SRC]**
   - Preview presentation: native Win32 HWND surface vs webview WebGPU/WebGL2 blit. **[SRC]**

3. **Transition/effect metadata is replicated across ~9 hand-maintained locations.** One transition kind is described in `evaluation/types/animation.rs`, `evaluation/types/transitions.rs`, `evaluation/transition_catalog.rs`, `octavius-core/transitions_registry.rs` (generated, 3,467 lines), GPU match arms, CPU match arms, preflight capability tables, and TS catalogs. Verified counts at HEAD: `SUPPORTED_TRANSITION_KINDS` = **48** unique, `CPU_IMPLEMENTED_TRANSITION_KINDS` = **121**, `CPU_ONLY_TRANSITION_KINDS` = **85**, `VERIFIED_TRANSITION_KINDS` = **133** unique (155 entries), `KNOWN_TRANSITIONS` = **133**, `EffectKind` = **156** variants, `CPU_EFFECT_KINDS` = **128**, GPU-supported effects = **105**, CPU-supported effects = **155** (includes audio rack). The earlier quality audit's "96 kinds / CPU-only empty" is wrong. **[SRC]**

4. **The 8-bit frame contract is systemic, not local.** Decoder RGBA8 → GPU `Rgba8UnormSrgb` targets → CPU `Vec<u8>` canvas → 8-bit encode, while 10-bit output profiles are declared. `ColorInfo` is referenced **zero** times outside `crates/color`. **[SRC]**

5. **The largest simplification opportunity is not a new library — it is deletion + single ownership.**
   - Removing `craft-*` + `transit` + unused shell deps retires **≈ 478,000 lines** of Rust that are dead or single-use (≈ 59% of the 809,036 Rust lines measured across the 35 engine/export crates plus the vendored tree) without removing a user-facing feature. **[SRC]** counts; **[REC]** that no feature depends on them beyond the traced call sites.
   - Replacing generic VCS plumbing, custom codecs/demuxers, custom loudness analysis, and duplicated CPU kernels with established owners is the second tier.

## How this report is organised

| File | Deliverable |
|---|---|
| `01_INVENTORY_AND_DEPENDENCY_MAPS.md` | A. Complete subsystem inventory · B. Current architecture & dependency maps |
| `02_DECISION_REGISTER.md` | C. Remove / Replace / Consolidate / Retain / Investigate register (R-01 … R-18) |
| `03_TECHNOLOGY_AND_TARGET_ARCHITECTURE.md` | D. Technology comparison · E. Proposed target architecture |
| `04_DELETION_LIST.md` | F. Explicit list of crates/packages/services/pipelines to delete or retire |
| `05_MIGRATION_RISK_VALIDATION_ROADMAP.md` | G. Migration dependency graph · H. Risk & compatibility · I. Validation plan · J. Prioritised roadmap |

## Constraints preserved throughout

Windows desktop · Tauri shell · offline-first · no mandatory paid AI APIs · no unnecessary cloud dependency · practical on 8 GB RAM / GTX 1650 / i5 · CPU/GPU workload split · sustainable Rust + TypeScript. **[DOC]** (project requirements)

## Honest verdict

- The audit found a **coherent core** worth keeping: Rust authority, wgpu, GStreamer preview provider design, Tauri shell, content-addressed media store, atomic export promotion, deterministic frame timing.
- The audit also found **large amounts of code that should not exist in the target architecture**: vendored unused DAW engine, unused codec/demuxer libraries, duplicate CPU renderer kernels, duplicate state reducers, parallel registries, dead stub crates.
- Recommended posture: **delete dead weight first (no behaviour change), then consolidate ownership subsystem by subsystem behind parity harnesses, then adopt the few replacements that have a demonstrated owner (GStreamer pipeline, OCIO + float, Skia/ICU text, forced-aligner captions, git-backed history investigation).**
