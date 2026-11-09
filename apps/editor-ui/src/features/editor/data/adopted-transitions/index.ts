// The Adopted Transitions module entry point.
// Re-exports the original module surface (mechanically restructured).

export type { AdoptedTransitionStatus, AdoptedTransitionDef } from "./types";
export { ADOPTED_TRANSITIONS, ADOPTED_TRANSITION_GROUPS } from "./catalog";
export {
	getAdoptedTransition,
	getAdoptedByGroup,
	adoptedReadyCount,
} from "./queries";
