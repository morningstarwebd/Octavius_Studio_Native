# Octavius Studio — Full Repository Forensic Engineering Audit

**Date:** 2026-12-13
**Repository:** `D:\Octavius_Studio_Native`
**Branch:** `rename/catalogue-rebrand`
**Commit:** `eee9ca42788d00585825772aa4d1612ae71fe3d9`
**Working-tree state at audit start/end:** dirty — 179 `git status --porcelain` lines, 246 untracked files. Preserved untouched by the audit (status count identical before and after all test runs; Cargo target dir is external: `D:\octavius-tauri-target`).
**Engagement type:** audit-only, source-first. No source code modified during the audit. This file was created at explicit user request after the audit to record its details in documentation.
**Coverage ledger (machine-readable):** `C:\Users\jishu\AppData\Local\Temp\opencode\octavius-coverage-ledger.csv` (6,898 rows: path, size, lines, disposition) plus generator `audit_ledger.py` in the same temp directory. Copy these into a durable audit workspace before the temp directory is cleaned.

> **Honest scope statement:** This is a staged audit, not a completed full-read of every line. Stage 1–3 (baseline / tool discovery / inventory) are complete for the tracked tree. Stages 4–8 (architecture, modules, execution paths, mathematics, appropriateness) are covered by four independent read-only sub-audits plus direct re-verification of every headline finding in source. Stage 11 test execution covered two Rust crates and the TypeScript suite. Per-file full reading of all 6,898 tracked files was **not** done and is not claimed anywhere below. Outstanding work is listed in §Q.3.

---

## A. Repository Baseline

**Counting methodology:** `git ls-files` (tracked files only). A “line” is a physical line in a UTF-8-readable, non-NUL-byte file. Lockfiles, binaries, generated JSON inventories, documentation, tests, and vendored source are counted **separately** and never presented as locally authored source. `filmcraft-main/` and `Trimora_v2/` exist on disk but are gitignored/untracked and are excluded from tracked counts.

| Metric | Measured |
|---|---|
| Tracked files | **6,898** |
| Tracked bytes | **645,031,997 B (~615 MiB)** |
| `.git` directory size | 3,525.3 MB (~3.4 GiB) |
| Tracked text lines (all kinds) | **2,001,008** |
| Rust `.rs` | 2,731 files · **905,184 lines** — src 1,981 files / 690,929 (includes inline `#[cfg(test)]` modules and vendored transit src) · tests-dir 712 / 204,639 · examples 32 / 8,474 · other 1,142 |
| TypeScript `.ts` | 1,092 files · **201,236 lines** |
| TSX `.tsx` | 492 files · **102,186 lines** (TS+TSX: src 1,220 / 238,770; tests 364 / 64,652) |
| JavaScript `.js` / `.mjs` | 21 / 1,582 and 159 / 15,223 |
| JSON | 415 files · 411,745 lines (docs 193,370; rust/other 125,407; specs 59,673; apps 24,164) |
| Markdown | 825 files · 170,123 lines |
| C / H (mostly vendored opus + headers) | 137 / 42,165 and 68 / 27,821 |
| `.transit` | 24 files · 43,985 lines |
| Lockfiles | 6 tracked · 29,197 lines |
| Python / PowerShell / CSS / HTML / TOML | 63 / 7,832 · 16 / 2,306 · 3 / 1,266 · 7 / 583 · 92 / 2,814 |
| Binary (NUL-byte heuristic) | 557 files: PNG 488 · 67,012,496 B; EXE 4 (see below); WASM 1 · 32,232,419 B (`ffmpeg-core.wasm`); MP4 6 · 32,382,851 B; F32 14; TTF 12 · 4,709,912 B; DOCX 11 |
| Vendored transit (`rust/engine/vendor`) | 1,645 files · 503,901 text lines · 23,235,996 B (src-like 1,182 files / 387,383 lines incl. vendored opus C) |
| Docs tree | 1,473 files · 364,484 text lines · 78,977,599 B |
| Tracked `ffmpeg.exe`/`ffprobe.exe` (LFS) | **2 unique binaries duplicated at 2 paths** — `apps/desktop/src-tauri/ffmpeg-9.0.2-essentials_build/bin/` and `rust/export/crates/decoder/ffmpeg-9.0.2-essentials_build/bin/` — 105,423,872 B + 105,221,120 B each copy |
| Untracked (not ignored) | 246 files (docs 231, specs 4, analysis-output 3, apps 3, rust 2, scripts 2, tools 1) |
| Igignored donor trees on disk | `filmcraft-main/` (`.gitignore:208`), `Trimora_v2/` (`.gitignore:255`) — 0 tracked files |
| Submodules | None (no `.gitmodules`) |
| Git LFS | Only the 4 ffmpeg executables above |
| Worktrees | Main + `phase2b-color-matte` + `p0-4-recovery-spec` (listed by `git worktree list`) |
| Root `Cargo.toml` | 0-byte tracked file; Tauri shell declares its own `[workspace]` to be immune to it (`apps/desktop/src-tauri/Cargo.toml:161-167`) |

### A.1 Size by owning tree (tracked, corrected bucketing)

| Tree | Files | Text lines | Bytes | Src-like lines (excl. `/tests/`, `.test.`) |
|---|---:|---:|---:|---:|
| `rust/engine/vendor` (transit + cpal fork) | 1,645 | 503,901 | 23,235,996 | 387,383 |
| `docs` | 1,473 | 364,484 | 78,977,599 | 9,402 |
| `apps/editor-ui` | 1,561 | 331,424 | 46,678,261 | 232,978 |
| `rust/engine` excl. vendor | 667 | 310,915 | 12,393,580 | 146,185 |
| `rust/export` | 671 | 249,722 | 225,023,954 | 173,924 |
| `apps/desktop` | 291 | 118,573 | 215,298,378 | 93,339 |
| `specs` | 53 | 60,104 | 1,797,695 | 0 |
| `apps/native-gpui` | 75 | 25,379 | 895,620 | 16,957 |
| `verify` | 294 | 14,571 | 39,767,093 | 5,231 |
| `power-word-detection` | 69 | 8,353 | 358,064 | 5,422 |
| `connector` | 63 | 5,391 | 226,358 | 3,849 |
| `tools`, root files, `native`, `packaging`, `scripts`, `.github`, `.cargo`, `dev` | 41 | ~6,300 combined | ~300k | ~2,600 |

**First-party src-like total ≈ 663k lines** (146k + 174k + 233k + 93k + 17k), including font data tables and inline test modules inside `src/`.

> **Premise verdict — “approximately 1.7 million lines of locally developed code”: CONTRADICTED.** 2,001,008 tracked text lines exist, but ~504k are vendored transit, ~412k are JSON inventories, ~170k are Markdown, and ~70k are vendored C/H. The defensible locally-authored source figure is ≈663k src-like lines. Minified bundles, lockfiles, binaries, and vendored trees were not counted as authored source anywhere in this report.

### A.2 Largest source files (tracked `.rs/.ts/.tsx/.js/.mjs/.py/.c/.h`)

| Lines | File |
|---:|---|
| 10,762 | `rust/engine/crates/octavius-playback/src/audio_session.rs` |
| 4,717 | `rust/export/crates/mask-intel/onnxruntime_c_api.h` (vendored header) |
| 3,586 | `rust/export/crates/audio/src/lib.rs` |
| 3,467 | `rust/engine/crates/octavius-core/src/transitions_registry.rs` |
| 2,859 | `rust/export/crates/decoder/src/gstreamer_provider.rs` |
| 2,532 | `apps/desktop/src-tauri/src/preview_pipeline/tests.rs` |
| 2,330 | `apps/native-gpui/src/shell.rs` |
| 2,260 | `rust/export/crates/runtime/src/pipeline.rs` |
| 2,181 | `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts` |
| 2,161 | `rust/engine/crates/octavius-app/src/dispatch.rs` |
| 2,121 | `rust/export/crates/protocol/src/perf.rs` |
| 2,075 | `rust/engine/crates/octavius-core/src/history.rs` |
| 1,928 | `rust/engine/crates/octavius-core/src/commands.rs` |
| 1,910 | `apps/desktop/src-tauri/src/preview_loop/render.rs`; `rust/export/crates/h264enc/src/slice.rs` |
| 1,909 | `rust/export/crates/renderer/src/vendor/adopted.rs` |
| 1,707 | `rust/engine/crates/octavius-core/src/model.rs` |
| 1,701 | `apps/desktop/src-tauri/src/commands/media.rs` |
| 1,644 | `apps/desktop/src-tauri/src/browser/research_session.rs` |
| 1,415 | `rust/engine/crates/octavius-core/src/keyframes.rs` |

Files >400 lines (project limit): **937 total** (rust 667, apps 263, docs 2, verify 2, tools 1, power-word-detection 1, connector 1); >1,000 lines: 174; >2,000 lines: 16. Scoped to the three VCS crates alone (the project’s own checker scope): **90 files >400** — vcs 18, core 71, format 1 (`octavius-format/src/recovery.rs:466`).

### A.3 Dependency footprint

| Lockfile | `[[package]]` count |
|---|---:|
| `rust/engine/Cargo.lock` | 587 |
| `rust/export/Cargo.lock` | 504 |
| `apps/desktop/src-tauri/Cargo.lock` | 907 |
| `apps/native-gpui/Cargo.lock` | tracked (standalone workspace) |

Workspaces overlap (desktop depends on engine + export by path), so package counts are **not additive**. `apps/editor-ui/package.json`: **121 direct dependencies + 10 devDependencies** (Next 16, React 19, Remotion 4.0.448 suite, `@ffmpeg/*` 0.12, `@mediapipe/tasks-vision`, AI SDK, Stripe, Postgres/Kysely server routes, Zustand 5, Tailwind 4, Biome, Vitest declared but test script uses Node’s runner).

### A.4 Environment (measured, no secrets recorded)

- OS Windows NT 10.0.26300.0, AMD64; CPU Intel i5-10300H (4 cores / 8 logical); RAM 7.8 GB
- GPU: NVIDIA GeForce GTX 1650 (4 GB, driver 32.0.16.1091) + Intel UHD Graphics
- `rustc 1.97.1 (8bab26f4f 2026-07-14)`, `cargo 1.97.1`; `rust-toolchain.toml`: stable + rustfmt/clippy, target `x86_64-pc-windows-msvc`
- Node `v24.12.0`, npm `11.14.1` (root scripts delegate to pnpm; pnpm version not captured)
- Python `3.12.10` (audit instrument only)
- Cargo target dir redirected outside repo (`D:\octavius-tauri-target`)

