# Phase 2A — DEF-UAT-03 Project Name Repair

Date: 2026-12-12. Baseline: `chore/batch-457-commits` at `c09a46015e17e8a53a7efb339ca8c28a63762b44`.

## Root cause

`EditorShell` supplied `setProjectName: () => {}` to `Navbar`. New Project and Project Settings called that callback after accepting a name, so the existing `SET_PROJECT_NAME` command never reached the editor reducer or native store. The project retained its default name, `Untitled Project`, when saved.

## Files changed and implementation

- `apps/editor-ui/src/features/editor/editor.tsx`: reads `state.name` through `useEngineSelector` and routes accepted dialog names through the editor dispatch hook.
- `apps/editor-ui/src/features/editor/project-name-action.ts`: trims a name, rejects blank input, and sends the existing `SET_PROJECT_NAME` command. No new name store is introduced.
- `apps/editor-ui/src/features/editor/navbar.tsx` and `project-name-label.tsx`: display the canonical project name under the app name; remove unused local title state and its debounced callback, which could become stale.
- `apps/editor-ui/src/features/editor/menu-adoption/dialogs.tsx`: disable acceptance of whitespace-only names and pass trimmed names for New Project and Project Settings.
- `apps/editor-ui/tests/project-name-repair.test.ts`: focused frontend, state, and persistence tests.
- `apps/desktop/src-tauri/src/tests/project_io_capability_tests.rs`: temporary-file native Save As, load, rename, repeat-save, and reload regression test. This changes test code only.

## State ownership and execution

The active dialog accepts a name, `AdoptionDialogs` calls `onProjectNameChange`, `Navbar` forwards it, and `EditorShell` dispatches `SET_PROJECT_NAME`. The TypeScript store updates synchronously for display and autosave. The native dispatch facade mirrors the command into Rust; Rust owns in-process native project mutations and is the source for Save As. `editor-storage.ts` identifies localStorage (`acs_project_v1`) as the cross-launch session authority. Loading a saved project file replaces native project state and hydrates the UI.

New Project still issues `CLEAR_ALL`, canvas, and FPS commands before the name command. The dispatcher orders native commands before persistence operations. Project Settings keeps its existing canvas and FPS updates and then applies the name. Default-name projects remain valid without migration.

## Diff review

Reviewed the active dialog callbacks, `useEngineDispatch`, the local/native dispatch facade, the native command scope, and the command mailbox. The name is read from `state.name`; there is no second Navbar copy. `SET_PROJECT_NAME` is a native-routable normal command. New Project's clear, canvas, FPS, and name commands are queued in that order, and a later native Save As uses the same mailbox. The native file regression test exercises persistence but does not replace the pending desktop UI close/relaunch check.

## Verification

- `node --import tsx --test tests/project-name-repair.test.ts` from `apps/editor-ui`: **4 passed**. Covers accepted and blank names, local reducer, one correctly named native command, new project and rename autosave/reload, and canonical name rendering.
- `pnpm typecheck` from `apps/editor-ui`: **passed**.
- `pnpm build` from `apps/editor-ui`: **passed**. Next.js emitted a file-tracing warning from `next.config.ts` / `api/caption-backend`, unrelated to this repair.
- `git diff --check`: **passed**.
- `cargo test --lib project_name_survives_save_as_load_rename_and_repeat_save -- --nocapture` compiled, but its runner initially exited with `STATUS_DLL_NOT_FOUND` because the GStreamer SDK `bin` directory was absent from `PATH`.
- Running the compiled test executable with the GStreamer SDK `bin` directory prepended to `PATH`: **1 passed**. It exercised Save As, load, rename, repeat-save, and load with a temporary project file. The initial Cargo invocation used the repository's discovered `LIBCLANG_PATH`; without that setting, `whisper-rs-sys` could not build.

The preserved UAT project and shared preview cache index retain their baseline SHA-256 hashes, respectively `8814C4F039061EC6ED968C706035AE49AFB2DCBC35615AA6A0264B738FDD0CA5` and `5551C9F6C2A7F5459CEABBEBFC957A292CB96977E1F53B285F03331D829DFBC0`.

## Runtime verification limit

A rebuilt desktop application was **not launched**. The native app writes under Tauri's Windows app-data path, which resolves through Windows known-folder APIs; overriding `APPDATA` and `LOCALAPPDATA` alone does not prove isolation of that path. Launching under the existing Windows user could alter the preserved application profile. The separate native handler test uses a temporary project file to check Save As and reopen behavior without that risk. A visible UI close/relaunch/reopen trace against a separately isolated Windows profile is still required before declaring installed-application verification complete.

No original UAT project, original preview cache, installed application, or unrelated untracked work was modified. No Color Matte work was started in this phase.
