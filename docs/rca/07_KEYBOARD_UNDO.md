# DEF-UAT-05 — Keyboard Ctrl+Z undo

Evidence basis: UAT-001 reports and preserved project under C:\Users\jishu\Documents\Octavius_Independent_UAT_001; read-only source inspection at c09a460 and pre-install candidate 010c450. The installed executable predates later source changes. No live interaction was performed because editing/export/baking would alter the preserved project or cache.

## 1. Original defect ID

DEF-UAT-05

## 2. Original observed behaviour

Toolbar Undo/Redo restored and removed a deleted clip; Ctrl+Z did not restore it with timeline focus.

## 3. Reproduction procedure

Delete selected clip, undo and redo by toolbar, then Ctrl+Z after verifying timeline/editor focus and target element.

## 4. Reproduction result

Historical B76–B79 only; no current keyboard event trace.

## 5. Relevant source files and exact function names

`editor.tsx` `useShortcut("mod+z")`; `hooks/use-shortcuts.ts` `attachGlobalListener`, `useShortcut`; `bridge/native-history-actions.ts` `performUndo`; `bridge/native-history-client.ts` `undo`; `engine/engine-core/store.ts` `undo`.

## 6. Execution flow

Window keydown capture → normalized combo/registry → text-target/focus guard → `performUndo` → native history or local store → state projection.

## 7. Authoritative state owner

Authoritative undo history is native when shell connected, local engine fallback otherwise.

## 8. Technical evidence

Source registers Ctrl+Z and uses the same `performUndo` function as toolbar. Historical toolbar path succeeds. No keydown target, normalized combo, listener state or native undo result was captured.

## 9. Exact root cause

INCONCLUSIVE. The registration exists; failure can arise in focus guard, shortcut registry, event delivery, or command/history boundary.

## 10. Why the root cause produces the observed symptom

If keydown is not claimed or history command is declined, clip remains deleted exactly as observed.

## 11. Proposed minimal correction

Capture event target/combo and native result in a controlled run; fix the identified gate without adding another history.

## 12. Potential side effects and dependent modules

Text field undo, keyboard mapping, native history, redo, focus ownership.

## 13. Required regression tests

Keyboard vs toolbar for delete/split/move/trim with timeline focus, text input isolation, redo invalidation.

## 14. Remaining uncertainties

Actual focus target at B79; whether `performUndo` ran; native history response.