### A.5 Workspace boundaries

- `rust/engine/Cargo.toml` — resolver 3; members: core, format, vcs, app, media, playback, compat, preview-cache, vendored `transit-*` + `craft-docpath`, audio-session, audio-transit, plugins, captions, clipping. `rust/export` is **not** a member; reused via path deps (`ner-*`, lines 49-64). Vendored cpal pinned via `[patch.crates-io]` (line 71).
- `rust/export/Cargo.toml` — resolver 2; 23 members (protocol, runtime, decoder, renderer, gpu, encoder, audio, muxer, snapshot, capabilities, evaluation, effects, color, preflight, render-graph, forensic, mask-intel, curves, curves-wasm, bitstream, h264enc, h264-backend, tests); `crates/bootstrap` excluded.
- `apps/desktop/src-tauri/Cargo.toml` — own workspace (line 167); Tauri 2 + `protocol-asset`; depends by path on engine crates and `ner-*` crates (lines 65-116).
- `apps/native-gpui/Cargo.toml` — standalone own workspace (GPUI shell, Phase 1).
- `filmcraft-main/Cargo.toml` — untracked donor workspace, not referenced by any shipped manifest.
- JS workspaces are **not** unified: root `package.json` scripts shell out to `pnpm --dir apps/desktop` / `apps/editor-ui`; lockfiles are per-package.

---

## 5. Crawl MCP Tool Capability Matrix (Stage 2)

The engagement premise (“five connected crawl MCP tools”) does **not** match this environment. Discovery (`search` over namespace `firecrawl-local`) found **one MCP server with 31 tools**, all web/external. None indexes the local repository. Relevant subset:

| Tool | Actual capability | Best use in this audit | Limitations (measured) |
|---|---|---|---|
| `firecrawl_search` | Web search | External standards (BT.709 vs sRGB) | **Failed:** environment `FIRECRAWL_CLOUD` blocks cloud pass-through (“Unset FIRECRAWL_CLOUD, or set it to auto”) |
| `firecrawl_developer_search` | Index of public repos/issues/PRs/docs | wgpu `Rgba8UnormSrgb` semantics | **Failed:** HTTP 501 |
| `firecrawl_scrape` | Fetch one URL to markdown | W3C Compositing spec | **403 bot-check** on `w3.org/TR/compositing-1/`; warning confirms cloud fetch disabled |
| `firecrawl_crawl` / `firecrawl_map` / `firecrawl_agent` | Multi-page web crawl / URL inventory / structured web research | Not applicable | Cannot crawl a local filesystem; no local-repo coverage |
| `firecrawl_parse` | Parse local HTML/PDF/Office files | Not applicable (repo is `.rs/.ts/.md`) | Supported inputs exclude source trees |
| `alexandria_library_search/read` | Curated external data providers | Not relevant | No code-index capability |

**Consequence:** repository discovery used local `grep`/`glob`/`read` plus four read-only subagents (directory-wide symbol/call-site enumeration with forced `file:line` citations). Every subagent headline claim used in a finding below was then **re-read directly** by the lead auditor before acceptance. External standards are cited from primary-spec knowledge (IEC 61966-2-1 sRGB piecewise; ITU-R BT.709 OETF α=1.099, β=0.018; Porter–Duff “over”); code-side claims do not depend on crawl retrieval, which failed as documented above. Crawl coverage of the local tree: **zero by construction** — recorded as a discrepancy against the engagement premise, not silently skipped.

---

## B. Source Coverage Ledger (summary)

Full per-file ledger: `octavius-coverage-ledger.csv` in the temp path on page 1 (6,898 rows). Dispositions used: Inspected in full · Inspected in bounded ranges · Inspected through symbol-level analysis · Generated/vendored · Third-party dependency · Build artifact · Binary/non-text · Duplicate/mechanically generated · Excluded with justification · Not inspected (limitation).

| Tree | Files | Disposition | Remaining gap |
|---|---:|---|---|
| `rust/engine/crates/octavius-vcs` | — | Bounded-range + symbol (sub-audit A); headline lines personally re-read | Tests not executed this audit (619 `#[test]` attrs counted) |
| `rust/engine/crates/octavius-core` | — | Bounded-range + symbol (sub-audits A+D); `time.rs`, `timebase`, `curves.rs:11` personally re-read | Full `reducer/`, `effects_registry/**` deep read not done |
| `rust/engine/crates/octavius-format` | — | Bounded-range (sub-audit A) + **tests executed 19/19** | — |
| `rust/engine/crates/octavius-app` | — | Symbol-level (dispatch/persistence callers traced) | Timeline-ops internals sampled |
| `rust/engine/crates/octavius-playback` | incl. 10,762-line `audio_session.rs` | Key sections read (clock, drain, underrun, cursor math); sampled | Majority of `audio_session.rs` body not line-read |
| `rust/engine/crates/octavius-{media,compat,preview-cache,plugins,captions,clipping,audio-session,audio-transit}` | — | Symbol/inventory; math sites via sub-audit D | Captions/clipping internals not deep-read |
| `rust/engine/vendor/**` | 1,645 | Vendored (transit 0.7.2 snapshot + cpal fork + opus C); inventory + attribution read | Not line-audited (third-party; byte-identical claim per `vendor/transit/TRANSIT-ATTRIBUTION.md` not re-hashed) |
| `rust/export/crates/**` | ~420 src files | Bounded-range + symbol (sub-audit B); `transform.rs`, `color.rs`, `composite.rs`, `passes.rs`, `color/lib.rs` personally re-read | `decoder/gstreamer_provider.rs` (2,859) sampled only |
| `rust/export/tests/**` | — | Inventory + counts; **not run** | Execution pending (§Q.3) |
| `apps/editor-ui/src/**` | 1,149 ts/tsx | Bounded-range + symbol (sub-audits C+D) | Most panel components inventoried, not line-read |
| `apps/editor-ui/tests/**` | 357 files | Inventory + assertion-style sampling; **suite executed** | Individual bodies mostly sampled |
| `apps/desktop/src-tauri/src/**` | ~300 | Symbol-level: **all 261 registered commands enumerated** with handler file:line | Handler bodies sampled via call-graph, not all line-read |
| `apps/desktop` (non-src) | — | Manifests/config inspected (`Cargo.toml`, `tauri.conf.json`, capabilities) | `ffmpeg-9.0.2…/`, `gstreamer-runtime/`, `browser/` resource trees: binary inventory only |
| `apps/native-gpui` | 75 | Manifest + inventory only | Standalone Phase-1 shell; not in shipping path |
| `connector/` | 63 | Manifest inspected (`@octavius/connector`, Premiere/Resolve interchange; built as pre-build step `tsc -p ../../connector/tsconfig.json`) | Source skim only |
| `power-word-detection/` | 69 | Inventory only | Not deep-audited |
| `rust/export/sdk/` | — | Manifest inspected (`@native-export/sdk`, browser SDK stub) | — |
| `specs/` | 53 | Counted; canonical-text schema sampled via CI gate | — |
| `verify/` | 294 | Gate scripts inventoried (`bridge-wiring-gate.mjs` etc.); parity media counted | — |
| `docs/` | 1,473 | Secondary evidence: counted, sampled | Not treated as proof anywhere |
| `filmcraft-main/`, `Trimora_v2/` | untracked | Gitignored donor trees present on disk; referenced as provenance in vendor headers | Excluded from tracked baseline by design |
| Binaries/assets | 557 | Counted + sized; ffmpeg duplicates hashed-by-LFS-pointer identity | Media fixtures not decoded |

**Coverage honesty:** indexing/counting ≠ auditing. Depth is concentrated on: VCS publication/merge, timing/easing/geometry/compositing/color/audio math, preview↔export parity, Tauri surface, persistence. Shallowest: GPUI shell, connector internals, vendored transit internals, most editor panel chrome.

---

## C. System Architecture Map (reconstructed from source)

```
apps/editor-ui  (Next.js 16 / React 19, static export → Tauri WebView2)
  app/layout.tsx, app/page.tsx (ssr:false → features/editor)
  State: custom EngineStore class (engine/engine-core/store.ts) + 2,181-line reducer.ts
         Zustand ONLY in 7 files (ai/*, font library, media-search) — editor project state is NOT zustand
  Dispatch: bridge/dispatch-facade.ts — local TS dispatch FIRST (synchronous, optimistic),
            native leg via native-content-driver → invokeNative("octavius_dispatch", ...)
            NO @tauri-apps/api import anywhere in src (grep-verified):
            injected window.__TAURI_INTERNALS__ (native-event-bridge.ts:50-72), 60s hang-proof timeout
        │
        ▼  206 unique "octavius_*" command strings consumed; 261 registered in Rust
apps/desktop/src-tauri  (Tauri 2 shell; app.rs:17-377 single generate_handler! macro)
  AppState.store: parking_lot::Mutex<octavius-app Store>  ← in-memory authority while running
  ├─ octavius-app (dispatch.rs) — wraps octavius-core reduce/History; format encode/atomic_write
  ├─ rust/engine
  │    octavius-core   — Project/Clip/Sequence/Track model, commands, reducer, selectors,
  │                      History (undo/redo), time.rs Tick/FrameRate, timebase.rs SequenceTimebase
  │    octavius-format — bare-JSON project file, atomic_write, autosave, recovery candidates
  │    octavius-vcs    — content-addressed snapshots/commits, DAG, 17 adapters, three_way_merge,
  │                      publication gate … DISABLED in production builds (Finding F-01)
  │    octavius-playback — scene→evaluation bridge, audio_session (10,762 lines, cpal/WASAPI)
  │    octavius-media/compat/preview-cache/plugins/captions(whisper.cpp)/clipping/audio-session/audio-transit
  │    vendor/transit  — vendored DAW engine (0.7.2 snapshot) + reviewed cpal fork
  ├─ rust/export (ner-*)
  │    protocol (ExportSnapshot v2 wire type) → snapshot (ProjectState) → evaluation (single evaluator)
  │    → renderer (CPU TimelineRenderer + donor vendor kernels) ‖ gpu (wgpu graph executor)
  │    → encoder/muxer (ffmpeg subprocess default; clean-room h264enc opt-in, still ffmpeg-muxed)
  │    decoder (ffmpeg subprocess + GStreamer provider) · audio (Symphonia+rubato+BS.1770)
  │    mask-intel (ONNX SAM2.1 via hand-rolled FFI) · color · curves(+curves-wasm) · preflight · render-graph
  ├─ Preview presentation (3 live paths + 1 historical):
  │    (1) WebView canvas blit — WebGPU probe → WebGL2 fallback (webgpu-preview-canvas.tsx)
  │    (2) octavius_render_frame PNG stills (scrub)
  │    (3) experimental child-HWND native wgpu surface (env OCTAVIUS_NATIVE_PREVIEW_SURFACE, fail-closed)
  │    (4) historical/VCS preview stream (inert while F-01 stands)
  │    Browser-only build has NO preview pixels (canvas inert outside Tauri — honest empty state)
  ├─ AI gateway (keys → OS keyring vault, never returned to JS) · browser agent (CDP child WebView2)
  └─ Export queue → ner_runtime::run_export_job (single-flight, EventSink progress, cooperative cancel)

apps/native-gpui — standalone GPUI shell (Phase 1), unreferenced by root/desktop package scripts or CI (dormant)
connector/       — @octavius/connector TS interchange pkg (Premiere/Resolve), compiled in editor-ui build step
filmcraft-main/  — gitignored donor reference tree; shipped code must have zero dependency on it
                   (rust/export/crates/renderer/src/vendor/mod.rs:4-7)
```

