# Native caption engine → React editor wiring (2026-11-26)

## Decision recorded (architectural deviation from D-05/D-07)

**Question.** D-05 defined Quality/Lite as two *LLM* sizes (Qwen3-8B vs 1.7B)
over the same Whisper model, and the first implementation could not link a real
ASR engine. The user's explicit product requirement is a capability-based
in-editor model download using the **whisper.cpp C model**, with no Python and
no installer-bundled model.

**Answer.** The two profiles now differ by **transcription model size**:
Quality = `ggml-large-v3-q5_0.bin` (~1.08 GB, 4 GB RAM), Lite =
`ggml-small-q5_1.bin` (~190 MB, 2 GB RAM). Grammar refinement uses the honest
`IdentityRefiner`; no LLM is downloaded or advertised. The `llm` role remains
in the type system but is deliberately absent from the manifest, so no
unsupported capability is claimed (repo §7).

**Reasoning.** A user choosing "a model for my PC" must be choosing the thing
that actually runs. Two tiers differing only in an unimplemented LLM would be
a silent fiction. Real whisper.cpp is linked via `whisper-rs` behind
`backend-whisper`, enabled by the desktop shell. No silent downgrade: the
profile is explicit and `EngineBundle::installed` fails closed.

## What changed

1. **Manifest (O-01 resolved).** Real SHA-256 LFS OIDs pinned from the exact
   HuggingFace revisions; streaming verify-before-publish; download resumed
   via Range with cooperative cancel and progress; local GGUF import.
2. **Real ASR.** `inference/whisper.rs` implements `Transcriber` with
   whisper.cpp; `EngineBundle::installed(profile, data_dir, language)`.
3. **Tauri adapter.** 7 typed commands + 2 push events; all heavy work in
   `spawn_blocking`; ffmpeg produces the exact 16 kHz mono PCM WAV contract.
4. **Editor UX.** Generate Captions button now gates on a verified model,
   opens an in-editor model setup (RAM/disk facts, explicit tier choice, live
   download progress, cancel, local import), then streams native progress into
   the existing overlay. Generation writes caption clips through the one
   native dispatch facade (candidate/publication path unchanged).
5. **Python path removed from all three generation call sites** (header,
   `use-auto-caption`, AI transcribe). `power-word-detection/` remains on disk
   but is no longer invoked by the editor.

## Files

- `rust/engine/crates/octavius-captions/src/models/{manifest,manager,download}.rs`
- `rust/engine/crates/octavius-captions/src/inference/{mod,whisper}.rs`
- `rust/engine/crates/octavius-captions/Cargo.toml`
- `apps/desktop/src-tauri/src/commands/{captions,captions_dto}.rs`, `commands/mod.rs`, `app.rs`, `Cargo.toml`
- `apps/editor-ui/src/features/editor/bridge/native-captions-client.ts`
- `apps/editor-ui/src/features/editor/captions/model-setup-dialog.tsx`
- `apps/editor-ui/src/features/editor/timeline/header.tsx`
- `apps/editor-ui/src/features/editor/hooks/use-auto-caption.ts`
- `apps/editor-ui/src/features/editor/ai/utils/transcribe.ts`
- `apps/editor-ui/tests/native-captions-contract.test.ts`
- `verify/bridge-wiring-allowlist.json`

## Verification (verbatim results)

- `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-captions --all-features`
  → `146 passed` (lib), `10 passed` (integration), `9 passed` (model_manager), 0 failed.
- `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml` → `Finished dev profile` (2 pre-existing `private_interfaces` warnings).
- `tsc --noEmit -p apps/editor-ui/tsconfig.json` → clean.
- `node --import tsx --test tests/native-captions-contract.test.ts` → 4 passed, 0 failed.
- Full editor suite: 3700 tests / 3695 pass / 5 fail — all 5 are pre-existing and
  in unrelated files (`compare-view-contract`, `editor-dispatch-authority`,
  `frontend-conventions`, `native-audio-transport-contract`,
  `text-native-dispatch-contract`). None reference the caption bridge.

## Status and remaining work

Implemented · Unit-tested · Contract-tested · Compile-verified ·
Integration-tested at the crate level. **Not yet independently audited**, and
**no real-speech E2E run** was performed (no speech fixture + model download in
this session). Remaining: run one real audio→captions pass with a downloaded
model in a packaged build; add cross-platform CI for the C++ toolchain; decide
whether to reintroduce LLM refinement as a third explicit tier.
