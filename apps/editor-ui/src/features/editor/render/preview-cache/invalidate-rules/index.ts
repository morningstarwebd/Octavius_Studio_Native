// Split module entry point (mechanical restructure — public API unchanged).
/**
 * preview-cache/invalidate-rules.ts
 *
 * Smart invalidation rules for the preview cache.
 *
 * When the engine state changes (clip added/removed, effect toggled,
 * transition modified, etc.), we need to invalidate cached segments
 * that are now stale.  Instead of invalidating entire segments (which
 * can be 5-60s), we return the precise dirty time ranges so only the
 * affected sub-ranges need re-rendering.
 *
 * This enables partial re-bake: if an effect is toggled at 15s, only
 * the segment(s) covering that time are invalidated, not the entire
 * timeline.
 *
 * Rules:
 *   1. Clip display range change → invalidate the union of old and new ranges
 *   2. Effect added/removed/toggled → invalidate the clip's display range
 *   3. Transition added/removed/modified → invalidate the transition window
 *   4. Global grading toggled → invalidate everything
 *   5. Track order changed → invalidate everything (layering changed)
 *   6. Clip trim change → invalidate the clip's display range
 *   7. Clip transform change → invalidate the clip's display range
 *   8. Clip removed → invalidate the clip's old display range
 *   9. Keyframes changed → invalidate from the earliest changed keyframe frame
 *      to the clip's display end (the value is only wrong from the first
 *      changed keyframe onward; everything before it still renders correctly)
 */

// ---- Dirty range types ----
export {
	invalidateOnEngineChange,
	isSegmentValid,
	findAffectedSegments,
} from "./part_01";
export type { DirtyRange } from "./part_01";
export { computeSubRanges } from "./part_02";