### C.1 Subsystem table (purpose · entry · state owner · status)

| Subsystem | Entry points | State ownership | Status |
|---|---|---|---|
| Editor UI (Next/React) | `app/page.tsx`, `features/editor` | `EngineStore` (TS), optimistic | Implemented; preview pixels only via native |
| Tauri shell | `src-tauri/src/app.rs:581` handler macro; `main.rs` | `Mutex<Store>` + playback clock thread | Implemented; 261 commands |
| octavius-core | `reduce`, `History`, model | Project value types | Implemented + tested (300 ✓) |
| octavius-format | `encode_project_file`, `atomic_write`, recovery scan | Filesystem | Implemented + tested (19 ✓) |
| octavius-vcs | `VcsEngine` facade (`lib.rs:113-437`), 31 desktop commands | `.octavius-vcs/` repo (never opened in prod) | **Engine complete; production kill-switched (F-01)** |
| Playback/audio session | `audio_session.rs`, `scene/context.rs` | Consumed-frames clock; ring buffer | Implemented; undertested at runtime (F-07/H) |
| Evaluation | `ner_evaluation::evaluate` (`evaluation/src/lib.rs:75-134`) | Stateless per frame | Single authority preview+export ✓ |
| CPU renderer | `TimelineRenderer`, `vendor/**` donor kernels | Canvas byte buffers | Implemented; F-02/F-11 |
| GPU executor | `RenderPipeline`, graph executor, WGSL passes | wgpu textures (sRGB8 working set) | Implemented; F-03/F-04 |
| Decoder | ffmpeg subprocess providers; GStreamer provider | Per-clip cursors | Implemented |
| Encoder/muxer | `run_export_job`, `Mp4Muxer`, profiles | Temp files → atomic promote | Implemented; F-14 |
| Native H.264 | `h264enc` + `h264-backend` | Elementary stream file | Opt-in; timestamps discarded (F-14) |
| Audio export/analysis | `ner-audio` (14,890 lines) | Streaming windows / temp `.f32le` | Implemented (whole+streaming twins, F-13) |
| Masks/SAM | `mask-intel`, desktop matte staging | Pre-staged matte files | Implemented; F-15 |
| Captions | whisper.cpp native (`octavius-captions`) | Model files (user-triggered download) | Implemented (not deep-read) |
| AI gateway/agent | `octavius_ai_*`, `octavius_browser_*` (CDP) | OS keyring vault | Implemented (key path verified) |
| GPUI shell | `apps/native-gpui/src/main.rs` | — | Dormant Phase-1 |

---

## D. Module & Feature Inventory (UI → state → domain → IPC → native → result)

Command surface: **261 registered** Rust handlers (`app.rs:17-377`); **206 unique** `"octavius_*"` strings consumed by TS. ~55 commands have no frontend caller (legacy audio transport `octavius_audio_load/play/…`, `octavius_evaluate_scene*`, `octavius_snap_*`, `octavius_transit_*`, several VCS extras incl. `octavius_vcs_revert_commit/list_milestones/history_page/verify_integrity/garbage_collect` — note: revert/cherry-pick *are* invoked from the history modal per sub-audit C, illustrating why string-grep alone undercounts).

| Feature chain | Path (verified exemplars) | Status |
|---|---|---|
| Timeline edit dispatch | `dispatch-facade.ts` → local reducer + `octavius_dispatch` (`native-content-driver.ts:321,345`) → `octavius-app::dispatch` → core `reduce` | Implemented (optimistic dual-write; failures recovered by cancel+hydrate in drag path) |
| Undo/redo | Rust `History` (snapshot/param-diff/clips/patch/split; 120-deep/64 MiB budget) behind `octavius_undo/redo` | Implemented; **but** snapshot serialize failure → `unwrap_or_default()` silent restore-false (sub-audit A) |
| Project save/load | localStorage autosave (`editor-storage.ts`) → `octavius_project_hydrate` at boot; dialog-token-gated file save (`commands/project.rs:47-70`) | Implemented; 4-artifact divergence risk (F-09) |
| VCS history UI | `history-workspace-modal.tsx` → `native-vcs-client.ts` → **null (disabled)** | **Disconnected in production (F-01)** |
| Preview playback | Rust clock thread (8 ms) → anchor IPC ~30 Hz → browser anchor → canvas/HWND blit | Implemented; 3 clocks (F-05/H) |
| Still render/scrub | `octavius_render_frame` PNG over IPC | Implemented |
| Export | export-workspace → `octavius_export_start` (`commands/export.rs:620`) → `run_export_job` | Implemented; F-14 |
| Effects/transitions apply | TS catalogs → snapshot `applied_effects`/transition kinds → evaluation → CPU/GPU arms | Implemented ×3 arms (F-13); stub kinds disabled in UI |
| Keyframe curves | TS packs params → WASM `oct_solve_cubic_bezier`/`oct_eval_preset` (Rust `ner-curves`) | Implemented, single authority ✓ |
| Masks/rotoscope | Browser matte store (IndexedDB) → staging commands → file mattes → renderer | Implemented; F-04/F-15 |
| Captions/ASR | whisper.cpp native, model download user-triggered | Implemented (inventory) |
| AI chat/tools | `@ai-sdk/react` loop → native gateway → provider streaming | Implemented; browser-transport key path **Unverified** |
| Browser agent/research | CDP child WebView2, human-input observer | Implemented (inventory) |
| Clipping | `octavius-clipping` (Trimora port, pure Rust) | Implemented (inventory) |
| Time-stretch (pitch/tempo) | TS `audio/time-stretch/apply.ts:98-108` | **Throws “not yet supported natively” (WSOLA TODO)** |
| Settings: audio/GPU device pickers | `settings/preferences-dialog.tsx:60,63` | **Placeholders (“not implemented”)** |
| Web (non-Tauri) build | Next server routes exist (Pexels/media-search/uploads) | Preview inert; mock presign fallback returns `storage.example.com` URLs flagged `_fallback:true` (`app/api/uploads/presign/route.ts:60-73`) |

Dead/vestigial weight (Verified): Remotion packages (only `Easing`/audio-data imports remain; no Player mounted), `twgl.js` dependency with zero imports, `public/ffmpeg/*` wasm used only for browser audio extraction, mounted no-op `StoreInitializer`/`BackgroundUploadRunner` (`components/store-initializer.tsx:9-16`).

---

## E. Execution & Data-Flow Maps

**Project lifecycle:** boot hydrates TS store from localStorage → `octavius_project_hydrate` pushes into Rust `Store` → edits dispatch locally-first then mirror natively (batch per gesture; drag commit = one batch, cancel restores snapshot) → save: localStorage debounce 800 ms always; explicit file save dialog-token-gated; VCS save (when enabled) gate→stage→publish→materialize. **Authority split is the structural risk:** localStorage is the only cross-restart truth today because the native store does not survive restart (`native-persistence-client.ts:18-20`) and VCS is off.

**Preview:** playhead authority = Rust anchor clock; per-frame: `octavius-playback scene` builds `ProjectState` → `EvaluationEngine::evaluate_cancellable` → `RenderPipeline::render_frame_cancellable` (GPU unless policy/CPU-only features) → presentation via canvas blit (zero-copy texture path) or PNG. Raster scale ∈[0.1,1.0] pre-applied in preview only.

**Export (canonical `runtime/src/pipeline.rs::run_export_job`):** Phase 0 preflight + transition fail-closed gate → asset staging → audio streamed in bounded windows to temp `.f32le` (failures fatal, never silent) → backend analysis (GPU/CPU/hybrid per frame) → provider map (missing in-range source fatal) → muxer/profile resolved **before** rendering; ffmpeg streaming spawned before frame 0 → per frame: exact rational `frame_time_ms` → `evaluate` → `render_frame_timed` → stdin/native submit → finish: flush → ffprobe validate → atomic promote; temp discarded on any error.

**Legacy paths still in tree:** `runtime/src/job.rs::run_export_pipeline` (whole-frame RAM buffering; kept for transport-parity gate) and `octavius-playback/src/export_chain.rs` (integer-fps, no rational rate, no matte provider; no desktop caller found).

---

## F. Mathematical Audit

### F.1 Timing & temporal mathematics — three parallel time models (the central finding)

| Model | Unit | Owner (verified) |
|---|---|---|
| Persisted timeline | `f64` **milliseconds** | `octavius-core` clip ranges/keyframes; protocol `TimeRange{f64,f64}` (`snapshot.rs:186-189`); audio-session contract states this is intended (`timebase.rs:1-16`) |
| Engine rational ticks | `i64`, **254,016,000,000 ticks/s** | `octavius-core/src/time.rs:10-12` (`Tick`, `TICKS_PER_MS=254,016,000`) |
| Export rational ticks | `i64`, **48,000 ticks/s** | `rust/export/crates/curves/src/time.rs:72,75` (`Ticks`) — **re-exported from `octavius-core` itself** (`octavius-core/src/curves.rs:11`, personally verified): same crate, same constant name `TICKS_PER_SECOND`, two scales differing by 5,292× |

