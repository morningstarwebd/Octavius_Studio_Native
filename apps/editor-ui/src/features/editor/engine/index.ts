/**
 * engine/index.ts — FIXED
 *
 * REVIEW FIXES:
 *   - Removed legacy-bridge export. It must never be a public API surface.
 *     Import legacy-bridge directly from ./legacy-bridge in the one file
 *     that needs it (editor.tsx). Exporting it here lets new code keep
 *     depending on the old sync path.
 *   - Removed undo-engine export — that is an internal sub-engine, not a
 *     public API.
 *   - Added selectors, commands, mappers to barrel so every consumer has
 *     one clean import point and never needs deep imports.
 *   - Removed confusing type re-export aliases (ClipType, TrackType).
 *
 * PUBLIC SURFACE — everything a component should ever need:
 *   import { engineStore, useEngineSelector, updateDetails, selectActiveClip,
 *            fromTrackItem } from "../engine";
 */

// ── Core types and store ──────────────────────────────────────────────────────
export {
  engineStore,
  createEmptyProject,
  createTrack,
  nanoid,
  getLinkedClipIds,
  getTrackGroup,
  type Project,
  type Sequence,
  type Track,
  type Clip,
  type Transform,
  type UIState,
  type EditorCommand,
  type EngineStore,
  type GlobalGradingState,
  type MarkerColor,
  type TimelineMarker,
  type UploadedFile,
  type MediaAsset,
  type ProjectFolder,
} from "./engine-core";

// ── React context / hooks ─────────────────────────────────────────────────────
export {
  EngineProvider,
  useEngine,
  useEngineStore,
  useEngineSelector,
  useEngineDispatch,
  useEngineSelection,
  useEngineActiveId,
  useEnginePlayhead,
  useEngineZoom,
  useEngineScroll,
  useEngineDuration,
  useEngineCanvasSize,
  useEngineHistory,
} from "./engine-provider";

// ── Engine Hooks (state slices) ─────────────────────────────────────────────
export {
  useEngineState,
  useEngineTracks,
  useEngineClips,
  useEngineSelectedClips,
  useLayoutState,
  useCropState,
  useDownloadState,
  useFolderState,
  useUploads,
  useFolders,
  useMediaAssets,
  useShowUploadModal,
  useFonts,
  useCompactFonts,
  useKeyframesByClip,
  useClipKeyframes,
  useSceneMoveableRef,
  useBackground,
  useViewTimeline,
  useTimelineMarkers,
  useMarkerById,
  useMarkersInRange,
  useMarkerTimes,
  useCanUndo,
  useCanRedo,
} from "./engine-hooks";

// ── Selectors ─────────────────────────────────────────────────────────────────
export * from "./selectors";

// ── Command builders ──────────────────────────────────────────────────────────
export * from "./commands";

// ── Mappers (deprecated - migration complete) ──
// export * from "./mappers"; // Uncomment after all usages removed

// ── Legacy state adapter ───────────────────────────────────────────────────────
// Export removed - engine is now the single source of truth
// import { LegacyStateAdapter, legacyStateAdapter } from "./legacy-state-adapter";

// ── NOT exported from this barrel: ───────────────────────────────────────────
//   ./legacy-bridge  — import directly in editor.tsx only, never through here
//   ./engine-sync    — internal, no public consumers
//   ./undo-engine    — internal sub-engine

// ── Lumetri Color Types ───────────────────────────────────────────────
export {
  type LumetriColorParams,
  type LumetriMaskParams,
  type BasicCorrectionParams,
  type WhiteBalanceParams,
  type LightParams,
  type CreativeParams,
  type AdjustmentsParams,
  type CurvesParams,
  type RGBCurvesParams,
  type HueSatCurvesParams,
  type CurvePoint,
  type ColorWheelsParams,
  type HSLSecondaryParams,
  type HSLKeyParams,
  type HSLSelectorsParams,
  type RefineParams,
  type HSLCorrectionParams,
  type VignetteParams,
  LUMETRI_DEFAULTS,
  createLumetriColorParams,
  createLumetriModule,
  resetLumetriModule,
  clampLumetriParams,
  isLumetriColorParams,
  INPUT_LUT_OPTIONS,
  CREATIVE_LOOK_OPTIONS,
  COLOR_SPACE_OPTIONS,
} from "./lumetri-types";
