# Typography Rework — Phase 1C DOM Preview Parity

## Scope

1. Phase 1C changes no production code.
2. Phase 1C keeps the Skia branch opt-in.
3. Phase 1C preserves all Phase 0 through 1B evidence.
4. No Playwright drives any capture in this phase.

## Capture pipeline: proven

1. The harness serves the preserved production build locally.
2. Chrome headless exposes CDP through a local port.
3. Page screenshots succeed at 1920 by 1080.
4. localStorage seeding loads the monster fixture state.
5. The editor shows the seeded project name after reload.
6. Selected clip values match the monster transform exactly.
7. Scale 110, rotation 12, and opacity 92 all read back.

## Browser preview: structurally unavailable

1. The browser build monitor shows a placeholder message.
2. The placeholder text reads Preview is available in the desktop app.
3. No preview pixels render in the browser build at any size.
4. Browser captures therefore cannot satisfy parity evidence.

## Desktop shell: launch blocked

1. The prebuilt shell exits immediately on launch.
2. Exit code reads -1073741515 STATUS_DLL_NOT_FOUND.
3. No CDP port opens during the launch attempts.
4. No window title appears during the launch attempts.
5. Rebuild provisioning belongs to a separate task.

## Skia export side: carried forward

1. Phase 1B Skia frames exist at 256px and 1080p.
2. Phase 1B legacy frames exist at the same sizes.
3. No new export frames enter Phase 1C evidence.
4. DOM comparison waits for desktop preview pixels.

## Evidence

1. Frames live in `evidence/typo-phase1c/`.
2. Capture harnesses live in `tools/typography-bench/capture.mjs`.
3. The desktop variant lives in `capture_tauri.mjs`.

## Verdicts per exit criterion

1. Browser DOM preview parity: FAIL by structural placeholder.
2. Desktop preview capture: BLOCKED by shell launch failure.
3. Seeded state fidelity: PASS by transform readback.
4. Skia export parity: BLOCKED behind desktop captures.
5. Legacy painter stays default until parity passes.
