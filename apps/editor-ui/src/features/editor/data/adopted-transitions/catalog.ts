// The Adopted Transitions catalogue — composed from the family parts.
// Order is the original build order — DO NOT REORDER.

import { ADT_CAT_BASE } from "./catalog-base";
import { ADT_CAT_EXTENDED } from "./catalog-extended";
import { ADT_CAT_LEGACY } from "./catalog-legacy";
import type { AdoptedTransitionDef } from "./types";

export const ADOPTED_TRANSITIONS: AdoptedTransitionDef[] = [
	...ADT_CAT_BASE,
	...ADT_CAT_LEGACY,
	...ADT_CAT_EXTENDED,
];

export const ADOPTED_TRANSITION_GROUPS: AdoptedTransitionDef["group"][] = [
	"Dissolve",
	"Wipe",
	"Slide",
	"Lights",
	"Text",
	"Grunge",
	"Animation",
	"Transformers",
	"Smart",
	"Immersive",
];
