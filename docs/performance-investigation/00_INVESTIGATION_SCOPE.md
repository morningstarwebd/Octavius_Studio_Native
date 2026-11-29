# 00 — Investigation Scope and Repository Baseline

## 1. Repository State (Observed)
- **Git Root**: `D:/Octavius_Studio_Native`
- **Current Branch**: `improvement`
- **Current Commit**: `756fb5d3262fa559c186a62aff7d7be096b542b2`
- **Working Tree Status**: Modified and untracked files present across `apps/desktop/scripts/dev.mjs`, `apps/desktop/src-tauri/src/commands/media.rs`, `apps/editor-ui/src/...`, `rust/export/crates/decoder/src/streaming/process.rs`, `rust/export/crates/gpu/src/executor/passes.rs`, and `docs/`. All existing user modifications were preserved untouched.

## 2. Active Application Structure
- **Root**: `package.json` (`octavius-studio-native`), empty `Cargo.toml` (intentional; `apps/desktop/src-tauri/Cargo.toml` declares `[workspace]`).
- **Desktop Shell**: `apps/desktop/src-tauri/` (`octavius-tauri-shell` v0.1.0, Tauri 2 + WebView2 on Windows).
- **Frontend UI**: `apps/editor-ui/` (`octavius-studio` v1.0.0, Next.js 16.0.7 + React 19 + Remotion 4.0.448 + Tailwind 4).
- **Native Engine Crates**: `rust/engine/crates/*` (`octavius-core`, `octavius-app`, `octavius-playback`, `octavius-media`, `octavius-preview-cache`, `octavius-vcs`, `octavius-format`, `octavius-audio-transit`, `octavius-captions`, `octavius-clipping`).
- **Native Export/Render Crates**: `rust/export/crates/*` (`ner-gpu`, `ner-decoder`, `ner-evaluation`, `ner-renderer`, `ner-audio`, `ner-runtime`, `ner-protocol`, `ner-render-graph`, `ner-mask-intel`, `ner-muxer`, `ner-capabilities`).

## 3. Baseline Build & Check Verification
- **TypeScript (`pnpm --dir apps/editor-ui typecheck`)**: **PASSED** (`tsc --noEmit`, exit code 0).
- **Rust (`cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml`)**: **PASSED** (exit code 0, 1m 34s).
- **Frontend Unit Tests (`pnpm --dir apps/editor-ui test`)**: Ran `node --import tsx --test tests/*.test.ts` past `GATE8: browser_authorize_action is grantable via deep_browser`, then hung waiting on an open event-loop handle in the test process and was cancelled (`task-43`).
- **Release Binary / Live GUI Runtime**: `apps/desktop/src-tauri/target` contains only `debug` (no `release` build or `dist/` artifact present). Live GUI runtime profiling (T01-T18) was **NOT EXECUTED** in this headless CLI session; all runtime-only metrics are explicitly marked `UNVERIFIED` pending instrumented dev/release runs.

## 4. Methodology
Every finding in this audit is derived from direct inspection of tracked/untracked source files, build manifests, and compiler/check outputs. Confirmed code-level defects and architectural bottlenecks are separated from unverified runtime hypotheses.
