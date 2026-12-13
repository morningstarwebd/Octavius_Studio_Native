# Phase 2B — DEF-UAT-02 Color Matte repair

Date: 2026-12-12. Starting commit: `a7fca5f9d3ec3d84683d968ba438b703b3bc5e23` (dedicated Phase 2A commit). Scope: Color Matte only; Adjustment Layer remains inconclusive and unchanged.

## Cause and correction

The project panel's drag payload carries the selected `color`, but `prepareMediaDrop` built a new `UploadedFile` without it. `placeMediaDrop` then created a clip whose `details.color` was missing; native snapshot parsing found no color and the render graph used its black fallback.

`timeline-media-drop.ts` now copies a valid `#RRGGBB` or `#RRGGBBAA` color from the drag payload (including nested `details.color`) into the prepared upload. A matte without a valid color is rejected with a drop error. The Color Matte picker disables Create while its editable hex field is incomplete. No export, renderer, Adjustment Layer, or cache implementation was changed.

## Files changed

- `apps/editor-ui/src/features/editor/timeline/timeline-media-drop.ts` — preserve and validate matte color at the loss boundary.
- `apps/editor-ui/src/features/editor/panels/project-panel.tsx` — guard the picker Create action for incomplete hex input.
- `apps/editor-ui/tests/color-matte-drop.test.ts` — drag preparation, canonical clip, local save/reload, export snapshot, nested color, and invalid color tests.
- `rust/export/crates/snapshot/src/project_state.rs` — snapshot color parsing regression.
- `rust/export/crates/render-graph/tests/builder_roundtrip/clips_and_grading.rs` — assert the selected blue reaches the solid-color node.
- `rust/export/tests/tests/end_to_end_test.rs` — serialized/reopened snapshot renders the selected blue into actual CPU RGBA pixels.

## Verification

- `node --import tsx --test tests/color-matte-drop.test.ts`: 2 passed. The selected color reaches the frontend export snapshot after a save/reload round trip.
- `cargo test -p ner-snapshot colormatte_hex_color_reaches_export_project_state -- --nocapture`: 1 passed.
- `cargo test -p ner-render-graph test_builder_colormatte_clip -- --nocapture`: 1 passed.
- `cargo test -p integration-tests --test end_to_end_test color_matte_selected_blue_survives_snapshot_reload_and_renders_pixels -- --nocapture`: 1 passed; every output pixel matched `#3B82F6` within one channel value.
- `pnpm typecheck` in `apps/editor-ui`: passed.
- `pnpm build` in `apps/editor-ui`: passed. Next.js repeated the existing file-tracing warning for `next.config.ts` / `api/caption-backend`.

## Remaining limits

These checks cover the source path and native renderer in isolation. They do not constitute a desktop UI drag, file export, close, and reopen run of a rebuilt app. That runtime check still needs a proven isolated Windows app profile and cache. Existing saved matte clips that already lack `details.color` cannot recover the user's selected color from those files; this repair prevents new field loss. Adjustment Layer export behavior remains a separate, inconclusive finding.

The exact Color Matte changes were transferred to an isolated worktree at the Phase 2A commit. A separate workspace operation changed and moved many unrelated files in the original checkout, including other hunks in `project-panel.tsx` and a render-graph test fixture. Those edits remain untouched in that checkout. The original UAT project, shared preview cache, and installed app were not used for testing.
No Phase 2B commit was created. A separate workspace operation changed and moved many unrelated files during this repair, including other hunks in `project-panel.tsx` and a render-graph test fixture. Those edits were preserved and were not staged. The original UAT project, shared preview cache, and installed app were not used for testing.
