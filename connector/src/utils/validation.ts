import type { ExportSnapshot } from "../types/snapshot.js";
import type { TransferPlan } from "../types/transfer-plan.js";

/** Assert that every snapshot object has exactly one TransferDecision. */
export function assertPlanCoverage(snapshot: ExportSnapshot, plan: TransferPlan): void {
  const expected = new Set<string>();
  for (const c of snapshot.clips) expected.add(c.id);
  for (const t of snapshot.transitions) expected.add(t.id);

  const seen = new Set<string>();
  for (const d of plan.objects) {
    if (seen.has(d.objectId)) {
      throw new Error(`Duplicate TransferDecision for ${d.objectId}`);
    }
    seen.add(d.objectId);
  }
  const missing = [...expected].filter((id) => !seen.has(id));
  if (missing.length > 0) {
    throw new Error(`Missing TransferDecision for: ${missing.join(", ")}`);
  }
  const extra = [...seen].filter((id) => !expected.has(id));
  if (extra.length > 0) {
    throw new Error(`TransferDecision for unknown object: ${extra.join(", ")}`);
  }
}
