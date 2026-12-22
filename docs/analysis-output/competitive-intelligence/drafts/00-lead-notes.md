# Lead investigator notes (working register)

Updated 2026-12-22. Central findings read directly by the lead, plus delegation state.
This file is the canonical evidence register; subsystem drafts 01–09 feed it.

## Repository boundary and scale

Top-level first-party areas (verified by filesystem inventory):

| Area | Kind | Files* | Lines* |
|---|---|---|---|
| `rust/engine` | Rust workspace (Octavius-owned crates) | 881 | 276,824 |
| `rust/export` | Rust workspace (reused export runtime, `ner-*`) | 519 | 205,263 |
| `apps/desktop/src-tauri/src` | Rust (Tauri shell) | 258 | 101,809 |
| `apps/editor-ui/src` | TS/TSX (Next.js editor UI) | 921 | 188,186 |
| `connector` | TS package (NLE interchange) | 23 | 2,540 |
| `power-word-detection` | Python/TS caption tool | 57 | 4,965 |

\* Counting `.rs/.ts/.tsx/.js/.mjs/.py`, excluding `node_modules`, `vendor`, `dist`, `target`, `__pycache__`.

Total first-party ≈ **779,587 lines / 2,659 files**. Full line-by-line coverage in one session is not feasible; the coverage ledger records dispositions and uninspected ranges honestly.

Other top-level trees:
- `node_modules/` at root (223 vendored JS packages) and `rust/vendor/cpal` (vendored cpal fork).
- `verify/` — runtime evidence artifacts (logs, screenshots, mjs probes). Evidence, not source.
- `docs/` — documentation (claims to verify, never evidence). `analysis-output/` — prior audit outputs (not used as evidence).
- `packaging/` (WiX MSI build), `scripts/` (CI gates, codemods), `.github/workflows` (4 gates), `capabilities/effects.json`, `specs/`, `tools/`.
- Root `Cargo.toml` is 0 bytes: no root workspace; workspaces are `rust/engine` and `rust/export`, plus `apps/desktop/src-tauri`.

## Git state (2026-12-22)

- Branch `production-readiness` tracking `origin/production-readiness`.
- HEAD `0402ce46d feat(shell): allow a dev-only frontend URL override in setup`.
- ~70 modified tracked files + many untracked entries: active work in progress. Not touched.

## Architecture facts read by the lead

1. **Single dispatch boundary.** `apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts` is the one UI→engine dispatch boundary. It deep-clones each command once, applies it to the local TS store synchronously, then (inside the Tauri shell) mirrors it to Rust through `native-content-driver.ts`.
   - Under **native authority** (`bridge/native-authority.ts`) the TS leg is a **non-undoable optimistic preview**; Rust history owns undo. Under migration **mirror** mode TS is a co-writer.
   - Declines/rejections are reconciled from authoritative Rust truth; commands are batched into one Rust undo entry per gesture/agent task.
   - Source: `dispatch-facade.ts:1-536`.
2. **Dual reducer implementations.** `apps/editor-ui/src/features/editor/engine/engine-core.ts` (TS) and `rust/engine/crates/octavius-core` (Rust, documented as "TS-EXACT conversion of engine-core.ts", `lib.rs:1-7`). Semantic drift between the two is a structural risk; the facade's decline reconciliation is the mitigation.
3. **One managed native state.** The Tauri shell owns one `AppState` around `octavius-app::Store` (project + undo + clipboard); all editing commands operate on it (`apps/desktop/src-tauri/src/lib.rs:10-18`).
4. **IPC surface** is declared once in a macro in `app.rs:13-410` (`octavius_registered_commands!`) shared by production and IPC tests. Count is on the order of 250 commands, spanning VCS, project IO, dispatch, playback/preview, audio, captions, clipping, masks, export, browser automation, AI gateway, media providers.
5. **Workspace layout.** `rust/engine` members: octavius-core, octavius-format, octavius-vcs, octavius-app, octavius-media, octavius-playback, octavius-preview-cache, soundcraft-dsp, craft-media, craft-xml, craft-audio, rnnoise, octavius-audio-lab-core, octavius-captions, octavius-clipping. `rust/export` members: protocol, runtime, decoder, renderer, gpu, encoder, audio, muxer, snapshot, evaluation, effects, color, preflight, render-graph, forensic, mask-intel, curves, curves-wasm, tests (+ bootstrap excluded). `rust/export` is consumed by the engine via path dependencies, never forked (`rust/engine/Cargo.toml:29-31`).
6. **Toolchain.** stable Rust, `x86_64-pc-windows-msvc`; clippy cogn complexity 40, too-many-lines 800; cargo-deny config with 4 ignored advisories (paste, ttf-parser, zip).
7. **Capabilities manifest** `capabilities/effects.json` currently declares **10 transitions** only (CrossDissolve, Fade, AdditiveDissolve, NonAdditiveDissolve, FilmDissolve, DipToBlack, DipToWhite, Wipe, Slide, Push) with execution/alpha/mask/keyframe/preview/export/fallback/cache flags; Wipe/Slide/Push are Rgba8-only with `fallback: Reject`.

## Tooling limitations (recorded)

- `firecrawl_search`: `CLOUD_ONLY` (HTTP 501) in this session. `firecrawl_scrape` works.
- `websearch`: HTTP 402 (requires payment) in this session.
- `helpx.adobe.com` blocked to Firecrawl ("Access Denied") and to `webfetch` ("Unable to fetch").
- Consequence: competitor research relies on direct fetches of adobe.com and blackmagicdesign.com product pages; deep user-guide specs are unknown.

## Delegation state (Phase 1)

| Draft | Area | Agent | Status |
|---|---|---|---|
| 01 | Frontend editor-ui | subagent | running |
| 02 | Core model & editing | subagent | running |
| 03 | App dispatch & persistence | subagent | running |
| 04 | Media / playback / preview | subagent | running |
| 05 | Rendering / effects / colour / GPU | subagent | running |
| 06 | Audio / captions / clipping | subagent | **complete** |
| 07 | Export runtime | subagent | running |
| 08 | VCS / connector / tools | subagent | running |
| 09 | Shell / browser / AI / lifecycle | subagent | running |
| 10 | Premiere research | lead | evidence collected |
| 11 | Resolve research | lead | evidence collected |

## Open reconciliation questions

- Exact count and disposition of registered IPC commands (macro list).
- TS↔Rust reducer parity: which commands diverge, and is it tested?
- Effect/transition registry truth (52/39/51 claimed historically in `verify/N0_HARNESS.md` vs 10 transitions in `capabilities/effects.json`).
- Which preview/render paths are actually reachable at runtime (native surface vs webview vs CPU fallback).
- Whether `power-word-detection` is wired into the product or standalone tooling.
- VCS production kill-switch state (`state/core.rs:44-46` per docs).
