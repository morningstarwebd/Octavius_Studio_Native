/**
 * adopted-transitions.ts
 * ─────────────────────────────────────────────────────────────
 * The Adopted Transitions catalog (FINAL_PLAN_FOR_INTEGRATION.md Phase 4):
 * FilmCraft original transitions browsable beside the existing Transitions
 * panel. Statuses are honest integration states, not marketing:
 *
 * - "ready": original-faithful kernel vendored, dispatched on CPU, preflight
 *   covered, preview + export render it. Applicable from this panel.
 * - "partial": applicable today through its host kind, but the kernel is a
 *   documented approximation of the original (`gap` says exactly what).
 * - "pending-kernel": no original-faithful kernel yet. Disabled with the reason.
 *   Never applicable until the kernel lands — no silent substitution.
 *
 * Original `_legacy` aliases and OBSOLETE families are folded into their base
 * kinds (see DONOR_MATRIX.md) and intentionally absent here.
 *
 * A transition joins "ready" only with: vendored original source + dispatch +
 * preflight + tests + preview/export proof. Registry presence never counts.
 */

// The Adopted Transitions catalogue now lives in ./adopted-transitions/.
// This file keeps the original import path working (public facade).

export type { AdoptedTransitionStatus, AdoptedTransitionDef } from "./adopted-transitions/types";
export { ADOPTED_TRANSITIONS, ADOPTED_TRANSITION_GROUPS } from "./adopted-transitions/catalog";
export { getAdoptedTransition, getAdoptedByGroup, adoptedReadyCount } from "./adopted-transitions/queries";
