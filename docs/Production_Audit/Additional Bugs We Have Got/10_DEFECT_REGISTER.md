# Defect Register — OCTAVIUS-IND-UAT-001

| ID | Title | Sev | Repro | Evidence |
|---|---|---|---|---|
| DEF-UAT-01 | Crash (APPCRASH 0xe0000008) ~10 s after drag-drop of long real-audio video (vd6s AV1 662 s; ai.mp4 H264 762 s); placement lost, audio never extracted | P1 | 2/2 drag-drops | WER events 01:08:42 & 02:08:43 IST; B16 (post-drop total updated), B22 (A1 black), crash2-relaunch (placement lost) |
| DEF-UAT-02 | Color Matte and Adjustment Layer segments export pure black (matte #3B82F6 → RGB 0,0,0) | P1 | 1/1 export (frames sampled at both segments) | B50-frame-1327.png, B50-frame-1332.png (avg RGB 0,0,0); vd6s frame at 840 s renders correctly |
| DEF-UAT-03 | Project name never persists (New dialog name, Settings edit; saved file name = "Untitled Project") | P2 | 3/3 observations | A11/A14 dialogs; UAT001_Baseline.octavius JSON `"name": "Untitled Project"` |
| DEF-UAT-04 | Width/Height spinners inert (typing, arrows, chevrons); FPS increment chevron inert (decrement works 30→25) | P2 | Multiple calibrated attempts | B07–B10; UIA values read back unchanged |
| DEF-UAT-05 | Keyboard Ctrl+Z does not undo timeline clip deletion (toolbar Undo/Redo work) | P2 | 1/1 controlled (timeline focus) | B76 delete, B77 toolbar undo ✓, B78 redo ✓, B79 Ctrl+Z ✗ |
| DEF-UAT-06 | Pre-bake: explicit Render Previews no-ops after timeline edits (split/Levels/duplicates/caption); no new cache segments; consumption unproven (0 index access updates in all sessions) | P2 | Bake attempts ×3 | Former PRG-06 session + B88/B89 polls (count frozen 641) |
| DEF-UAT-07 | Export ignores In/Out points (always full timeline; popover exposes only format+Export) | P3 | 1/1 (40,077-frame full export despite 0–60 s range set) | B44–B49 |
| DEF-UAT-08 | Program Monitor status overlays overlap/persist ("Buffering preview…" long-lived, double height during buffering) | P3 | Repeated | B12/B18/B23 screenshots |
| DEF-UAT-09 | Drag-drop placement appends at track end regardless of drop position | P3 (verify intent) | 3/3 drops (vd6s, Adjustment, Matte) | B16/B41/B42 totals |

## Cleared / contradicted historical claims
- **Sequence-change erases timeline (FPS)**: NOT reproduced — FPS 30→25 kept all clips, total unchanged (B09). Dimension-change erasure unverified because Width/Height inputs are inert (DEF-UAT-04).
- **Slow import**: NOT reproduced as processing slowness — 454 MB listed ≤15 s, file copy ~2 s (B73). Earlier failures traced to native-dialog focus automation misses.
- **Toolbar Undo broken**: contradicted — toolbar Undo/Redo work (DEF-UAT-05 is keyboard-only).
- **Scratch Disks tab broken**: contradicted — tab opens with explanatory text (A12).
- **Sequence Settings broken**: contradicted — opens Project Settings dialog (B15).
