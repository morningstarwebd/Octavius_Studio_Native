# UI Panels / Shortcuts / Captions / AI Investigation (delegated deep review)

**Scope:** `apps/editor-ui/src/features/editor/**`, `octavius-captions`, caption UI. Static source investigation; no app run.
**Reachability definition:** statically mounted in the shipped layout. Runtime rendering unverified.

## Panel map (summary)
Reachable surfaces: menu bar (9 menus), find dialog, keyboard-shortcuts dialog, preferences, project/sequence settings, Project Media, Source Monitor, Program Monitor, Effect Controls, Text properties, Subtitle editor, Transition/Keyframe/Curve panels, Timeline + header, media toolbar, editing toolbar/toolbox, AI chat + AI settings, caption model setup/generation overlay/import, Video Scopes, Rotoscope, Audio Lab, keyframe strip, browser agent, export workspace (functionally disconnected), connector export.
Unreachable/dead: Save Version dialog, History workspace, VCS badge, Recovery dialog (behind disabled VCS), legacy Captions panel, entire MenuItem/ControlItem family (including BasicCaption/CaptionWords and FloatingControl pickers; `activeMenuItem`/`floatingControl` are never set), Audio Meters (key exists, no component).

## Confirmed defects
| ID | Defect | Location | Severity |
|---|---|---|---|
| U-C1 | **Shortcut labels are false affordances:** 26 labels in `menu-bar.tsx`, 19 in `catalog.ts`, only 9 registered handlers. 13 menu labels have no handler at all; Ctrl+S has a no-op handler; 18/19 catalog labels have none. Reverse gap: real bindings (Space, arrows, I/O, M, Delete, tool keys, Shift+Delete) are missing from the shortcuts dialog. | `menu-bar.tsx:327-607`; `menu-adoption/catalog.ts:56-238`; `hooks/use-shortcuts.ts:46-48,197-235` | P2 |
| U-C2 | Shift+Delete double handler: toolbar deletes the selection ignoring `shiftKey`, while the ripple listener opens ripple preview. The "ownership" helper only arbitrates marker vs ripple and ignores the toolbar. | `editing-toolbar.tsx:361-364`; `timeline/timeline-ripple-actions.ts:69-101`; `timeline-delete-ownership.ts:29-44` | P2 |
| U-C3 | Ctrl+S bound to the disabled VCS client; `preventDefault()` suppresses any fallback save, no notice. File ▸ Save is a different action. | `navbar.tsx:110-141,191-217`; `native-vcs-client.ts:29,37,259-272` | P2 |
| U-C4 | Caption words "regroup" dispatches `LAYER_DELETE`/`ADD_ITEMS` to an event bus with zero subscribers; UI updates, project does not. | `control-item/common/caption-words.tsx:399-415`; `utils/events.ts:7-32` | P2 (P3 effective: the panel is unreachable) |
| U-C5 | Caption semantic score is a constant 1.0; with weight 0.6 the dual score can never fall below the 0.6 fallback threshold, so acceptance rests on `quality_validate` alone. | `octavius-captions/src/scoring/dual.rs:19-31`; `pipeline-config.json:15-16,34` | P2 |
| U-C6 | Caption accuracy unmeasured (D-43): real-audio eval is `#[ignore]`, reference-only, no WAV/model committed. | `octavius-captions/tests/eval_real_audio.rs:62-87` | P1 (verification) |
| U-C7 | Caption progress listener leak: unlisten only on success; early returns/catch leave a callback per generation. | `timeline/header.tsx:251-264,368,423,435-443` | P2 |
| U-C8 | Hardcoded Google Fonts URL despite a bundled Inter-Bold; stored as `fontUrl` and re-fetched on selection; failure swallowed. | `timeline/header.tsx:286-292`; `text-properties-panel.tsx:40-46`; `data/fonts/bundled.ts:39-43` | P2 (offline/privacy) |
| U-C9 | Caption cancellation only between chunks; ffmpeg child runs `.status()` with no job-object assignment and no cancellation. | `octavius-captions/src/pipeline.rs:85-88,186-191`; `commands/captions.rs:251-263` | P2 |
| U-C10 | Whole audio held in RAM plus per-chunk copies (≈3.8 MB/min retained + second copy; 2 h ≈ 0.5 GB before model). | `octavius-captions/src/audio.rs:39-89`; `pipeline.rs:67-85` | P2 |
| U-C11 | VCS/recovery product surfaces dead (both switches off). | `navbar.tsx:405-465`; `recovery-dialog.tsx:31-65`; `native-vcs-client.ts:472-475` | P2 |
| U-C12 | LLM caption refinement is `IdentityRefiner` (never changes text); `backend-llama` feature is empty. | `octavius-captions/src/inference/mod.rs:159`; `Cargo.toml` | P3 |

