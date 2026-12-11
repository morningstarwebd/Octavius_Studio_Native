# Historical Defect Reverification (HYP-001…008)

| HYP | Historical claim | Independent result | Classification |
|---|---|---|---|
| HYP-001 (DEF-001 sync) | Placed clip visible in UI but native timeline missing; playback dead | Context-add created native timeline with Program frame + realtime playback (B05). Drag-drop placement works for clip663 but **crashes** for vd6s/ai long media. Sync failure not reproduced for context-add path. | PARTIAL — method-dependent; crash = DEF-UAT-01 |
| HYP-002 (DEF-002 export hang) | Export stuck at 0% | Full export completed (40,077 frames) on a verified timeline; DEF-002 was downstream of unsynced state as reviewer suspected. Export defects remain (in/out ignored, black segments). | PASS with defects (DEF-UAT-02/07) |
| HYP-003 (DEF-003 name) | Name not persisted | Reproduced at 3 levels: dialog edit reverts; saved file stores "Untitled Project" despite New-dialog name. Split confirmed: creation-name and edit-name both fail. | FAIL (DEF-UAT-03, P2) |
| HYP-004 (DEF-004 "+" button) | Plus removes asset | Buttons present (list "+" and grid "+ Add"); click test not completed this campaign. | NOT TESTED — remains suspected |
| HYP-005 (DEF-005 Insert/Overwrite) | Buttons disabled | Buttons present/enabled-state depends on Source load; placement via Insert/Overwrite not completed. Precondition (valid sequence) now satisfiable via context-add timeline. | INCONCLUSIVE |
| HYP-006 (DEF-006 undo) | Toolbar Undo broken; Ctrl+Z odd | Toolbar Undo **works** (restored deleted clip with keyframes/effect intact); Redo works; **keyboard Ctrl+Z does not** undo deletion with timeline focus. Search-focus explanation not needed for toolbar result. | SPLIT: toolbar PASS / keyboard FAIL (DEF-UAT-05) |
| HYP-007 (DEF-007 duration + Seq Settings) | Stale duration; settings won't open | Stale duration reproduced (empty project showed 22:07:15 / 11:37 totals). Sequence Settings **does** open (Project Settings dialog). FPS-only change does NOT erase timeline (B09). | SPLIT: stale-duration PASS-as-defect (P3, folded into DEF-UAT-03 family) / dialog PASS |
| HYP-008 (DEF-008 overlay) | Overlapping Program messages | Reproduced: "Buffering preview…" persists and overlaps during buffering/startup. | FAIL (DEF-UAT-08, P3) |
