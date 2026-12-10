Editing Workspace audit — initial findings
The requested forensic audit is not complete. I traced the editor entry points, panel layout, native dispatch, media import, preview delivery, and export entry paths. I have not traced every panel operation through final pixels or verified the full workflow in the running application, so I cannot yet answer whether Octavius reliably produces the intended final video.

This was a read-only audit. I changed no source files. The worktree already contained extensive uncommitted changes when I began; the findings below concern that current state.
Repository and architecture map
The edit workspace is a Next.js/React interface hosted by Tauri. [editor.tsx (line 489)](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/editor.tsx:489) installs the editor providers and native preview, transport, audio, and revision bridges. Tauri registers the editing commands in [app.rs (line 15)](D:/Octavius_Studio_Native/apps/desktop/src-tauri/src/app.rs:15) and holds the native project store.

The large-screen edit layout has six primary panel containers: Source Monitor, Project, Program Monitor, a side panel for transitions/keyframes, Timeline, and a right panel with effects, text, subtitle, and recording tabs. Rotoscope and scopes can open separately. This count comes from [sidebar-panels.tsx (line 25)](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/layout/sidebar-panels.tsx:25) and [editor-areas.tsx (line 47)](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/layout/editor-areas.tsx:47).

A source-traced portion of the execution path is:
Project panel → native media import → Rust project store
Timeline/control action → local optimistic reducer → Tauri dispatch → Rust reducer
Rust project → scene evaluation → native renderer → Tauri frame channel
                                           → WebGPU/WebGL2 canvas
Rust project → export snapshot → runtime frame loop → encoder/muxer
The Program Monitor canvas uses WebGPU or WebGL2 to display frames delivered by the native path; its backend selection is in [webgpu-preview-canvas.tsx (line 213)](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx:213). Export calls the Rust runtime’s frame evaluation and renderer in [pipeline.rs (line 788)](D:/Octavius_Studio_Native/rust/export/crates/runtime/src/pipeline.rs:788). Shared renderer components are present, but pixel parity has not been established.
Confirmed source-level findings
ID	Severity · category	Evidence and impact
EA-01	High · integration defect	The UI builds an export snapshot and stages mattes before submitting the job in [use-download-state.ts (line 166)](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/store/use-download-state.ts:166). A queued job clones the then-current native project only when its worker claims the job in [export.rs (line 610)](D:/Octavius_Studio_Native/apps/desktop/src-tauri/src/commands/export.rs:610). Edits made while a job waits can therefore change its rendered content after its range and matte staging were calculated. The exact resulting pixels still need a queued-job runtime reproduction.
EA-02	High · mathematical/integration defect	The project model supports an exact rational timebase in [model.rs (line 292)](D:/Octavius_Studio_Native/rust/engine/crates/octavius-core/src/model.rs:292), and playback selects that rate in [playback.rs (line 130)](D:/Octavius_Studio_Native/apps/desktop/src-tauri/src/commands/playback.rs:130). Export accepts integer fps; the main UI rounds the snapshot rate in [tauri-export-adapter.ts (line 120)](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/render/tauri-export-adapter.ts:120), and the native config path also rounds it in [export.rs (line 503)](D:/Octavius_Studio_Native/apps/desktop/src-tauri/src/commands/export.rs:503). A 24000/1001 sequence is thus sampled for export at 24 fps. That is about 86 frame positions per hour different from the sequence timebase.
EA-03	Medium · state integration defect	[dispatch-facade.ts (line 252)](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts:252) applies an edit locally before native dispatch. A native false triggers reconciliation, but a rejected IPC promise at [line 297 (line 297)](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts:297) only reports the error and returns null. The optimistic edit can remain visible without native ownership. The existing failure test confirms local application and error reporting, but does not require reconciliation: [editor-dispatch-facade-contract.test.ts (line 243)](D:/Octavius_Studio_Native/apps/editor-ui/tests/editor-dispatch-facade-contract.test.ts:243).


Checks and limits
Targeted tests: The dispatch facade and authority tests passed 29/29. That result supports the tested dispatch contracts; it does not invalidate EA-03 or verify an end-to-end edit.

Runtime workflow: Import → edit → preview → export → inspect output → save/reopen remains unverified in this audit. Decoder selection, sustained playback, audio continuity, effects and mask parity, and resource behavior also remain open. No performance result is claimed.

Industry reference: Official documentation establishes queued export while editing in Premiere Pro, edit-page keyframes in DaVinci Resolve, supported media formats in Final Cut Pro, and desktop multitrack editing in CapCut. These establish comparison capabilities, not Octavius compatibility.

The priority for the remaining audit is to reproduce EA-01 with a queued export, compare fractional-rate preview and export frames for EA-02, then trace each panel’s data into native evaluation and an inspected output file. Until those paths are verified, a production-readiness verdict or complete set of eleven reports would overstate the evidence.