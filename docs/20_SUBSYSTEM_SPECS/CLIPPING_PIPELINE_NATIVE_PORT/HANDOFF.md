# Handoff — native clipping subsystem

## Where things stand

The offline clipping pipeline is implemented end to end as code: Rust engine crate → Tauri commands/events → React editor dialog → timeline import. Engine tests (35) and the new frontend contract tests (4) pass; the shell compiles and the editor typechecks. Docs are uncommitted, per project rule.

## What to do next

1. Install a Whisper GGUF model through the existing caption model setup (`octavius_captions_probe` / `octavius_captions_import` or the in-editor model dialog). Then run a real E2E: right-click a long video clip → Clip this video → wait for progress → inspect results → import one clip → verify timeline cuts and that the project survives save/reopen in a fresh process.
2. Run an independent audit that asks "what silent edit-loss is still possible?" — especially around `octavius_clipping_import` (batch rollback, stale revision, historical preview gate) and result deletion (files under app-data).
3. Add caption clips with word-level timing on import if "proper lines" must be editable in the timeline rather than baked into the rendered MP4.
4. Decide whether to reduce up-front rendering cost by rendering preview proxies and full MP4s only on selection; current behavior renders all candidates.
5. Run full workspace acceptance tests and the bridge-wiring gate after resolving its pre-existing unrelated failures.

## Traps to avoid

- Do not reintroduce the Python backend, HTTP endpoints, webhooks, API keys, or a second frontend.
- Do not change interpolated cut timings to word timings without an explicit decision — the current cut algorithm is deliberately the Python one, preserved for fidelity.
- Do not add new persistent `Clip` fields; generated metadata lives in the clip set and existing `details`/`metadata` paths.
- `ClipCandidate.duration` is the span including gaps; ranking uses the summed rendered duration. Confusing the two silently changes ranking.
- `engine.rs`/`captions.rs` warnings and bridge-gate failures listed in the implementation report are pre-existing; do not "fix" them as part of this subsystem unless separately approved.
- The shell needs `LIBCLANG_PATH` and `CMAKE` in this environment to build `whisper-rs-sys`.
