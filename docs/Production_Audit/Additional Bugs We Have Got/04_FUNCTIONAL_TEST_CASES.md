# Functional Test Cases — Summary (full evidence in ..\Evidence\B*)

| Area | Case | Result | Evidence |
|---|---|---|---|
| Project | New project (name+preset) | PARTIAL — created, but name not stored (DEF-UAT-03) | B01/B02, saved JSON |
| Project | Settings name edit + OK + reopen | FAIL — reverts to "Untitled video" | A11/A14 |
| Project | Scratch Disks / Ingest tabs | PASS tabs open | A12/A13 |
| Project | Sequence Settings menu | PASS opens Project Settings | B15 |
| Project | FPS 30→25 via chevron | PASS applied; timeline intact | B09 |
| Project | Width/Height change | INCONCLUSIVE — inputs inert | B07–B10 |
| Media | Import via native dialog (41 MB, 454 MB) | PASS listed ≤15 s after correct dialog focus; earlier attempts failed on automation focus | B72/B73 |
| Media | List/Grid views, sort menu | PASS both views work; sort menu discovered | B24/B29/B30 |
| Media | "+" add button | NOT TESTED (buttons present in list/grid) | B24/B30 |
| Media | Create Folder/Adjustment/Color Matte | PASS assets created (ADJUSTMENT LAYERS (1), COLOR MATTES (1)) | B26–B29/B40 |
| Source | Load via drag, play to end | PASS (Frame 0/19890 → end; Insert/Overwrite present) | A21 |
| Source | Insert/Overwrite placement | INCONCLUSIVE (not completed with valid destination) | — |
| Program | Play/pause/seek | PASS (realtime advance; seeks land; pause holds; gap renders black correctly) | B87, B18 |
| Program | Overlays | FAIL/P3 — "Buffering preview…" persistent/overlapping | B12+ |
| Timeline | Context-add placement | PASS (native timeline + Program frame) | B05 |
| Timeline | Drag-drop long media | FAIL — crash ×2 (DEF-UAT-01) | B16/B22, WER |
| Timeline | Drag-drop adjustment/matte | PASS appends at end (+5 s each) | B41/B42 |
| Timeline | Split at playhead | PASS ((1)/(2) segments) | B54 |
| Timeline | Delete / toolbar Undo / Redo | PASS/PASS/PASS | B76/B77/B78 |
| Timeline | Keyboard Ctrl+Z undo | FAIL (DEF-UAT-05) | B79 |
| Timeline | Duplicate (menu) | PASS (copies stack V3/V4 overlapping) | B86 |
| Timeline | Duplicate (Ctrl+Shift+/) | INCONCLUSIVE (no effect observed) | B85 |
| Timeline | Edge trim (prior PRG-05 follow-up) | INCONCLUSIVE (3 drags, no boundary change) | PRG-05 trim report |
| Timeline | Move clip | NOT TESTED conclusively (clicks seek; drag-move not isolated) | — |
| Inspector | Levels effect apply + params | PASS | B53 |
| Inspector | Opacity/Position sliders | PARTIAL (pointer drags unreliable; values changed via drags in some cases) | B60–B67 |
| Keyframes | Add keyframe (diamond), 2nd keyframe, Curve | PASS (linear ramp 0→1.0, interpolated 1447px) | B66/B67 |
| Transitions | Cross Dissolve click/drag | INCONCLUSIVE (preset selects; no instance verified) | B57/B58 |
| Text | Caption create + custom text | PASS (renders "Caption"; edited to "UAT CAPTION TEST") | B68–B70 |
| Export | Full-timeline export + ffprobe + frames | PASS with defects (matte/adjustment black; in/out ignored) | B44–B50 |
