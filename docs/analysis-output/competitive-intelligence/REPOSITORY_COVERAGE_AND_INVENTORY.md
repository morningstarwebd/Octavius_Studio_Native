# REPOSITORY COVERAGE AND INVENTORY

Octavius Studio Native · Competitive Intelligence Programme · 2026-12-22

This document records the real repository boundary, what was inspected, at what depth,
and what was not. It is deliberately conservative: no completeness percentage is claimed
that the evidence does not support.

## 1. Method and evidence rules

- The repository at `D:\Octavius_Studio_Native` is the primary source of truth for Octavius.
- Existing documentation (`Readme.md`, `docs/**`) was used only to locate files and terminology,
  never as proof that a capability exists.
- Source inspection was performed by nine parallel research agents with disjoint scopes,
  each writing an evidence draft under `analysis-output/competitive-intelligence/drafts/`,
  plus central inspection by the lead investigator.
- Every claim in the draft set carries a file path and, where applicable, a line range.
- No repository source file was modified. No commit, branch change, or staging was performed.
- No long build or full test suite was executed during this investigation.

## 2. Repository boundary (verified from the filesystem)

| Top-level entry | Kind | Notes |
|---|---|---|
| `apps/desktop` | First-party source | Tauri 2 desktop shell (Rust) + packaging config |
| `apps/editor-ui` | First-party source | Next.js 16 / React 19 editor UI (TS/TSX) |
| `rust/engine` | First-party source | Octavius-owned Rust workspace (15 crates) |
| `rust/export` | First-party source | Reused export/render runtime workspace (`ner-*`, 19 members) |
| `rust/vendor/cpal` | Vendored third-party | cpal audio fork (WASAPI lifetime fixes) |
| `connector` | First-party source | NLE interchange package (`@octavius/connector`) |
| `power-word-detection` | First-party source | Python FastAPI + caption engine, standalone caption tooling |
| `native/cef-host` | First-party source | Native host directory (CEF host; see shell findings) |
| `tools` | First-party tooling | typography-bench, text-subtitle-qc, dead-code-removal |
| `specs` | Specifications | canonical-text-schema, capish-replica |
| `capabilities` | Generated manifest | `effects.json` (declared capability flags) |
| `scripts` | Build/CI tooling | capability generator, codemods, vendored-deps gate |
| `packaging` | Build artifacts/config | WiX/`Product.wxs`, release scripts, `output.msi` (955 MB artifact) |
| `.github/workflows` | CI | bridge-wiring-gate, canonical-parity, engine-workspace-gate, windows-release-gate |
| `verify` | Runtime evidence artifacts | Logs, screenshots, probe scripts from prior verification work |
| `docs` | Documentation | Engineering control, audits, architecture notes — claims to verify |
| `analysis-output` | Output | Prior analysis products and this programme's deliverables |
| `node_modules` | Vendored third-party | 223 JS packages |
| `.workbuddy-ai`, `.commandcode`, `.freebuff`, `.opencode`, `.cargo` | Environment/tool config | Not product source |

## 3. First-party scale (measured 2026-12-22)

Counting `.rs`, `.ts`, `.tsx`, `.js`, `.mjs`, `.py`, excluding `node_modules`, `vendor`,
`dist`, `target`, `__pycache__`:

| Area | Files | Lines |
|---|---:|---:|
| Rust engine (`rust/engine`) | 881 | 276,824 |
| Rust export runtime (`rust/export`) | 519 | 205,263 |
| Tauri shell (`apps/desktop/src-tauri/src`) | 258 | 101,809 |
| Editor UI (`apps/editor-ui/src`) | 921 | 188,186 |
| Connector (`connector`) | 23 | 2,540 |
| Power-word-detection | 57 | 4,965 |
| **Total** | **2,659** | **779,587** |

≈780k lines of first-party code. This is the governing fact for honesty about coverage:
full line-by-line inspection in one session is not feasible, and is not claimed.

## 4. Workspace inventory

### 4.1 `rust/engine` (Octavius editing engine)

Members (`rust/engine/Cargo.toml:3-23`): `octavius-core`, `octavius-format`, `octavius-vcs`,
`octavius-app`, `octavius-media`, `octavius-playback`, `octavius-preview-cache`,
`soundcraft-dsp`, `craft-media`, `craft-xml`, `craft-audio`, `rnnoise`,
`octavius-audio-lab-core`, `octavius-captions`, `octavius-clipping`.

Measured size leaders (`.rs` bytes): octavius-core 2.46 MB / 158 files · craft-audio 2.41 MB /
167 · octavius-vcs 2.12 MB / 226 · craft-media 1.47 MB / 90 · octavius-playback 1.12 MB / 30 ·
octavius-app 0.72 MB / 43.

`rust/export` is **not** a workspace member; it is consumed via path dependencies
("reuse engine as-is, never fork, no second engine", `rust/engine/Cargo.toml:29-31`).

### 4.2 `rust/export` (reused export/runtime stack)

Members (`rust/export/Cargo.toml:3-23`): protocol, runtime, decoder, renderer, gpu, encoder,
audio, muxer, snapshot, evaluation, effects, color, preflight, render-graph, forensic,
mask-intel, curves, curves-wasm, tests. `bootstrap` is excluded from the workspace.

Measured size leaders: evaluation 1.70 MB / 97 files · renderer 1.56 MB / 81 · gpu 1.08 MB / 50 ·
decoder 0.88 MB / 46 · audio 0.78 MB / 52 · runtime 0.47 MB / 32.

### 4.3 Desktop shell

Tauri 2 application (`apps/desktop/src-tauri`, `tauri.conf.json` identifier
`studio.octavius.editor`, dev URL `http://localhost:3001`, frontend dist
`../../editor-ui/out`). Rust source: 258 files / 101,809 lines, including an embedded
Chromium automation subsystem (`browser/`, ~1.3 MB) and the AI gateway (`ai/`).