**Frame-rate types (three, divergent fallbacks):** `SequenceTimebase{u32,u32}` (`timebase.rs:7-10`, gcd-canonical, zero-rejecting — fail-closed) · `FrameRate{i64,i64}` (`time.rs:116-119`, presets :128-138) · `RationalFrameRate{u32,u32}` (export curves, from_f64 tolerance 0.01 vs engine 0.0005). Defaults: TS/export **30**, engine fallbacks **24** (`time.rs:141-142,158,175-176,212,218,232` — invalid rate silently becomes (24,1) in duration math), `FrameRate::default` **23.976** (`time.rs:121-125`). A den=0 rate becomes 30.0 in export but 24.0 in engine. `Sequence` persists **both** `fps:f64` and `timebase:Option<SequenceTimebase>`; `Sequence::timebase()` errors `LegacyAmbiguousRate` for non-preset fps while `select_frame_rate` silently substitutes 24 — two divergent invalid-rate policies (sub-audits A/D).

**Conversions (derived from source; Python-verified):**

- `frame_at(t) = ⌊t·num/(TPS·den)⌋` (div_euclid floor); `tick_of(f) = ceil(f·TPS·den/num)` — paired so `frame_at(tick_of(f))==f` **exactly** (Python: verified for 24/1, 25/1, 30/1, 60/1, 24000/1001, 30000/1001 over f∈{0,1,7,100,100000}). `frame_duration` **floors** (`time.rs:211-214`) vs `tick_of` ceils: identical (diff 0) for all preset rates because TPS is divisible; **diff = 1 tick** for millihertz-fallback rates (Python: 12345/1000). Latent.
- `ms_to_frames = js_round(ms/1000·fps)` (half-up, `time.rs:325-327`) **contradicts** `frame_at_ms` floor (`time.rs:203-208`) in the same file. TS mirrors both: `Math.round` (`time-scale.ts:104-106`, personally verified) vs `Math.floor` (`lib/animation/core/time.ts:17-19`, personally verified). **Half-frame example:** 25 ms @30 fps → frame **1** (round) vs **0** (floor) — Python-verified; three answers exist in-tree for the same instant.
- Export path is exact: `frame_time_ms` in i128, no accumulation (frame 24000 @24000/1001 = 1,001,000 ms exactly; f64 chain gives 1000999.9999999999 — Python). Playback anchor clock is recomputed per read (`anchor + elapsed·rate`), no `+=dt` accumulation. Audio-session conversions are stateless (`round(ms·sr/1000)`, ≤½-sample error). **Long-duration drift is therefore not a problem in the anchored clocks; the risk is policy disagreement, not accumulation.**
- Negative/degenerate: TS `time-scale` rounds to negative frames (unclamped); `animation/time` floors negative; audio-session clamps 0; Rust `frame_at_ms` clamps ≥0, non-finite→0. Export audio trim uses truncating `(secs·sr) as usize` at several sites vs round-based fades elsewhere (≤1-sample boundary differences by path).
- Checked variants `checked_tick_of/checked_frame_at` (i128 checked mul + `i64::try_from`, `time.rs:245-293`, personally verified) exist but have **no callers** in core/vcs (sub-audit grep); production uses unchecked `as i64` casts. `Tick` arithmetic is raw i64 ops; `Tick::MAX=i64::MAX/4` declared but unused by those ops.

### F.2 Interpolation & animation

- **Keyframes (single authority, good):** Rust `ner-curves` — Bernstein cubic `x(t)=3(1−t)²t·x1+3(1−t)t²·x2+t³` (same form y), solver = 8 Newton iterations (tol 1e-7) + 60× bisection fallback (`curves.rs:41-88`); TS consumes via WASM (`easing-wasm.ts:82-83`, “never a hand-written mirror”). 39 preset easings by catalog index; endpoints pinned exactly 0/1 before dispatch; unknown id → linear silently in Rust facade but `UnknownEasingError` throw in TS `evaluateEase` — two unknown-handling policies in adjacent layers.
- **Preset equations (all `ner-curves/easing.rs`):** quad/cubic/quart/quint polynomial families; sine; expo `2^(10u−10)` etc.; circ with `√max(1−u²,0)`; back (`c3=s+1`, s=1.70158); bounce (n1=7.5625, d1=2.75 piecewise); elastic (damped sine blend); physical spring `ωn=√(k/m)`, ζ<1: `1−e^(−ζωn u)(cos ωd u + ζ/√(1−ζ²)·sin ωd u)`, ζ=1 critically damped default k=170/m=1. Derivatives analytic; central-difference fallback h=1e-7; **endpoints report derivative 0 even for linear** (by construction).
- **Auto tangents:** harmonic-mean slope `2·s1·s2/(s1+s2)` (zero at extrema), handles `(∓1/3, norm_dy)`; sampler itself does **not** compute auto handles — missing handles silently become ease-in-out defaults `[0.42,0]/[0.58,1]` (consistent TS↔Rust defaults, verified).
- **Duplicate weaker solver:** legacy Newton-only bézier in `keyframe_eval.rs:279-320` (no bisection, no convergence test, unclamped t) — used only by tuple path; production structured path uses `ner_curves`.
- **Transition easing (intentional parity pair, golden-pinned):** TS `transitions/easing.ts:59-81` ≡ Rust `transition_eval.rs:857-874`: `ease-in-out` = smoothstep `3t²−2t³` (**≠** keyframe CSS ease-in-out bézier (0.42,0,0.58,1); Python: @0.25 → 0.15625 vs 0.1292); `spring` = damped cosine `1−cos(2.5πt)e^(−4t)` (**≠** physical spring preset). Python-verified: bézier easeIn(0.5)=0.3154 (matches code header) vs polynomial t²(0.5)=0.25. Name collisions are warned about in `lib/animation/core/spring.ts:4-7` but remain a permanent footgun.
- **PCHIP (color curves, separate system):** Fritsch–Carlson-style harmonic slopes; endpoints = raw secants (no one-sided limiter); flat extrapolation outside domain; dead `alpha,beta` vars. Display-only finite differences elsewhere have half-slope-at-edges artifacts (Inferred).

### F.3 Geometry & transforms

Fields: `x,y` px, `scaleX/Y`, `rotate` deg, `opacity`, `flipX/Y`, `anchorX/Y` normalized. **Forward model agreed everywhere:** scale → rotate R(+θ) about pivot `anchor×size` → place. GPU inverse map `src=(1/scale)·R(−θ)·(frag−pivot)+anchor_px` (`gpu/shaders/common.rs:84-106`, personally verified).

- **F-02 (CPU sign error):** `renderer/src/transform.rs:108-109` (personally verified) applies the **forward** matrix `[[c,−s],[s,c]]` as the sampling inverse, contradicting its own header (lines 3–12: “mirroring the GPU … pixel-for-pixel”, `src = rotate⁻¹(rel)/|scale| + pivot`) and its own comment (lines 101–107 states the inverse then implements the forward). Python: θ=90°, rel=(1,0) → CPU (0,1) vs GPU (0,−1). The pinning test (`transform_composite_tests.rs:113-148`) asserts the inverted orientation (top row = blue/right source), i.e. **the test encodes the bug**. Scope: `composite_block_transform` text-block path.
- TS drag preview: CSS `scale() translate() rotate()` order (applies right-to-left) with `%` transform-origin — parity asserted by comment; in that function only uniform `scaleX` is used (`scaleY`/flips handled elsewhere — divergence risk, Inferred).
- Aspect fit/fill: `computeDestination` is PAR-aware (`preview-geometry.ts`); duplicate `displayModeZoom` ignores PAR. Header claims identity with a Rust geometry file that no longer exists at the cited path (stale reference, Verified).

### F.4 Compositing & graphics

Porter–Duff *over* for straight alpha, formula-identical CPU/GPU: `out_a = sa+da(1−sa)`; `out_rgb=(src·sa+dst·da(1−sa))/out_a` (`renderer/src/color.rs:282-292`; `gpu/shaders/composite.rs:174-185` — both personally verified). Separable modes use W3C form. **The divergence is color space, not formula (F-03):** CPU Normal branch blends in gamma-encoded space; GPU samples `Rgba8UnormSrgb` (auto-linearize on sample, re-encode on write — `passes.rs:69,317,433` grep-verified; `composite.rs:158,259` comments). Non-Normal CPU modes *do* linearize (`color.rs:294-334`), so CPU is internally inconsistent: Normal≠linear, others=linear — while GPU is linear throughout. Python: 50% red-over-blue differs by **60 LSB** (opaque pixels coincide).

**F-04:** GPU clip-mask shader returns **premultiplied** `vec4(rgb·masked, masked)` (`composite.rs:514-515`, personally verified) with rationale citing graph `alpha_mode=Premultiplied`; but `passes.rs:325` (personally verified) documents `fs_mask` as returning straight `vec4(color.rgb, color.a*coverage)`, and the composite shader treats src as straight. Both cannot be right; masked GPU layers risk double α-multiplication. The effect-mask path is correctly premultiplied by design (separate path).

**F-11:** CPU additive adds `src·eff_opacity` to RGB ignoring source α (`media.rs:242-244`, personally verified) while publishing source-over α (`:258-261`). At α=0.25: adds 0.20 where coverage-weighted would add 0.05 (Python).

GPU execution: one `queue.submit` per fullscreen pass over freshly cleared targets with replace-blend (shaders emit complete pixels — sound rationale, `passes.rs:318-345`); export readback = 1 full-frame copy + `map_async` bounded-poll (50 µs→5 ms backoff, 10 s timeout) per frame; readback ring capacity 4; texture pool bounded 16×/64 MiB (sub-audit B).

### F.5 Color science

- sRGB piecewise constants **correct** (0.04045/12.92/2.4/1.055/0.055/0.0031308; Python round-trip 1.1e-16) — but implemented in **≥10 sites** (Rust f32, Rust f64+LUTs, 2 donor kernels, ≥6 WGSL shaders). Reverse LUT deviation ≤½ step ≈ ≤1 LSB (documented).
- **F-12:** `Transfer::Bt709` is aliased to the sRGB piecewise in both directions (`color/lib.rs:204-205,214`, personally verified; comment cites Premiere practice). True BT.709 OETF differs by up to **0.062** in encoded value (Python reference vs standard formula). Deliberate but misnamed — any “BT.709 handled” claim is false for transfer (matrix coefficients Kr/Kb 0.2126/0.0722 are correctly 709: `color/lib.rs:50-55,263-265`).
- PQ (ST 2084 constants m1=0.15930176, m2=78.84375, c1=0.8359375, c2=18.851563, c3=18.6875) normalized ×100 nits; HLG (a=0.17883277, b=0.28466892, c=0.5599107) — constants standard (personally verified `color/lib.rs:222-241`).
- Grading is **gamma-space by design and CPU↔GPU consistent**: exposure `2^exposure` multiplies encoded values (`grading.rs:69-72`), contrast `(c−0.5)(1+c)+0.5`, saturation mix toward luma. Not scene-linear exposure — internally coherent, externally surprising. CPU/GPU twins use byte round-trips deliberately.
- Luma: Rec.709 coefficients everywhere in UI/scopes — applied to **gamma-encoded** values (so scope “Y” is Y′). W3C compositing lum (0.3/0.59/0.11) used inside blend modes — two different “luminance” definitions coexist by design (standard-conformant per context).
- Input LUTs: tetrahedral 3D interpolation (correct choice over trilinear); unsupported legacy curves (S-Log2/RED Log/F-Log) fail-closed to identity. No TS sRGB linearization exists (browser relies on CSS/GPU handling).
- HSL: Rust and TS implementations exist with different achromatic ε policy (Rust `|max−min|<1e-7`, TS exact equality). HSV: none found.

