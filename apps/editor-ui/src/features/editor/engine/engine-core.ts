/**
 * Core Engine Store and State Machine for Octavius Studio.
 * Modularized under `./engine-core/` for maintainability and scalability.
 */

import type {
  Project, Track, Clip, Sequence, Transition, Transform, AppliedEffect, Mask, ClipMasks,
  TimelineMarker, UIState, UploadedFile, MediaAsset, FontData, GlobalGradingState,
  CustomMaskSegment, KeyframeTrack, ProjectFolder, TransitionPlacement
} from "./engine-core/types";
import type { MediaProbeResult, DecodeStrategy, PersistStatus } from "../media/types";
import type { PreviewGuideState } from "../scene/guides/types";
import type { TransitionParams } from "../transitions/params";

// Single source of truth for keyframe types
export type { Keyframe, KeyframeTrack, KeyframeHandle, InterpolationType, KeyValue } from "./keyframe-engine";

// D34: the legacy hand-written command union was removed. The canonical
// `EditorCommand` lives in `./engine-core/commands` and is re-exported by
// `export * from "./engine-core/index"` below - one contract, one owner.


// Re-export all model types, factories, and store singleton
export const _COMMAND_SCOPE_SENTINEL = {
};

export * from "./engine-core/index";
