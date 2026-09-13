/**
 * Central approval policy for agent tools.
 *
 * The AI SDK triggers an approval prompt whenever a tool declares
 * `needsApproval: true`. That is the *only* thing that gates destructive
 * actions — the model never decides whether something needs approval.
 *
 * This set is DERIVED from the canonical capability map
 * (src/features/editor/ai/capability-map.ts) so the policy cannot drift from
 * the audited coverage. Every capability with `approval: true` is gated.
 */
import { APPROVAL_CAPABILITY_IDS } from "../capability-map";

export const APPROVAL_REQUIRED_TOOLS = new Set<string>(APPROVAL_CAPABILITY_IDS);

/** Whether a tool name requires explicit user approval before executing. */
export function requiresApproval(toolName: string): boolean {
  return APPROVAL_REQUIRED_TOOLS.has(toolName);
}