### F.6 Masking & segmentation

Contract crate `mask-intel` (assets/sources/mattes/provider/cache/combine); export consumes **pre-staged matte files**, validated before output creation; desktop refuses jobs whose staging cannot be built. SAM 2.1 Tiny: five ONNX graphs, fixed 1024×1024 tensors, ≈24 MB feature buffers/encode (Inferred arithmetic), DirectML optional with clean CPU fallback. Loading: hand-rolled FFI transmuting `OrtApi` by index (API 17), `Library::new` on first probeable candidate from env→CWD-relative→`System32` (F-15); default checkpoint search hardcodes absolute `D:/Octavius_Studio_Native/checkpoints/…` and **silently falls back to an analytical segmenter** when missing (`inference.rs:61-69`, sub-audit B) — a silent quality cliff.

### F.7 Audio & signal processing

- Gain: canonical `db_to_gain=10^(max(db,−96)/20)`, `amp_to_db` floor −120 dB (`dsp.rs:8-16`); TS twin identical; inline duplicates use −120/−180/−100 dB floors by site (divergent floors, sub-audit D).
- Resampling: rubato `SincFixedIn`, sinc_len 256, f_cutoff 0.95, oversampling 256, Blackman-Harris2, ratio target/src — identical streaming/offline configs; bounded flush (`output_delay+chunk`). Allowed export rates only 44.1k/48k. Speed-change leg is separate naive linear interpolation (aliasing, Inferred).
- Mixing: purely additive, no soft-clip (ceiling only at master/delivery); constant-power pan `cos/sin((p+1)π/4)`; clip fades **linear** (`g=i/Nin`, overlapping ⇒ attack·release; duplicated block twin claimed bit-identical); range-effect splices use equal-power sin/cos — **inconsistent fade law vs clip fades**; TS fade *drawing* is quadratic Bézier ≠ applied linear gain (Verified model mismatch, file-scoped as drawing-only).
- Loudness: BS.1770 implementation present and equation-standard: per-rate K-weighting derived from analog prototypes (shelf 1681.97 Hz/+3.9998 dB, HP 38.135 Hz), `LUFS=−0.691+10·log10(mean-square)`, 400 ms/100 ms gating (−70 abs, −10 rel), LRA p95−p10, 4× windowed-sinc true-peak — used for measurement/normalize injection, **not** applied at mux time (sub-audit B).
- Playback session clock = consumed source frames (fixed-point ×256 cursor, integer advance `f·rate_x256`); device timestamps discarded (`_info`); 100 ms recency gate; priming-silence freezes cursor while video clock walks (drift absorbed by trim/reseek); ≥3 underruns/1 s ⇒ autopause; master volume clamp [0,4] (≈+12 dB max).
- A/V sync (desktop): drift sampled per 8 ms tick; deadband ≤15 ms uncorrected; trim slew clamped ±0.5 ms/tick (≈62.5 ms/s at 125 Hz — Python); reseek >250 ms (rate-matched) or >1000 ms (unmatched); recovery restart rate-limited 250 ms. Oscillation between underrun-autopause and recover-restart is possible under sustained overload (Inferred).

### F.8 Encoding & media processing

- Default path = **ffmpeg subprocess**, streaming rawvideo→stdin (`muxer/src/lib.rs:940-1028`), argv vectors only (no shell), token-whitelisted user profile strings. Codec/container rulebook in `profiles.rs` (legal pairings, alpha-capable formats `yuva444p10le`/`rgba` only since renderer emits straight alpha). Default profile pinned by test: `libx264 -pix_fmt yuv420p -crf 18 -preset ultrafast -color_range pc`.
- **F-14a:** encoder preference walks list and picks first present ⇒ `libx264` wins whenever present; hardware (`nvenc/qsv/amf`) reached only if software absent; `AccelMode` accepted into options but never consulted for selection; no `-hwaccel` anywhere.
- **F-14b:** ffmpeg-path PTS/DTS are implicit (only `-framerate num/den` passed; no `-video_track_timescale`/`setpts`); buffered `pts` field is a bare frame index and is never emitted. Native path computes real pts/dts (B-frame reorder) then **discards them**: muxer writes Annex-B elementary file and re-muxes `-c:v copy`, regenerating timestamps from framerate. A/V sync therefore rests on frame count ÷ framerate in all paths.
- Native encoder conversion RGBA→YUV420 **Limited** range; encoder-side Y′CbCr on gamma bytes with 2×2 box chroma (correct Y′ usage).
- ffmpeg trust: pinned SHA-256 of both binaries + version pairing on the production resolver (strong), but the documented env-override/PATH path is dead code on that resolver and the cross-process cache trusts path+size+mtime only (F-17, sub-audit B).

---

## G. Algorithm & Architecture Appropriateness (§9 proportionality, summary)

| Decision | Verdict | Basis |
|---|---|---|
| Rational i128 frame→ms in export; anchored (non-accumulating) clocks | Proportionate, correct | §F.1 Python checks |
| Single WASM bézier authority for keyframes | Proportionate | Eliminates a whole divergence class |
| Three time models coexisting (f64 ms persisted + 2 tick scales) | **Disproportionate complexity** | F-05; persisted model makes rational types boundary-only |
| CPU+GPU+donor triple implementations (effects/transitions/grading) | Justified only with parity gates; currently **under-gated** | F-03/F-04 escaped; parity tests exist but self-skip without GPU |
| Legacy buffered export pipeline retained | **Disproportionate risk** | 139 GiB arithmetic exposure; kept for parity harness |
| Dead registries (`effects`, `capabilities`) | Unjustified surface | Own comments admit zero consumers |
| Whole-buffer + streaming audio twins | Necessary for two call shapes, but dual maintenance is a permanent drift tax | F-13 |
| ONNX index-transmuted FFI vs `ort` crate | **Under-engineered for the risk** | F-15; fails silently to non-neural segmenter |
| Software-only default encode | Under-engineered for export time | F-14; hardware present on target machine (GTX 1650 NVENC) unused |
| 937 files >400 lines; 10.7k-line session file | Maintainability debt concentrated in hot paths | F-18 |

---

## H. Performance & Resource Baseline

**Measured at runtime: none** (desktop launch out of scope for this engagement; no benchmarks executed). All figures below are source-derived estimates, labeled **[Inferred]** — not measurements.

- **[Inferred] 1080p RGBA frame = 8,294,400 B ≈ 7.9 MiB** (Python). Export GPU path minimum traffic/frame: ≥1 media upload (≈7.9 MiB × media nodes) + 1 readback (7.9 MiB copy + sync stall) + ≥1 fullscreen submit per graph pass.
- **[Inferred] Legacy buffered path:** 8.29 MB × 18,000 frames (10 min @30fps) = **139.0 GiB** retained RAM (Python-corrected; an earlier audit-script TiB/GiB slip was caught and fixed). Canonical streaming path avoids this.
- Audio export window 240,000 frames ≈ 1.9 MB stereo; readback ring 4 (≈32 MiB worst-case retained at 1080p); texture pool bounded 16 textures/64 MiB (sub-audit B).
- Preview at half raster ≈¼ pixels — cheaper per frame, but sampling at fractional scales is not bit-identical to export (Inferred).
- Unmeasured (required before any performance claim): decode cost per codec, GPU pass times on target GTX 1650, IPC PNG-scrub latency, export wall-time per profile, memory growth over long sessions. Methodology for the resume pass is in §Q.3.

---

## I. Frontend/Native Consistency Matrix

| Concern | Verdict | Evidence |
|---|---|---|
| Keyframe bézier math | PASS | Single WASM authority both sides |
| Transition easing formulas | PASS | Identical polynomials, golden-pinned (TS 3971-suite includes parity vectors ≤1e-12) |
| ms↔frame conversion | **FAIL** | round vs floor sites (F-06) |
| fps defaults/derivation | **FAIL** | 30 vs silent-24 vs 23.976; 3 derivation tolerances (0.0005 / 0.01 / fail-closed) |
| Domain model (Project/Clip/keyframes) | PASS WITH LIMITATIONS | TS reducer + Rust Store mirror by contract tests; f64-ms times both sides (consistent), rational timebase only on Sequence |
| Transform evaluation | PWL | TS CSS preview vs Rust keyframed evaluation; authority split (UI drag vs render) |
| Volume/gain semantics | PASS | Percent-linear model shared; dB helpers identical where canonical |
| Error semantics | PWL | Native errors surfaced on gated DAG paths; silent no-ops on kill-switched/plain-save paths (F-01/F-09) |
| Serialization | PWL | Bare-JSON primary; envelope/legacy decode tolerant; schema v1, no migrations yet |

## J. Preview / Render / Export Compatibility Matrix

| Capability | Live preview | Still/scrub | CPU export | GPU export | Verdict |
|---|---|---|---|---|---|
| Evaluation (clips/transitions placement/keyframes) | ✓ same engine | ✓ | ✓ | ✓ | PASS (shared code) |
| Normal alpha compositing | backend-dependent | PNG path | gamma-space | linear | **FAIL (F-03)** |
| Media clip transforms | GPU/CPU per policy | — | builder AABB | WGSL inverse | PWL (sign contract GPU-side correct) |
| Text block transforms | CPU block path | — | **inverted rotation** | n/a (GPU media path) | **FAIL (F-02)** |
| Clip masks | shader path | — | CPU mask path | premultiplied output | **FAIL risk (F-04)** |
| Effects | hybrid routing | — | CPU kernels | WGSL subset; 16 kinds CPU-pinned | PWL (parity only if same arm runs; GPU-less CI proves CPU only) |
| Transitions | hybrid | — | CPU+donor | WGSL | PWL (~85 kinds CPU-only enumerated) |
| Color grading/Lumetri | byte-space both | — | byte-space | byte-space (emulated) | PASS by construction (gamma-space design) |
| Input LUT | CPU-forced frames | — | ✓ | routes CPU | PWL (documented routing) |
| Captions/text | same evaluator, different font-cache dir | — | ✓ | ✓ | PWL (cache divergence benign) |
| Audio | session mixer (consumed-frame clock) | — | export mixer (streaming windows) | — | PWL — separate implementations, no sample-parity test run |
| Timing | f64 ms + anchor clocks | — | exact rational frame_time_ms | same | PWL (F-06 policy splits) |

