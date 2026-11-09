// Split module entry point (mechanical restructure — public API unchanged).
export {
	getKeyframeFor,
	ensureKeyframesInjected,
	computeAnimationStyle,
} from "./gallery-keyframes";
export type {
	AnimationPhase,
	FrameBasedAnimationName,
} from "./gallery-keyframes";
export {
	computeFrameBasedStyle,
	resolveGalleryAnimation,
} from "./frame-based-style";