### 4.4 Editor UI

Next.js 16 / React 19, client-only editor (`apps/editor-ui/src/app/page.tsx` dynamically
imports the editor with `ssr:false`). 921 TS/TSX files / 188,186 lines.
`features/editor` is 776 files / 173,309 lines of that total (panels 139, ai 109, data 69,
engine 55, player 46, timeline 56, bridge 36, …).

### 4.5 Other first-party components

- `connector`: 19 TS source files + 6 test files; classifies snapshot objects
  (NATIVE/TRANSLATE/BAKE/MANUAL), writes xmeml v5, SRT, and a manifest.
- `power-word-detection`: Python FastAPI app + caption engine (alignment, chunking,
  confidence, hallucination guard, LLM judge, renderer) and a Next.js frontend.
- `tools/typography-bench`, `tools/text-subtitle-qc`, `tools/dead-code-removal`: developer tooling.
- `specs/canonical-text-schema`, `specs/capish-replica`: text/caption specifications.

## 5. Inspection coverage

Dispositions per mission vocabulary. "R" = read completely, "P" = partially read with ranges
recorded in the draft, "S" = surveyed (tree + targeted grep + representative samples).

| Subsystem | Draft | Scope size | Disposition summary | Largest unread areas |
|---|---|---|---|---|
| Frontend editor UI | 01 | 921 files / 188k lines | ~75 files R/P; rest S | AI subsystem bodies, most panels, most of the 2,332-line TS reducer |
| Core model & editing | 02 | 162 files / 63k lines | 63 core + 4 format files R; 4 large registries P | Generated registry data tails, test files |
| App layer / dispatch / persistence | 03 | ~500 KB Rust | ~350 KB R/P | Inline tests, preview-presentation halves |
| Media / playback / preview | 04 | ~88k lines | ~10–12k lines read line-by-line; giants sampled | `craft-media` (33k lines) not inspected beyond lib.rs; GStreamer provider |
| Rendering / effects / colour / GPU | 05 | ~147k lines | Surveyed across all crates; key files R/P | Most GPU shader bodies, large parts of evaluation/renderer |
| Audio / captions / clipping | 06 | 6 crates + commands + PWD | Entry points and core files R; large trees sampled | Codec/plugin trees |
| Export runtime | 07 | 6 crates + 2 command files | Main pipeline files R; tests indexed | Decoder/audio/renderer internals beyond export calls |
| VCS / connector / tools | 08 | VCS 226 files + connector 19 + tools + specs | VCS ~20/126 arch files; `vcs.rs` full; 9/19 connector | Most VCS module files |
| Shell / browser / AI / lifecycle | 09 | ~1.5 MB+ | ~20 files R, ~25 sampled | Large perception/research/acquisition modules |

Central files read by the lead: Tauri entry (`lib.rs`, `main.rs`), command registration macro
(`app.rs:13-410`), dispatch facade (536 lines), `state/core.rs:1-90`, workspace manifests,
root configuration, engineering-control context documents (as claims only).

## 6. Exclusions and justifications

| Excluded | Justification |
|---|---|
| `node_modules/` (223 packages), `rust/vendor/cpal` | Vendored third-party dependencies |
| `packaging/output.msi` (955 MB) | Binary build artifact |
| `.next/`, `.next.cold-build-audit/`, `out/`, `dist/`, `target/` | Generated build output |
| `verify/**` images and logs | Runtime evidence artifacts, not source; sampled for methodology only |
| `docs/**`, `Readme.md` | Documentation: used to locate, never as evidence of implementation |
| `analysis-output/**` prior reports | Previous audit products; not used as evidence per mission rules |
| Binary media/font/model assets (`.mp4`, `.wav`, `.onnx`, fonts, `.pak`, `.dll`) | Non-readable or data assets |

## 7. Test evidence register (declared, not executed)

Static counts of test declarations on 2026-12-22:

| Area | Declared tests |
|---|---:|
| `rust/engine` | 2,886 `#[test]`/`#[tokio::test]` |
| `rust/export` | 2,098 |
| Tauri shell `src` | 1,381 |
| Editor UI `tests/` | 3,099 `describe/it/test(` calls |
| Connector `tests/` | 56 |
| Power-word-detection `tests/` | 19 |
| **Total** | **≈9,539** |

These are declarations in source, not passing results. Two static frontend contract tests
were executed by the frontend agent during this investigation (12/12 passed); no other
tests were run. Historical pass/fail claims exist in repository documents and logs but were
not re-executed here.

## 8. Environment and access limitations

- Windows host; Rust stable `x86_64-pc-windows-msvc`.
- Working tree on branch `production-readiness` at HEAD `0402ce46d`, with ~70 modified
  tracked files of active work; all preserved untouched.
- Full playback suite historically cannot run single-process on an 8 GB host
  (documented in engineering-control context); no build was attempted here.
- Web search channels unavailable in this session (HTTP 402 and Firecrawl `CLOUD_ONLY`);
  `helpx.adobe.com` blocked to fetching. See the competitor research deliverables.

## 9. Coverage statement

Inspection covers every major first-party subsystem at least at the level of a named
research pass with recorded dispositions. Deepest coverage: `octavius-core` model/commands/
history/reducer, the dispatch facade and Store path, project persistence and recovery,
preview/playback delivery, rendering parity paths, export pipeline, VCS integrity core and
the shell's command surface. Shallowest: large generated data tables, GPU shader bodies,
the AI panel body, `craft-media`, and the Chromium perception/research modules.

No claim of complete line-by-line coverage of the repository is made.