---

## K. Persistence, Recovery & VCS Audit

**Verified strengths (source-read):** snapshot identity = SHA-256 of canonical bytes; hash re-verified on decompress/decode; commit IDs exclude branch/sequence nondeterminism; staging fsyncs + hash-verifies **before** refs move; whole-manifest ref publication; exclusive OS locking (`share_mode(0)`/`flock LOCK_EX|LOCK_NB`); candidate-project rule in `SubsystemRegistry::write_candidate` (clone→mutate→validate→publish/discard, `registry.rs:220-258`); publication gate = finite-check → relationship closure → all-adapter validation, Error/Fatal blocks (`operations/mod.rs:374-393`); 17 adapters all declaring `CapabilitySet::all()` (**personally grep-verified: 17 sites**) with duplicate-ID/duplicate-schema-path rejection; trait defaults fail-closed `UnsupportedCapability`; `format` atomic write = create_new temp + fsync + rename-with-retry (Windows dir-fsync no-op is documented, not silent).

**Merge:** production combine = monolithic `three_way_merge` (presence/entity/ordering/media/markers/transitions/library/fonts/effects/captions/grading submodules, opaque fields fail-closed, closure re-validated) with **fail-closed unique-MCA** base selection (**personally verified** `combine.rs:81-99`; zero `unwrap_or(ours)` in `octavius-vcs/src`). Adapter `merge()` dispatch has **no production caller** — adapters participate via `validate_all` in the gate only.

**Defects:** F-01 (subsystem off), F-08 (DAG silent drop), F-09 (gate bypass on plain saves; app writer pre-prunes dangling refs and synthesizes missing `MediaAsset`s — in-memory project untouched but writer-boundary default-substitution), F-10 (legacy tie-break exported). History undo is transactional (failed apply leaves stacks untouched) but snapshot serialize failure degrades to silent `false` via `unwrap_or_default()` (sub-audit A). Salvage/recovery candidate tests exist and the format suite (19 tests incl. traversal-rejecting discard, corrupt-meta preservation) **passed when executed**.

**Schema:** `CURRENT_SCHEMA_VERSION=1`, `MIGRATIONS=&[]`; decoder accepts envelope / legacy `{schemaVersion,project}` / bare JSON; too-new/too-old/overflow rejected. No migration machinery yet — acceptable at v1, must be built before v2 ships.

---

## L. Security & Reliability Assessment

**Threat model (actual surface):** local desktop app; renderer = first-party React (trusted code, untrusted *documents/projects/media*); assets are local files user picks; AI providers receive keys via native vault; browser agent drives a child WebView2.

**Positives (Verified):** no `tauri-plugin-shell` (no renderer shell capability); all process execution via argv vectors with internally-resolved binaries; token-whitelisted encoder profile strings; project file dialogs are token-gated (single-use, consumed before IO); ffmpeg pinned-SHA256 validation; AI keys submitted one-way into OS keyring (`windows-native` required — its absence silently mock-falls-back, hence pinned) with `zeroize`; repository IDs validated (64-hex), symlink rejection in staging, bounded reads, hash-on-every-read.

**Findings:** F-16 (capability `fs:default` unscoped in file — exact Tauri 2 path semantics **Unverified** from repo sources; asset-protocol scope enumerates `$HOME` media trees; dev CSP permissive vs prod override tighter; runtime `allow_file` widening on import — sub-audit C), F-15 (DLL loading), F-17 (ffmpeg cache trust). None is remotely exploitable without a renderer compromise or hostile local directory — recorded as Medium, not Critical.

**Concurrency:** parking_lot mutex state; single-consumer audio drain (contender gets silence, never blocks — by design); generation firewall on buffers; bounded poll readback (no unbounded spin); preview device-loss retirement + 5 s cooldown. Risks: three-clock phase offsets (§F.7), autopause/recover oscillation (Inferred), diagnostic writes swallowed inside locks (`let _`, sub-audit A). No deadlock/starvation proof attempted — **source-level only**.

**Failure handling:** strong on gated paths (typed errors, temp discard, atomic promote); weak exactly where convenience paths bypass gates (F-09) and in swallowed diagnostics/thumbnail/dedup-read errors (sub-audit A inventory: vcs `unwrap`=265/`unwrap_or`=283/`let _`=52/`.ok()`=42 in src incl. tests).

---

## M. Test Quality & Verification Matrix

### M.1 Executed in this audit (dirty tree, 2026-12-13)

| Suite | Command | Result |
|---|---|---|
| Rust core+format | `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-core -p octavius-format` | ✅ **300/300 core + 19/19 format pass**, exit 0 (clean rerun to log; an initial exit-1 was a PowerShell pipeline artifact, disproven by rerun) |
| TypeScript | `node --import tsx --test tests/*.test.ts` in `apps/editor-ui` | ⚠️ **3,966 pass / 5 fail / 3,971 total**, 233.9 s |

**TS failures, categorized (Verified by execution):**
1–2. `tests/color-matte-drop.test.ts` (untracked, in-flight Phase-2B work): matte color lost on drop (`undefined` ≠ `#3B82F6` / `#3B82F680`) — **behavioral bug in the dirty tree**, not test rot.
3. `tests/legacy-adapter-snapshot-cost-u3.test.ts`: perf-cost assertion collapses on this machine (small=0.167 > large=0.047) — machine-sensitive perf test.
4. `tests/native-keyframe-mask-contract.test.ts:145`: expects 5 per-key ops, actual 6 — source-text contract drift.
5. `tests/timeline-native-authority-contract.test.ts:110`: expects literal `nativeContentRouter.batchBegin()` in drag-session source; production refactored to injected `deps.router.batchBegin()` — **stale string contract**; underlying one-batch behavior may be intact (test rot, not proven product bug).

### M.2 Not executed (counts are grep/`#[test]` inventory)

- `octavius-vcs`: **619** `#[test]` (572 tests-dir + 47 inline), 107 files — includes real subprocess crash tests (`subprocess_crash_test.rs`, `compensation_crash_test.rs`, post-publication variants), symlink/traversal hardening, gate-rejection, combine fail-closed. Presence Verified; current pass status **Unverified**.
- `rust/export`: ~1,951 `#[test]` attrs in crates + 171 in `rust/export/tests` (evaluation 463, renderer 444, audio 231, decoder 215…). Golden machinery: FNV-1a byte equality + MSE/global-SSIM comparator (weak SSIM, Inferred); CPU↔GPU matte ±2 LSB parity exists but **self-skips without a GPU adapter**; several transition “parity” tests assert only no-panic. Internal-consistency proof on synthetic scenes; real-media E2E export coverage **Unverified**.
- Desktop Tauri IPC tests (`vcs-test` feature gate), GPUI, connector suites: not run.

### M.3 Test-style findings

- 134/357 TS test files call `readFileSync`; ~55 have no `src` import (sub-audit C regex) — source-text architecture fences: effective against regressions of *shape*, brittle against legitimate refactors (failures 4–5 above), and they prove nothing about runtime behavior.
- Vitest is a devDependency but the test script uses Node’s runner; no vitest config exists. Script glob `tests/*.test.ts` likely excludes 2 subdir golden tests (Inferred).
- **CI (F-20):** only two workflows exist. `bridge-wiring-gate.yml` (always-on, runs node gate + negative tests) and `canonical-parity.yml` (**path-filtered**; runs canonical/transition parity + `ner-evaluation` lib tests). The 319-test engine suites, VCS 619, export ~2,122, and TS 3,971 are **not gated** — a green master proves very little.

---

## N. Defect & Risk Register (Findings F-01 … F-20)

Format per engagement §17, compressed. Status vocabulary: Verified / Partially Verified / Inferred / Unverified / Contradicted.

### F-01 — VCS kill-switched off in production builds
- **Severity:** High · **Class:** Integration · **Status:** Verified (personally read both switches)
- **Evidence:** `apps/editor-ui/src/features/editor/bridge/native-vcs-client.ts:29` (`const VCS_ENABLED = false`, `invokeVcs` returns null :37-38); `apps/desktop/src-tauri/src/state/core.rs:43-46` (true only `cfg(all(test, feature="vcs-test"))`); `Cargo.toml:150-154` comment confirms release cannot enable. History UI components call real client methods (`history-workspace-modal.tsx:113-115` etc.) that no-op.
- **Intended:** built-in version history. **Actual:** no `.octavius-vcs` ever created in production; modal shows empty state.
- **Impact:** differentiating subsystem (complete engine + 619 tests) ships inert; users’ only history is localStorage autosave.
- **Proportionality:** keeping a tested engine dormant behind two switches is defensible *as a launch decision*, indefensible as an accident.
- **Recommendation:** explicit ship-or-remove decision; if shipping, run VCS suite + desktop E2E first (§Q.3). **Confidence:** High.

### F-02 — CPU text block-transform applies forward rotation as its inverse
- **Severity:** High · **Class:** Mathematics · **Status:** Verified (source + Python matrix check + test read)
- **Evidence:** `rust/export/crates/renderer/src/transform.rs:108-109` `rx=rel.x·cos−rel.y·sin; ry=rel.x·sin+rel.y·cos` vs GPU inverse `rx=rel.x·cos+rel.y·sin; ry=−rel.x·sin+rel.y·cos` (`gpu/src/shaders/common.rs:93-94`); CPU header claims GPU pixel-parity (:3-12) and comment (:101-107) states the inverse formula then implements the forward; `cos/sin` come straight from `rotate_deg.to_radians()` (:52-54); pinning test asserts inverted expectation (`tests/transform_composite_tests.rs:138-147`).
- **Math:** forward AABB uses `[[c,−s],[s,c]]` (:82-83); sampling must use transpose `[[c,s],[−s,c]]`. At θ=90° CPU maps rel(1,0)→(0,+1), GPU→(0,−1) (Python).
- **Impact:** rotated text blocks render mirrored vs GPU/preview contract. Test must change with fix.
- **Recommendation:** transpose CPU sampling (2 lines), invert test expectation, add CPU-vs-GPU pixel parity test at θ∈{30°,90°,−45°}. **Confidence:** High.

