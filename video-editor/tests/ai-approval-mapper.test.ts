/**
 * Tests that the approval UI extracts the AI SDK approval id (not the tool-call
 * id) so addToolApprovalResponse resolves the correct approval.
 * Run with: node --import tsx --test tests/ai-approval-mapper.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { extractApprovals } from "../src/features/editor/ai/ui/message-mapper";

function part(overrides: Record<string, unknown> = {}) {
  return {
    type: "tool-add_to_timeline",
    state: "approval-requested",
    toolCallId: "call_xyz",
    toolName: "add_to_timeline",
    input: { fileName: "interview.mp4" },
    approval: { id: "approval_abc" },
    ...overrides,
  };
}

test("extractApprovals surfaces approval.id", () => {
  const messages = [{ id: "m1", role: "assistant", parts: [part()] }];
  const out = extractApprovals(messages as never);
  assert.equal(out.length, 1);
  assert.equal(out[0].approvalId, "approval_abc");
  assert.equal(out[0].toolCallId, "call_xyz");
});

test("extractApprovals falls back to toolCallId when approval missing", () => {
  const p = part();
  delete (p as Record<string, unknown>).approval;
  const messages = [{ id: "m1", role: "assistant", parts: [p] }];
  const out = extractApprovals(messages as never);
  assert.equal(out[0].approvalId, "call_xyz");
});

test("extractApprovals ignores non-approval parts", () => {
  const messages = [
    { id: "m1", role: "assistant", parts: [part({ state: "output-available" }), { type: "text", text: "hi" }] },
  ];
  const out = extractApprovals(messages as never);
  assert.equal(out.length, 0);
});

test("extractApprovals derives toolName from part.type when toolName is absent", () => {
  const p = part();
  delete (p as Record<string, unknown>).toolName;
  const messages = [{ id: "m1", role: "assistant", parts: [p] }];
  const out = extractApprovals(messages as never);
  assert.equal(out.length, 1);
  assert.equal(out[0].toolName, "add_to_timeline");
});
