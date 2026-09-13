# Octavius Studio Native — Known Limitations (0.2.0)

This is a Preview/Developer build (M0). The limitations below are intentional scope cuts for the native bootstrap — each maps to a later milestone.

| # | Area | Limitation | Milestone that resolves it | Workaround |
|---|------|------------|----------------------------|------------|
| 1 | Motion presets | 18 Remotion presets (88 files, 92k lines) not rendered; clips show "Unsupported in this version" badge. Project data preserved. | M9 / deferred GA per spec §19 | Keep such projects in web app |
| 2 | Scopes | Waveform/RGB Parade/Vectorscope/Histogram are placeholders (Slint TabWidget). | M5 | — |
| 3 | Color workspace | Node graph + 20 color modules not yet in native UI. | M5 | — |
| 4 | Rotoscope | MediaPipe WASM path not ported; `isRotoscopeSubject` clips preserved but not composited. | Deferred | — |
| 5 | AI agent | `features/ai/` (62 files) not ported. | Deferred | — |
| 6 | Stock media | Pexels/SFX/voice catalog proxies not yet in-app (currently direct HTTPS in web). | Deferred | — |
| 7 | Captions | Python `power-word-detection` not bundled; use web app's caption flow and import `.octproj`. | Deferred per user instruction | — |
| 8 | HW decode | Software decode default; DXVA2/D3D11 deferred until software path stable (spec §11). | Post-GA | — |
| 9 | Signing | MSI/ZIP are **unsigned** (no paid cert). Windows SmartScreen will show "Unknown publisher" → "More info → Run". | When budget allows (Azure Trusted Signing) | Help page in docs |
| 10 | Update | No auto-updater yet; manual download. | Post-GA | — |
| 11 | Legacy SDK | `native-export-runtime/sdk/` and `adapter-example.ts` are stale (dot-notation handshake) — retained for reference, not used by native app. | M0 cleanup pending | Use `octavius-app::export_manager` |
| 12 | Temp wipe | Old runtime wiped `%TEMP%\native-export` on start (including asset cache). Native app uses durable `%LOCALAPPDATA%\OctaviusStudio\assets` — old cache location is orphaned and safe to delete. | M0 | — |
| 13 | Bootstrap crate | `crates/bootstrap` (Trimora-branded installer) excluded from workspace — divergent `trimora-runtime` binary name / service.json path. | M0 cleanup | — |
| 14 | Protocol drift | `protocol-schema/*.schema.json` `ExportSubmit.output_path` / `snapshot version const 1` vs Rust `2` — native path does not use `output_path` (output is callee-owned). | M0 schema sync | — |

No limitation silently discards project content (spec Rule F).
