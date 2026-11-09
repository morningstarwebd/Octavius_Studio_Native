// Split module entry point (mechanical restructure — public API unchanged).
export type {
	TransitionCategory,
	TransitionControlType,
	TransitionControl,
	VideoTransitionDef,
} from "./transitions-base";
export {
	DISABLED_TRANSITION_CATEGORIES,
	isTransitionDisabled,
	VIDEO_TRANSITIONS,
	getTransitionDef,
	ADOPTED_VIDEO_TRANSITIONS,
	getTransitionsByCategory,
	TRANSITION_CATEGORY_LABELS,
	TRANSITION_CATEGORY_ORDER,
} from "./transitions-extended";
