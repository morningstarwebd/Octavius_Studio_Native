# Octavius Studio Native — Known Limitations (0.2.0 RC1)

This is a **Release Candidate on the Developer Preview channel** (M0–M3). The limitations below are either intentional scope cuts for the native bootstrap or operator-required gates that cannot be closed from a single non-elevated dev box. Nothing on this list silently discards project content (spec Rule F).

## Functional gaps (planned milestones)

| # | Area | Limitation | Milestone that resolves it | Workaround |
|---|------|------------|----------------------------|------------|
| 1 | Motion presets | 18 Remotion presets (88 files, 92k lines) not rendered; clips show "Unsupported in this version" badge. Project data preserved verbatim. | Deferred per spec §19 | Keep such projects in web app |
| 2 | Timeline GUI | **Resolved in M4 (3017294)** — native timeline now renders real `TrackRow`/`ClipRect` view-models from `octavius_app::timeline` (single coordinate model, hit-testing, snap guides, playhead, ruler ticks, track headers with mute/hide/lock, clip badges for FX/keyframes/link/transitions). Pointer events (select/move/trim/ripple/roll/slip/slide/rate-stretch/razor/scrub) dispatch tested `EditorCommand`s; zoom, scroll, and track add wired. Engine coverage: `crates/octavius-app/tests/timeline.rs` 20 tests. | M4 ✅ | — |
| 3 | Inspector GUI | **Resolved in M5 (this commit)** — registry-driven `EffectControls` (transform, 5 effect kinds with enable/disable/add/remove and per-param slider/color/toggle/select + keyframe "K" button), `TextInspector` (text/font/size/align/color/stroke), `AudioInspector` (volume/pan/mute) all dispatch via reducer and push preview. Effect application / param change / keyframe edit previously tested at engine layer, now wired through GUI. | M5 ✅ | — |
| 4 | Scopes | Waveform / RGB Parade / Vectorscope / Histogram remain placeholder panels with explanatory text — scopes now have real preview frame data available (preview Image) but dedicated scope rendering (histogram/waveform from RGBA) is still deferred. No fake graphics are shown. | M5+ | Use preview scopes via external tools |
| 5 | Color workspace | Node graph + 20 color modules not yet as standalone UI — Lumetri grading is available via `lumetri-color` effect in Effect Controls (3 params: exposure/contrast/highlights) sharing the same GPU pipeline. | M5 ✅ (via Lumetri) | Use effect param controls |
| 6 | Rotoscope | MediaPipe WASM path not ported; `isRotoscopeSubject` clips preserved but not composited. | Deferred | — |
| 7 | AI agent | `features/ai/` (62 files) not ported. | Deferred | — |
| 8 | Stock media | Pexels / SFX / voice catalog proxies not yet in-app. | Deferred | — |
| 9 | Captions | Python `power-word-detection` not bundled; use web app's caption flow and import `.octproj`. | Deferred per user instruction | — |
| 10 | HW decode | Software decode default; DXVA2 / D3D11 deferred until software path stable (spec §11). | Post-GA | — |
| 11 | Signing | MSI/ZIP are **unsigned** (no paid cert). Windows SmartScreen will show "Unknown publisher" → "More info → Run". | When budget allows (Azure Trusted Signing) | Help page in docs |
| 12 | Update | No auto-updater yet; manual download. | Post-GA | — |
| 13 | Legacy SDK | `native-export-runtime/sdk/` and `adapter-example.ts` are stale (dot-notation handshake) — retained for reference, not used by native app. | Cleanup pending | Use `octavius-app::export_manager` |
| 14 | Bootstrap crate | `crates/bootstrap` (Trimora-branded installer) excluded from workspace — divergent `trimora-runtime` binary name / `service.json` path. | Cleanup pending | — |
| 15 | Protocol drift | `protocol-schema/*.schema.json` `ExportSubmit.output_path` / `snapshot version const 1` vs Rust `2` — native path does not use `output_path` (output is callee-owned). | Schema sync pending | — |

## Qualification gates that require an operator, not more code

These 5 items are NOT YET in `QUALIFICATION_REPORT.md` **for reasons of environment, not implementation**. They are what stands between 0.2.0 RC1 and GA (`1.0.0`).

| # | Gate | Why it isn't closed here | Who closes it |
|---|------|--------------------------|---------------|
| A | #2 MSI install / uninstall / upgrade | Building and content-validating the MSI is done (Registry, Shortcut, File, MajorUpgrade, LaunchCondition rows all inspected from the built package; `msiexec /a` extraction succeeded). Running `msiexec /i` on a `perMachine` MSI requires an elevated token — this session has none. | Operator (admin) |
| B | #29 Human-eye DPI at 100/125/150/175/200 % | PerMonitorV2 + long-path + UTF-8 codepage manifest is now embedded and `mt.exe`-verified (extracting it back from the shipped exe yields the exact XML). This removes the systemic blur cause. But confirming no *visual* regression at each scale (text clipping, hit targets, timeline row heights, dialog buttons) requires human eyes. | Operator |
| C | #30 Multi-monitor physical | Slint's winit backend owns monitor transforms and there is no manual coordinate math in `apps/desktop/src/main.rs` to get wrong. But §4 specifically checks *moving the app between monitors at different scale factors*, which requires physical hardware. | Operator (2 monitors, mismatched scale) |
| D | #37 Clean Win10 22H2 + Win11 x64 VMs | Only the dev box (Win11 x64) has been exercised. The ZIP-extract-with-stripped-PATH test is a strong proxy but is not the same as a pristine Win10 22H2 image with no Rust/Node/Python installed ever. | Operator (Hyper-V / VMware) |
| E | §5 Real GUI-driven end-user workflow | Engine-level coverage exists and is green; **M4 (timeline) + M5 (inspectors) now provide the native UI** to click through the workflow. The specific "clean-box with real media" walk still requires a human operator to perform the GUI steps and validate export. | Operator (manual GUI walk) |

No limitation on this list is a silent data loss. Deferred features remain marked Unsupported with preserved project data.
