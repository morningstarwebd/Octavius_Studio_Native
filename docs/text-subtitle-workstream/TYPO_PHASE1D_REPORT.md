# Typography Rework — Phase 1D Runtime Recovery and Desktop Capture

## Scope

1. Phase 1D changes no typography or rendering code.
2. Phase 1D repairs only local launch provisioning.
3. Phase 1D preserves all Phase 0 through 1C evidence.
4. Production adoption stays unapproved after this report.

## Missing DLL identification

1. Dumpbin lists 44 imported DLLs for the shell executable.
2. GStreamer and GLib family imports dominate the tail.
3. Vendored runtime binaries sit in gstreamer-runtime/bin.
4. WebView2Loader copy alone leaves the launch broken.
5. PATH prefix with the vendored bin fixes the launch.
6. Exit code -1073741515 clears after the PATH repair.
7. Startup probes reach setup-exit stage cleanly.

## Desktop capture results

1. CDP attaches to the WebView2 page target successfully.
2. The seeded monster project loads inside the desktop app.
3. Preview buffering completes before capture starts.
4. The monitor canvas reports a 2400 by 1350 backing store.
5. The 1080p monitor capture saves at backing resolution.
6. The 4K viewport capture saves at backing resolution.
7. Desktop preview pixels now exist as evidence.

## Parity comparison result

1. Editor frames show the red matte covering the canvas.
2. Export frames show the snapshot blue background instead.
3. Text placement scale differs between the two scenes.
4. Pixel RMS measures 164.08 against legacy export.
5. Pixel RMS measures 164.10 against Skia export.
6. Best integer shift stays zero in both comparisons.
7. Background divergence dominates the full-frame RMS.
8. The constructed comparison cannot judge glyph parity.

## Evidence

1. Frames live in `evidence/typo-phase1d/`.
2. Capture harnesses live in `tools/typography-bench/capture_tauri.mjs`.
3. Phase 1C browser evidence stays unchanged.

## Verdicts per exit criterion

1. Runtime provisioning diagnosis: PASS.
2. Desktop launch recovery: PASS.
3. Desktop preview capture: PASS.
4. DOM versus Skia parity: BLOCKED by scene divergence.
5. Production adoption stays unapproved.
