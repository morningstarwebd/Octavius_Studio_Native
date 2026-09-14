# Octavius Studio Native — Known Limitations (0.2.0 RC1)

This is a **Release Candidate on the Developer Preview channel** (M0–M3). The limitations below are either intentional scope cuts for the native bootstrap or operator-required gates that cannot be closed from a single non-elevated dev box. Nothing on this list silently discards project content (spec Rule F).

## Functional gaps (planned milestones)

| # | Area | Limitation | Milestone that resolves it | Workaround |
|---|------|------------|----------------------------|------------|
| 1 | Motion presets | 18 Remotion presets (88 files, 92k lines) not rendered; clips show "Unsupported in this version" badge. Project data preserved verbatim. | Deferred per spec §19 | Keep such projects in web app |
| 2 | Timeline GUI | `apps/desktop/ui/main.slint` renders the timeline row as four static labels ("V1","V2","T1","A1") — clip rendering, hit-testing, drag-trim, razor, ripple, snap, and playhead scrub from mouse are **not yet wired** to engine commands. The engine layer supports every operation (see `crates/octavius-core/tests/timeline.rs` 15 green tests covering razor/trim/ripple/roll/slip/slide/rate-stretch/ripple-delete/drag/snap/marks); the Slint UI dispatch is M4. | M4 | Drive the engine via a headless workflow test or the eventual GUI |
| 3 | Inspector GUI | Effect / Text / Color / Audio inspector tabs are `Rectangle { Text + vertical-stretch }` placeholders — the registry-driven controls land in M5. Effect application / param change / keyframe edit work through `EditorCommand` at the engine layer (tested by `crates/octavius-app/tests/inspectors.rs`). | M5 | Same as #2 |
| 4 | Scopes | Waveform / RGB Parade / Vectorscope / Histogram are placeholder Slint tab panels. | M5 | — |
| 5 | Color workspace | Node graph + 20 color modules not yet in native UI. | M5 | — |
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
| E | §5 Real GUI-driven end-user workflow | Engine-level coverage of every listed step exists and is green. The specific "click through it on a clean box with real media" walk requires the M4 timeline UI + M5 inspector UI wiring to exist. | Blocked on milestones #2 + #3 above |

No limitation on this list is a silent data loss. Deferred features remain marked Unsupported with preserved project data.
