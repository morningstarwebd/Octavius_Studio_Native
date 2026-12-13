# DEF-UAT-03 — Project-name persistence

Evidence basis: UAT-001 reports and preserved project under C:\Users\jishu\Documents\Octavius_Independent_UAT_001; read-only source inspection at c09a460 and pre-install candidate 010c450. The installed executable predates later source changes. No live interaction was performed because editing/export/baking would alter the preserved project or cache.

## 1. Original defect ID

DEF-UAT-03

## 2. Original observed behaviour

New Project and Project Settings names reverted; saved JSON kept `Untitled Project`.

## 3. Reproduction procedure

Enter custom name in New Project; save/reopen. Repeat name change via Project Settings and save/reopen.

## 4. Reproduction result

Historical 3/3 observations. Read-only saved project has `name: Untitled Project`; deterministic source trace confirms name callbacks never reach project reducer.

## 5. Relevant source files and exact function names

`menu-adoption/dialogs.tsx` `NewProjectDialog`, `ProjectSettingsDialog`; `menu-adoption/adoption-dialogs.tsx` `AdoptionDialogs`; `navbar.tsx` `Navbar`; `editor.tsx` `Editor`; `engine/commands/part_02.ts` `setProjectName`; `engine/engine-core/reducer.ts` `SET_PROJECT_NAME`.

## 6. Execution flow

Dialog draft → `onProjectNameChange` → Navbar `setProjectName` prop → `editor.tsx` supplies `() => {}`. Canvas/FPS separately dispatch; no `SET_PROJECT_NAME` enters authoritative store; save serializes default project name.

## 7. Authoritative state owner

Editor engine project `name`, mirrored to native persistence, is authoritative.

## 8. Technical evidence

`editor.tsx:356` hardcodes `projectName: "Untitled video", setProjectName: () => {}`; `adoption-dialogs.tsx:60,74` call that callback; reducer has working `SET_PROJECT_NAME` but no command is dispatched on this route; saved JSON confirms default.

## 9. Exact root cause

CONFIRMED: New/Settings dialog route sends project name into a no-op prop instead of `SET_PROJECT_NAME`.

## 10. Why the root cause produces the observed symptom

Only local draft changes; authoritative project state stays at the factory default and persistence faithfully saves it.

## 11. Proposed minimal correction

Connect dialog name acceptance to one validated `setProjectName` dispatch and derive Navbar display from project state.

## 12. Potential side effects and dependent modules

Project creation, rename, title display, native mirroring, Save As/reopen, old projects.

## 13. Required regression tests

Create/name/save/reopen/rename/save/reopen; assert frontend and native project names agree; empty-name validation.

## 14. Remaining uncertainties

Whether a separate newer Settings dialog is reachable in the installed UI; native mirror behavior after corrected dispatch.