### F-03 — Normal blending differs CPU (gamma) vs GPU (linear)
- **Severity:** High · **Class:** Mathematics · **Status:** Verified (both implementations read; delta computed in Python)
- **Evidence:** CPU Normal returns encoded-space mix with no conversion (`renderer/src/color.rs:287-292`); non-Normal modes linearize (:294-334). GPU works on `Rgba8UnormSrgb` — sample auto-linearizes, write re-encodes (`gpu/src/executor/passes.rs:69,317`; `shaders/composite.rs:158,259` comments; Normal formula :181-185).
- **Math:** out = (src·sa+dst·da(1−sa))/out_a is identical algebra; *space* differs. 50% red over blue: CPU (0.500,0,0.500) vs GPU linear→sRGB (0.735,0,0.735) ⇒ **60 LSB/255** (Python). Opaque pixels coincide — defect hides in fades/text edges/masks.
- **Impact:** preview(export-GPU) ≠ CPU-export ≠ CPU-fallback-preview on any semi-transparent Normal composite. Violates preview=export claim.
- **Recommendation:** pick one space (linear recommended, matching GPU + non-Normal CPU), fix CPU Normal, add cross-backend pixel tests with α∈{0.25,0.5}. **Confidence:** High.

### F-04 — GPU clip-mask output premultiplied where compositor expects straight alpha
- **Severity:** High · **Class:** Mathematics · **Status:** Partially Verified (contradiction Verified in source; runtime impact Inferred)
- **Evidence:** `gpu/src/shaders/composite.rs:514-515`: `masked=color.a*cov; return vec4(color.rgb*masked, masked)` (premultiplied; rationale cites graph Premultiplied :510-513) vs `gpu/src/executor/passes.rs:325`: “fs_mask returns vec4(color.rgb, color.a*coverage)” + straight-alpha contract (:319-334); composite shader comment “src is non-premultiplied” (:179).
- **Impact (Inferred):** GPU masked layers’ RGB scaled by coverage² when composited as straight.
- **Recommendation:** decide single mask-output contract, align shader+comment+graph `alpha_mode`, add masked semi-transparent CPU/GPU pixel test. **Confidence:** Medium-High (code), Medium (impact path).

### F-05 — Three time models; two tick scales in one crate; divergent fps fallbacks
- **Severity:** Medium · **Class:** Mathematics/Architecture · **Status:** Verified
- **Evidence:** `TICKS_PER_SECOND` = 254,016,000,000 (`octavius-core/src/time.rs:10`) and = 48,000 (`rust/export/crates/curves/src/time.rs:72`), both reachable from `octavius_core` (`octavius-core/src/curves.rs:11`, personally verified). Three fps types; defaults 30 / silent-24 (`time.rs:141,176,212,218,232`) / 23.976 (`:123`); persisted clocks are f64 ms (`model.rs`, `keyframes.rs:78-83` per sub-audits).
- **Impact:** unit-confusion hazard is structural (same name, 5,292× apart); invalid-rate handling differs by entry point (error vs silent 24 vs 30).
- **Recommendation:** rename export scale (`TICKS_PER_SECOND_48K` or type-level units), single fps-derivation policy, deprecate f64 `fps` persistence. **Confidence:** High.

### F-06 — ms→frame rounding policies fragmented (round vs floor vs trunc vs ceil)
- **Severity:** Medium · **Class:** Mathematics · **Status:** Verified (both TS sites personally read; Python boundary check)
- **Evidence:** round-half-up `time-scale.ts:104-106` + Rust twin `time.rs:325-327`; floor `lib/animation/core/time.ts:17-19` + `frame_at_ms time.rs:203-208`; trunc in export `Ticks::to_frame`; ceil in `tick_of`. Python: 25 ms @30 fps → 1 vs 0.
- **Impact:** same instant lands ±1 frame depending on caller — trim/playhead/export boundaries can disagree by a frame.
- **Recommendation:** one documented policy per boundary type (display=floor, commit=round-half-away, etc.), shared constants, boundary property tests. **Confidence:** High.

### F-07 — Checked tick arithmetic is dead code; unchecked casts are live
- **Severity:** Medium · **Class:** Reliability/Mathematics · **Status:** Verified (lines read) + sub-audit grep for absence of callers
- **Evidence:** `checked_tick_of/checked_frame_at` `time.rs:245-293`; live `tick_of/frame_at/frame_duration` use `as i64` truncation (`:213,219,241`); `Tick::MAX` unused by raw ops (`:76-112` per sub-audit); Python: floor-vs-ceil duration diff = 1 tick at 12345/1000, 0 at presets.
- **Impact:** overflow safety exists on paper only; far-future/negative timelines wrap silently (release) — magnitudes require extreme inputs (Inferred).
- **Recommendation:** route production conversions through checked variants (or delete them and document bounds); saturating/clamped policy at f64→tick entry. **Confidence:** Medium-High.

### F-08 — Commit DAG loader silently drops unreadable/corrupt commits
- **Severity:** Medium · **Class:** Persistence · **Status:** Verified (personally read `dag.rs:81-100`)
- **Evidence:** nested `if let Ok(read_dir/read/from_slice)` — every failure path silently continues; missing dir ⇒ empty DAG ⇒ `Ok`.
- **Impact:** corrupt object shrinks ancestry; merge base can become Ambiguous/Unrelated (fail-closed downstream, but with the *wrong diagnosis* and possible history loss from the working graph). Violates the project’s fail-explicit rule.
- **Recommendation:** propagate corruption as typed error (distinguish NotFound-empty-repo from corrupt-present-object). **Confidence:** High.

### F-09 — Plain-save paths bypass the publication gate; silent no-op persist
- **Severity:** Medium · **Class:** Persistence · **Status:** Verified (desktop) / Partially (app, sub-audit A)
- **Evidence:** `persist_project_file` `commands/vcs.rs:84-94` (personally verified): `encode+atomic_write`, no gate, `Ok(())` when no path set. `octavius-app save_project_atomic` (`persistence_ops.rs:55-155` per sub-audit): clones, prunes dangling clip refs, synthesizes missing `MediaAsset`s, writes ungated. Contrast gated `octavius_vcs_save_version` (gate-then-persist with partial-success error).
- **Impact:** invalid projects can reach disk through the most common save path; four artifacts can diverge (F-09 + §E).
- **Recommendation:** run `validate_publication_gate` on every production write; make no-path persist an explicit error to caller. **Confidence:** High/Medium.

### F-10 — Legacy tie-breaking merge-base (`find_lca`) remains exported
- **Severity:** Low-Medium · **Class:** Architecture · **Status:** Partially Verified (sub-audit A lines `dag.rs:161-201`; production combine verified clean by lead)
- **Evidence:** greatest-generation→smallest-id tie-break = the exact arbitrary-base failure the MCA path was built to refuse; only current src caller is a bench binary (`scale_bench.rs:151`).
- **Recommendation:** `pub(crate)`-restrict or delete; add grep-guard in CI. **Confidence:** Medium.

### F-11 — CPU additive blend ignores source alpha in RGB
- **Severity:** Low-Medium · **Class:** Mathematics · **Status:** Partially Verified (lines verified; “correct” semantics definition-dependent)
- **Evidence:** `renderer/src/timeline/composite/media.rs:242-244` (`lr=dst+src*eff_opacity`) vs alpha `src_a=a/255*eff_opacity` (:258-261), personally verified.
- **Math:** α=0.25, src=0.2 ⇒ adds 0.20 (implemented) vs 0.05 alpha-weighted (Python).
- **Impact:** semi-transparent additive layers over-brighten relative to published coverage; inconsistent with same function’s alpha.
- **Recommendation:** confirm intended additive semantics vs GPU twin, align, pixel-test α<1 additive. **Confidence:** Medium.

### F-12 — BT.709 transfer aliased to sRGB
- **Severity:** Low · **Class:** Mathematics/Maintainability · **Status:** Verified (code read; external diff computed vs BT.709 OETF formula)
- **Evidence:** `color/src/lib.rs:204-205,214` (personally verified) with Premiere rationale comment; enum comment elsewhere says “pure 2.4 gamma” (mismatch noted by sub-audit D).
- **Math:** max |sRGB-encode − BT.709-OETF| = 0.062 over linear 0.01–0.99 (Python).
- **Impact:** “BT.709” projects get sRGB transfer; ≈16/255 worst-case encoded error midtones. Deliberate, but the type name lies.
- **Recommendation:** rename to `DisplayGamma24` or implement true OETF; fix stale comment. **Confidence:** High (code), Medium (materiality).

### F-13 — Three export pipelines; dead registries; duplicated math homes
- **Severity:** Medium · **Class:** Architecture/Maintainability · **Status:** Partially Verified (sub-audit B; canonical path personally spot-verified)
- **Evidence:** canonical `runtime/pipeline.rs::run_export_job` vs legacy `job.rs` (test-included only, `runtime/src/lib.rs:40-50`) vs `octavius-playback/src/export_chain.rs` (no desktop caller); `crates/effects` registry comment “ZERO consumers” (`effects/src/lib.rs:51-55`); `crates/capabilities` returns empty lists + hardcoded memory (`capabilities/src/lib.rs:63-84`); sRGB ≥10 copies; audio whole/streaming twins.
- **Impact:** parity surface ×3 per feature; dead crates mislead capability reporting.
- **Recommendation:** delete or quarantine legacy pipeline + dead crates after parity harness migration; single-source sRGB (link WGSL generators to one Rust source). **Confidence:** Medium-High.

### F-14 — Hardware encoding never selected; native-H.264 timestamps discarded
- **Severity:** Medium · **Class:** Performance/Integration · **Status:** Partially Verified (sub-audit B with line cites; default profile test verified by sub-audit)
- **Evidence:** preference walk picks `libx264` when present (`muxer/profiles.rs:520,598-608`); `AccelMode` stored, unused (`protocol/export_config.rs:35-42`, `muxer/lib.rs:230`); native PTS computed (`pipeline.rs:894-895`, `h264enc`) then elementary-file + `-c:v copy` regeneration (`muxer/lib.rs:501-533`); ffmpeg path emits only `-framerate` (grep: 8 sites, no timebase flags).
- **Impact:** export time on NVENC/QSV machines left on table; A/V sync rests solely on frame-count÷rate (fragile for any future VFR/drop handling).
- **Recommendation:** honor `AccelMode` (prefer HW when present, fall back SW); carry timestamps via muxer API or document frame-count contract + test A/V drift on 10-min export. **Confidence:** Medium.

