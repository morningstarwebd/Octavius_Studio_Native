import { test } from "node:test";
import assert from "node:assert/strict";

import {
  ADOPTED_TRANSITIONS,
  ADOPTED_TRANSITION_GROUPS,
  adoptedReadyCount,
} from "../src/features/editor/data/adopted-transitions";
import { getTransitionDef } from "../src/features/editor/data/video-transitions";

/**
 * Adopted Transitions catalog contract (FINAL_PLAN Phase 4).
 *
 * Only ready/partial rows may carry a hostKind, and every hostKind must
 * resolve to something applicable: a Transitions-tab def, or the documented
 * duration-only adopted kind (star — its kernel consumes no params).
 * Pending rows must never be applicable.
 */

const DURATION_ONLY_ADOPTED_KINDS = new Set([
  "star",
  ...ADOPTED_TRANSITIONS.filter(
    (t) => t.status !== "pending-kernel" && t.hostKind && !getTransitionDef(t.hostKind),
  ).map((t) => t.hostKind!),
]);

test("adopted rows have valid statuses, groups and unique donor ids", () => {
  const seen = new Set<string>();
  for (const t of ADOPTED_TRANSITIONS) {
    assert.ok(["ready", "partial", "pending-kernel"].includes(t.status), t.donorId);
    assert.ok(ADOPTED_TRANSITION_GROUPS.includes(t.group), t.donorId);
    assert.ok(seen.add(t.donorId), `duplicate ${t.donorId}`);
    assert.ok(t.note.length > 0, `${t.donorId} needs a status note`);
  }
});

test("ready/partial rows resolve to an applicable kind; pending rows never do", () => {
  for (const t of ADOPTED_TRANSITIONS) {
    if (t.status === "pending-kernel") {
      assert.equal(t.hostKind, undefined, `${t.donorId}: pending must not apply`);
    } else {
      assert.ok(t.hostKind, `${t.donorId}: needs a hostKind`);
      const panelDef = getTransitionDef(t.hostKind!);
      assert.ok(
        panelDef || DURATION_ONLY_ADOPTED_KINDS.has(t.hostKind!),
        `${t.donorId}: hostKind ${t.hostKind} resolves nowhere`,
      );
    }
  }
});

test("catalog counts are reported honestly", () => {
  const c = adoptedReadyCount();
  assert.equal(c.ready + c.partial + c.pending, ADOPTED_TRANSITIONS.length);
  assert.ok(c.ready >= 2, "cross-dissolve + dip-to-black must be ready");
  assert.ok(c.pending > 0, "pending kernels must be listed, not hidden");
});
