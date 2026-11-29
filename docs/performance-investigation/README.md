# Octavius Studio — Complete Performance, Responsiveness & Reliability Investigation

This directory contains the independent, source-code-driven and command-verified performance, responsiveness, and reliability investigation of **Octavius Studio Native** (`d:\Octavius_Studio_Native`).

## Investigation Reports

| # | Report | Scope |
|---|---|---|
| 00 | [00_INVESTIGATION_SCOPE.md](./00_INVESTIGATION_SCOPE.md) | Git baseline, workspace layout, build/runtime configs, verification status |
| 01 | [01_ACTUAL_ARCHITECTURE_MAP.md](./01_ACTUAL_ARCHITECTURE_MAP.md) | Reconstructed execution graph, boundaries, state owners, threads |
| 02 | [02_ENGINE_ORCHESTRATOR_AUDIT.md](./02_ENGINE_ORCHESTRATOR_AUDIT.md) | `AppState`, `Store`, command dispatch, locking, snapshot/revision orchestration |
| 03 | [03_PREVIEW_AND_RENDERING_AUDIT.md](./03_PREVIEW_AND_RENDERING_AUDIT.md) | End-to-end preview pipeline: clock -> scheduler -> render -> ring -> IPC -> WebGPU |
| 04 | [04_MEDIA_DECODER_AUDIT.md](./04_MEDIA_DECODER_AUDIT.md) | `StreamingVideoProvider`, FFmpeg subprocesses, hwaccel, seeking, caching |
| 05 | [05_TIMELINE_ENGINE_AUDIT.md](./05_TIMELINE_ENGINE_AUDIT.md) | Timeline UI, DOM virtualization, geometry, drag, evaluation |
| 06 | [06_IMPORT_AND_MEDIA_BROWSER_AUDIT.md](./06_IMPORT_AND_MEDIA_BROWSER_AUDIT.md) | `import_slot`, media probing, extraction, Project Panel |
| 07 | [07_EFFECTS_KEYFRAMES_AND_CURVES_AUDIT.md](./07_EFFECTS_KEYFRAMES_AND_CURVES_AUDIT.md) | Effect controls, coalescing, KeyframePanel, CurveTab, ColorWorkspace |
| 08 | [08_VERSION_CONTROL_AND_PERSISTENCE_AUDIT.md](./08_VERSION_CONTROL_AND_PERSISTENCE_AUDIT.md) | `VCS_ENABLED`, project save/load, `localStorage` autosave |
| 09 | [09_AUDIO_ENGINE_AUDIT.md](./09_AUDIO_ENGINE_AUDIT.md) | `AudioSession`, cpal ring, `octavius_audio_load`, `AudioAnalysisEngine` |
| 10 | [10_FRONTEND_PERFORMANCE_AUDIT.md](./10_FRONTEND_PERFORMANCE_AUDIT.md) | React 19 subscriptions, workspace unmounting, scopes rAF loop |
| 11 | [11_RUST_GPU_AND_RESOURCE_AUDIT.md](./11_RUST_GPU_AND_RESOURCE_AUDIT.md) | `RenderGraphExecutor`, texture allocations, pass submissions, readback |
| 12 | [12_MODERN_NLE_ARCHITECTURE_COMPARISON.md](./12_MODERN_NLE_ARCHITECTURE_COMPARISON.md) | Comparison with DaVinci Resolve, Premiere Pro, Final Cut Pro |
| 13 | [13_GAME_ENGINE_OPTIMIZATION_APPLICABILITY.md](./13_GAME_ENGINE_OPTIMIZATION_APPLICABILITY.md) | Applicability of frame-pacing, render graphs, job systems, residency |
| 14 | [14_DEVELOPMENT_VS_PRODUCTION_COMPARISON.md](./14_DEVELOPMENT_VS_PRODUCTION_COMPARISON.md) | Workspace Cargo profile split, Webpack/Next dev vs Tauri release |
| 15 | [15_CROSS_SUBSYSTEM_CONTENTION_MAP.md](./15_CROSS_SUBSYSTEM_CONTENTION_MAP.md) | Cascading bottlenecks and cross-subsystem contention chains |
| 16 | [16_ROOT_CAUSE_REGISTER.md](./16_ROOT_CAUSE_REGISTER.md) | Consolidated register of all confirmed defects, bottlenecks, and hypotheses |
| 17 | [17_MODERNIZATION_AND_REMEDIATION_ROADMAP.md](./17_MODERNIZATION_AND_REMEDIATION_ROADMAP.md) | Staged P0-P3 implementation plan with exact files and risks |
| 18 | [18_PERFORMANCE_ACCEPTANCE_TEST_PLAN.md](./18_PERFORMANCE_ACCEPTANCE_TEST_PLAN.md) | Controlled T01-T18 test matrix, telemetry requirements, and budgets |
