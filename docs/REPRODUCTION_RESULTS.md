# Reproduction results

## Evidence and method

Read all 12 UAT Markdown reports and inspected the preserved project, evidence inventory, source and cache index read-only. Original installed-app runs are historical UAT evidence; **no new interactive reproduction was performed** in this phase. The installed app uses the shared project/cache, and repeating edits, exports or bakes there would change the preserved state, contrary to the Phase 1 restriction. The WER reports cite crash events, but the supplied `Logs` directory has no fault dump or stack. Read-only source checks are labelled as such.

| Item | Historical result | This investigation's independent result | Missing discriminator |
|---|---|---|---|
| Long-media crash | 2/2 APPCRASH ~10 s after drop | Post-placement async audio path traced; no fault identified | WER dump/stack, IPC/extraction chronology |
| Color Matte | #3B82F6 segment pure black | Saved `colormatte` clip lacks `details.color`; drop conversion omits upload color | Native pixel fallback and preview comparison |
| Adjustment Layer | Standalone segment black | Saved adjustment clip has zero effects and no underlying footage in that segment | Over-footage test and expected standalone contract |
| FPS | Saved 25, output 30/1 | Candidate frontend/native paths traced; export code changed after installed build | Installed build revision and IPC args |
| Cache | 641 ready; no new segments after edits; access times unchanged | `note_access` is in-memory; unchanged index alone cannot disprove consumption | Hit/miss, key and checkpoint trace |
| Project name | 3/3 loss; saved Untitled Project | No-op name callback in active dialog route; saved JSON confirms | Runtime recheck after Phase 2 |
| Width/Height/FPS controls | Inputs/chevrons inconsistent | Multiple dialog implementations and clamp paths found | DOM events, active route, command responses |
| Ctrl+Z | Keyboard failed; toolbar passed | Shortcut registration and history path exist | Key target/combo and native result |
| In/Out | Full 40,077-frame export | Preserved saved marks are null; snapshot defaults to full range | Marks at submission and IPC range |
| Buffering overlay | Repeated persistent/overlap screenshots | `waiting` banner derives from presented-frame age | Frame/status/DOM synchronized trace |
| Drop position | 3 append observations | Gap-fit resolver appends on occupied drop span | Drop coordinates, track occupancy, product contract |

## Read-only checks

- `UAT001_Baseline.octavius`: name `Untitled Project`; root sequence `fps=25`; saved `ui.markIn/ui.markOut=null`; Color Matte clip has no `details.color`.
- `08_EXPORT_AND_MEDIA_VALIDATION.md`: 30/1 fps, 1335.9 s, 40,077 frames, black samples at 1327 s and 1332 s.
- `12_PREBAKE_VERIFICATION.md`: generation/commit and restart durability supported; cache consumption not demonstrated.
- Source at pre-build candidate and current revision: no-op name prop, matte color omitted by `prepareMediaDrop`, gap-fit append branch.
- `git diff --name-only` and staged diff were empty before report creation; pre-existing untracked directories were not modified.

No destructive or baseline-changing test was run. A future isolated test must use a separate project and cache root, and first establish exact installed-binary provenance.