## New discoveries
| ID | Finding | Location | Sev |
|---|---|---|---|
| U-N1 | **`/export` workspace is disconnected from the project:** full navigation to `/export` starts an empty `engineStore`; source metadata shows "—" and `rangeOutMs` becomes 0 → zero-length export window. Rust still holds the real project, so the UI's facts are empty even if preview paints. | `src/app/export/page.tsx:19-36`; `use-export-workspace.ts:87-90`; `export-client.ts:149-164`; `commands/export.rs:644-647` | P1 if run |
| U-N2 | Entire menu-item + control-item subtree unreachable: `activeMenuItem`/`floatingControl` are never set and `ControlItem` is never mounted. AI Voice/SFX/VoiceOver/Uploads/browsers/BasicCaption/CaptionWords are dead in this build. | `menu-item/menu-item.tsx:14-56`; `control-item/control-item.tsx:47-64`; `use-layout-store.ts:19-21` | P2 |
| U-N3 | Marker navigation dispatches `SET_PLAYHEAD` only, bypassing the mandatory native seek pathway (transport/audio not seeked). | `panels/timeline-markers.tsx:546-563`; rule in `player/native-seek.ts:1-33` | P2 |
| U-N4 | `add_caption` AI tool reports success without native confirmation (ignores dispatch result). | `ai/tools/caption-tools.ts:85-88` | P2 |
| U-N5 | ≥5 caption-creation paths with divergent clip shapes; replacement keyed by file name can delete another clip's captions or duplicate. | `timeline/header.tsx:277-361`; `ai/utils/transcribe.ts:105-218`; `media-toolbar.tsx:196-241`; `caption-clip-factory.ts:44-89` | P2 |
| U-N6 | Module-global `lastGenerateJobId` shared between header and AI transcription; Cancel can cancel the wrong job. | `bridge/native-captions-client.ts:84-95,139-155`; `timeline/header.tsx:901` | P2 |
| U-N7 | "Snap enabled by default" preference is never read; snapping starts hardcoded true. | `settings/app-preferences.ts:162-164`; `menu-adoption/timeline-snap.ts:7` | P3 |
| U-N8 | Window-level Ctrl+Shift+C/V effect-clipboard handler has no text/dialog guard; hijacks copy/paste in inputs. | `panels/effect-controls/sections/applied-effects-section.tsx:147-161` | P3 |
| U-N9 | Bare-key tool shortcuts lack dialog/overlay/repeat guards; can change tools, add text or delete clips behind modals. | `editing-toolbar.tsx:312-366` | P2 |
| U-N10 | `audioMeters` panel key fully plumbed but no component renders it. | `panel-visibility-context.tsx:13,27,42`; `genie-panel.tsx:56` | P3 |
| U-N11 | Workspace save/load/delete handlers exist but no producer generates their ids; no Workspace submenu. | `useMenuAdoptions.tsx:327-360`; `workspace-storage.ts:36-61` | P3 |
| U-N12 | `octavius_compute_scopes` registered, never called (TS computes scopes locally). | `apps/desktop/src-tauri/src/app.rs:183` | P3 |
| U-N13 | Legacy Captions panel dead; its Generate always throws "legacy Python backend retired". | `menu-item/captions.tsx:361-371` | P3 |
| U-N14 | VCS state polled every 5 s even while disabled (would write a recovery snapshot every 5 s if enabled). | `navbar.tsx:90-107` | P3 |
| U-N15 | Test theatre: caption cancellation test loops chunks and breaks; it never invokes cancellation. | `octavius-captions/src/audio.rs:186-194` | P3 |
| U-N16 | Marker menu disabled state reads a non-reactive window global. | `menu-bar.tsx:995-996` | P3 |
| U-N17 | Ctrl+S fires inside inputs/dialogs (no text-target guard). | `navbar.tsx:110-139` | P3 |
| U-N18 | Playback quality written to two stores; the app-preferences copy is never read. | `settings/app-preferences.ts:138-148` | P3 |

## Verdict
The prior audit's headline UI claims reproduce in source. The material corrections are reachability (the control/menu-item family is dead code, downgrading several "broken panel" findings) and two new wiring defects on reachable surfaces: `/export` losing project context (U-N1) and marker navigation bypassing native seek (U-N3).
