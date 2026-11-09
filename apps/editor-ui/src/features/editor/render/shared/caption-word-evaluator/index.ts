// Split module entry point (mechanical restructure — public API unchanged).
/**
 * caption-word-evaluator.ts — headless TS caption evaluator (Phase 2).
 *
 * The single headless implementation of per-word caption evaluation shared by
 * PREVIEW and EXPORT. Pure functions only — no DOM, no Remotion, no React.
 *
 * Responsibilities (evaluator only — renderers never duplicate this):
 *  - semantic layout (rows/lines from `evaluateCaptionLayout`)
 *  - per-word state (active/appeared/keyword/power) + per-word overrides
 *  - typography + fill color resolution (active/appeared/keyword colors)
 *  - word-animation evaluation (the math formerly inlined in
 *    caption-word-renderer.tsx / caption-word-animations.ts)
 *  - emission of fully-resolved canonical words (via canonical.ts serializer)
 *
 * The animation math here is the verbatim, dependency-free port of
 * caption-word-animations.ts (which is now a re-export shim of this module).
 */

// ─── Pure interpolation (Remotion-equivalent, dependency-free) ─────────────
export {
	clampInterpolate,
	SETTLED_STATE,
	createInterpolationHelpers,
	createAnimationFunctions,
	ANIMATION_CONFIGS,
	ANIMATION_FUNCTIONS,
} from "./part_01";
export type { WordAnimationState } from "./part_01";
export {
	evaluateWordAnimationAtFrame,
	animationKindFor,
	LAYOUT_VERSION,
} from "./part_02";
export type {
	ResolvedWordAnimation,
	ResolvedCaptionWord,
	ResolvedCaptionEvaluation,
	ResolvedLineMetric,
	ResolvedLayoutResult,
} from "./part_02";
export {
	computeLayoutHash,
	evaluateCaptionWordAtTime,
} from "./part_03";
export type { CaptionBoxPlacement } from "./part_03";
export { resolvedWordToCanonical } from "./part_04";