### F-15 — ONNX runtime via index-transmuted FFI from CWD/env; silent segmenter fallback
- **Severity:** Medium · **Class:** Security/Reliability · **Status:** Partially Verified (sub-audit B line cites)
- **Evidence:** `ort_sys.rs` transmutes `OrtApi` by index, `get_api(17)` (:286-321); discovery env→relative `checkpoints/onnxruntime.dll`→System32 (`ort_probe.rs:32-39`); hardcoded absolute checkpoint path + silent analytical fallback (`inference.rs:61-69`); 4 intra-op threads fixed.
- **Impact:** DLL-planting if CWD attacker-influenced; silent quality collapse (neural→analytical) with no user signal; FFI table fragility across ORT versions.
- **Recommendation:** use `ort` crate (or pin+hash the DLL, load only from app dir), surface fallback loudly, remove absolute dev path. **Confidence:** Medium.

### F-16 — Tauri fs permission unscoped in capability file; broad asset scope; permissive dev CSP
- **Severity:** Medium · **Class:** Security · **Status:** Verified (config files personally read); exploitability Inferred
- **Evidence:** `capabilities/default.json:6-14` — `"fs:default"` with no scope object (sole capability file); `tauri.conf.json:26-35` asset scope includes `$HOME/{Videos,Pictures,Music,Downloads}/**`; CSP :23 has `'unsafe-eval'`, `connect-src https:`, `frame-src https:`; prod override tightens (sub-audit C). No shell plugin (positive). Runtime `allow_file` widening on media import (sub-audit C).
- **Impact:** defense-in-depth gap: renderer compromise (e.g. via malicious project/preview content) inherits broad FS read. Preconditions nontrivial.
- **Recommendation:** explicit fs scope (app dirs + user-picked paths via dialog tokens only), drop `$HOME/**` asset roots or justify per-feature, ship prod CSP in dev too. **Confidence:** High (config), Medium (risk rating).

### F-17 — ffmpeg binaries duplicated in LFS; resolver cache trusts size+mtime
- **Severity:** Low-Medium · **Class:** Security/Maintainability · **Status:** Partially Verified (duplication Verified via `git lfs ls-files`; resolver behavior sub-audit B)
- **Evidence:** identical binaries at two tracked paths (421 MB total, §A); production `validated_runtime` resolves only pinned-build locations — documented env/PATH override unreachable (`decoder/src/ffmpeg.rs:211-360`, `resolver.rs:81-262` per sub-audit); cross-process cache keyed path+length+mtime (:252-301).
- **Impact:** repo bloat ×2; same-size/same-mtime binary swap defeats re-validation when cache env set.
- **Recommendation:** single canonical binary location; hash-always or cache keyed by hash prefix; align doc comment with live path. **Confidence:** Medium.

### F-18 — Line-limit collapse in hot subsystems
- **Severity:** Medium · **Class:** Maintainability · **Status:** Verified (counts; scoped sub-counts sub-audit A)
- **Evidence:** 937 files >400 lines repo-wide; `audio_session.rs` 10,762; `history.rs` 2,075; `reducer.ts` 2,181; scoped VCS crates: 90 files >400 (core 71).
- **Impact:** reviewability/blast-radius in exactly the files where defects are costliest (audio session, engine reducers).
- **Recommendation:** grandfather-list + incremental extraction on touch (per project rule), starting with `audio_session.rs` clock/drain split. **Confidence:** High.

### F-19 — TypeScript suite currently red (5 failures, mixed causes)
- **Severity:** Medium · **Class:** Testing · **Status:** Verified by execution
- **Evidence:** §M.1. Two failures are a real behavioral bug (color matte color dropped, untracked Phase-2B test); three are test rot/brittleness (perf assertion, 2 stale source-text contracts).
- **Impact:** dirty tree cannot be called green; string-contract brittleness trains engineers to ignore the suite.
- **Recommendation:** fix matte bug; convert source-text contracts to behavioral tests (inject stub transports, assert calls — pattern already used elsewhere in suite); quarantine perf assertion behind machine profile. **Confidence:** High.

### F-20 — CI does not gate the main test suites
- **Severity:** Medium · **Class:** Testing/Reliability · **Status:** Verified (workflow inventory read)
- **Evidence:** `.github/workflows/` contains only `bridge-wiring-gate.yml` (always-on Node gate) and `canonical-parity.yml` (path-filtered; runs canonical/transition parity + `ner-evaluation` lib). No workflow runs octavius-vcs/core/format, TS suite, or export workspace on push.
- **Impact:** regressions land silently; “tests pass” claims are manual and perishable.
- **Recommendation:** add push/PR jobs: engine 3-crate suite (per project §11 command), TS suite, export lib tests (GPU-less leg labeled as such). **Confidence:** High.

---

## O. Production Readiness Assessment

Statuses: PASS · PASS WITH LIMITATIONS (PWL) · FAIL · BLOCKED · NOT TESTED. Source-level ≠ runtime-level proof throughout.

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Architectural coherence | PWL | F-13 triple pipelines/dead registries |
| 2 | Functional completeness | **FAIL** | F-01; WSOLA/settings placeholders (§D) |
| 3 | Mathematical correctness | **FAIL** | F-02, F-03, F-04 (render); timing core PASS (§F.1) |
| 4 | Data integrity | PWL | Gate/commit discipline strong; F-08, F-09 |
| 5 | Frontend/native consistency | **FAIL** | F-05, F-06; four save artifacts |
| 6 | Preview/export consistency | **FAIL** | F-02, F-03, F-04; raster/backend divergence (§J) |
| 7 | Performance | NOT TESTED | No runtime measurement (§H) |
| 8 | Resource management | PWL | Bounded windows/rings; legacy buffered path (139 GiB arithmetic) |
| 9 | Concurrency safety | PWL | Source-level only; three-clock offsets (§F.7) |
| 10 | Error handling | PWL | Gated paths exemplary; ungated/swallowed paths enumerated |
| 11 | Recovery | PWL | Format recovery tests executed ✓; VCS crash suite present, not run |
| 12 | Security | PWL | No shell plugin/pinned ffmpeg ✓; F-15/F-16/F-17 |
| 13 | Test reliability | PWL | 319 Rust ✓ executed; TS 3966/3971; main suites ungated (F-20) |
| 14 | Packaging | NOT TESTED | `tauri.conf.json` bundle `targets:"all"` + resources declared; no build run |
| 15 | Installation | NOT TESTED | — |
| 16 | Upgrade/compatibility | PWL | Schema v1, tolerant decode, zero migrations (nothing to migrate yet) |
| 17 | Observability | PWL | Telemetry/perf commands exist; runtime behavior unverified |
| 18 | Maintainability | **FAIL** | F-18 |

**Overall: NOT PRODUCTION READY.** Blockers are F-01 (if VCS is a shipped claim), F-02/F-03/F-04 (render correctness), and the unexecuted main suites + red TS tree. Nothing here requires a rewrite; every blocker is a bounded fix or a bounded decision.

---

## P. Architectural Appropriateness & Proportionality (consolidated)

Over-engineered: three export pipelines; three fps types + two tick scales; dead `effects`/`capabilities` crates; dual audio render twins; 17-adapter registry whose `merge()` is never dispatched in production combine (validation-only participation — the abstraction advertises more than the path uses); dormant second shell (GPUI) + dormant preview stacks (Remotion/twgl deps). Under-engineered: checked tick math unused (F-07); ONNX FFI loading (F-15); hardware-encode selection (F-14); CI gating (F-20); DAG corruption handling (F-08). Appropriately engineered: publication gate + candidate rule; unique-MCA merge with monolithic domain merge; exact rational export timestamps; consumed-frame audio clock; pinned-binary process trust; dialog-token FS gating.

---

## Q. Executive Engineering Verdict & Resume Protocol

### Q.1 What is genuinely complete / correct
VCS engine internals (gate, hash chain, MCA merge — pending suite execution for runtime proof); octavius-core/format (319/319 executed ✓); single-authority keyframe bézier; exact export frame timing; BS.1770 loudness equations; sRGB/PQ/HLG constants; canonical export pipeline structure (preflight→stream→validate→promote).

### Q.2 What is partial, questionable, or risky
VCS in production (off); preview=export pixel identity (F-02/03/04); time-policy coherence (F-05/06); plain-save integrity (F-09); mask/ONNX loading (F-15); Tauri FS scoping (F-16); hardware encode (F-14); test gating (F-20); current TS tree (F-19).

### Q.3 Prioritized next investigations (exact stopping position)
1. Fix F-02 (+inverted test) and F-03 (one blend space); resolve F-04 contract; land CPU↔GPU pixel-parity tests at α∈{0.25,0.5,1}, θ∈{−45°,30°,90°} — on a GPU machine, not self-skipping.
2. Execute `cargo test -p octavius-vcs` (619) and `rust/export` workspace lib tests; record counts; then Tauri IPC tests under `vcs-test` feature.
3. Decide F-01 (ship VCS or remove UI). If ship: desktop E2E create→save→branch→edit→merge→restore→reopen-fresh-process.
4. Unify ms→frame policy (F-06) + fps derivation (F-05); rename export tick scale; property-test tick conversions at millihertz rates.
5. F-08 DAG fail-closed; F-09 gate all write paths.
6. Runtime baseline (new measurement pass, desktop authorized): export wall-time/memory per profile at 1080p, preview frame latency, 10-min A/V drift check, session memory growth.
7. Remaining deep-read queue: `octavius-playback` remainder, `decoder/gstreamer_provider.rs`, `preview_pipeline/*`, captions/clipping internals, connector source.
8. CI jobs per F-20; fix F-19 (matte bug first).

### Q.4 Evidence-level legend (applies to the whole document)
**Verified** = read in source by lead auditor *or* executed. **Partially Verified** = sub-audit source-cited + spot-checked, or code verified with impact inferred. **Inferred** = algebraic/structural consequence, not executed. **Unverified** = presence only. Desktop/runtime/production deployment proof: **none claimed** — the desktop app was not launched during this engagement.

*End of audit record. Companion artifacts: `octavius-coverage-ledger.csv` (6,898-row disposition ledger), `audit_ledger.py` (its generator), Python reference calculations transcribed in §F (re-runnable from the equations cited).*
