import type { Capability, CapabilityCategory } from "./types";
import { TIMELINE_CAPABILITIES } from "./categories/timeline";
import { MEDIA_EFFECTS_CAPABILITIES } from "./categories/media-effects";
import { TEXT_CAPTIONS_CAPABILITIES } from "./categories/text-captions";
import { PROJECT_SYSTEM_CAPABILITIES } from "./categories/project-system";
import { RESEARCH_BROWSER_CAPABILITIES } from "./categories/research-browser";

export const CAPABILITIES: Capability[] = [
  ...TIMELINE_CAPABILITIES,
  ...MEDIA_EFFECTS_CAPABILITIES,
  ...TEXT_CAPTIONS_CAPABILITIES,
  ...PROJECT_SYSTEM_CAPABILITIES,
  ...RESEARCH_BROWSER_CAPABILITIES,
];

// ── Derived helpers (single source of truth) ──────────────────────────────────

export const CAPABILITY_BY_ID: Record<string, Capability> = Object.fromEntries(
	CAPABILITIES.map((c) => [c.id, c]),
);

/** Tools that require explicit user approval before executing. */
export const APPROVAL_CAPABILITY_IDS: string[] = CAPABILITIES.filter(
	(c) => c.approval,
).map((c) => c.id);

/** Slash aliases actually wired (non-null). */
export const SLASH_CAPABILITIES: Capability[] = CAPABILITIES.filter(
	(c) => c.slash,
);

export function getCapability(id: string): Capability | undefined {
	return CAPABILITY_BY_ID[id];
}

export function capabilitiesByCategory(
	category: CapabilityCategory,
): Capability[] {
	return CAPABILITIES.filter((c) => c.category === category);
}

export function missingCapabilities(): Capability[] {
	return CAPABILITIES.filter((c) => c.status === "missing");
}

export function brokenCapabilities(): Capability[] {
	return CAPABILITIES.filter(
		(c) => c.status === "bug" || c.status === "partial",
	);
}
