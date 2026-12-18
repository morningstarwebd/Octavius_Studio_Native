/**
 * EO16 / KI-19 — stale-head combine fail-closed contract.
 *
 * Two defects: the dialog never sent `expected_head_commit_id`, and conflicts
 * silently defaulted to "ours". These tests pin the fixed behavior in the pure
 * resolution planner and in the dialog / bridge wiring.
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import {
  describeCombineFailure,
  planCombineResolutions,
} from "../src/features/editor/history/combine-resolution";
import type { MergeConflict } from "../src/features/editor/bridge/native-vcs-client";

const HERE = dirname(fileURLToPath(import.meta.url));
const DIALOG = readFileSync(
  join(HERE, "../src/features/editor/history/combine-dialog.tsx"),
  "utf8",
);
const CLIENT = readFileSync(
  join(HERE, "../src/features/editor/bridge/native-vcs-client.ts"),
  "utf8",
);

function conflict(id: string): MergeConflict {
  return {
    conflict_id: id,
    entity_type: "clip",
    entity_id: id,
    description: `conflict ${id}`,
    detail: {},
  };
}

test("an unanswered conflict is never defaulted to 'ours'", () => {
  const plan = planCombineResolutions([conflict("c1"), conflict("c2")], {});
  assert.equal(plan.complete, false, "submission must block with no choices");
  assert.deepEqual(plan.choices, {}, "no resolution may be manufactured");
  assert.deepEqual(plan.unresolved, ["c1", "c2"]);
});

test("a partial selection stays blocked and keeps only explicit choices", () => {
  const plan = planCombineResolutions(
    [conflict("c1"), conflict("c2")],
    { c1: "theirs" },
  );
  assert.equal(plan.complete, false);
  assert.deepEqual(plan.choices, { c1: "theirs" });
  assert.deepEqual(plan.unresolved, ["c2"]);
});

test("all-explicit selections are complete and preserve each side", () => {
  const plan = planCombineResolutions(
    [conflict("c1"), conflict("c2")],
    { c1: "ours", c2: "theirs" },
  );
  assert.equal(plan.complete, true);
  assert.deepEqual(plan.unresolved, []);
  assert.deepEqual(plan.choices, { c1: "ours", c2: "theirs" });
});

test("stale keys outside the conflict set are ignored", () => {
  const plan = planCombineResolutions([conflict("c1")], {
    c1: "ours",
    c2: "theirs",
  });
  assert.deepEqual(plan.choices, { c1: "ours" });
});

test("no conflicts means nothing to resolve", () => {
  const plan = planCombineResolutions([], {});
  assert.equal(plan.complete, true);
  assert.deepEqual(plan.choices, {});
});

test("native stale_head rejection is classified for fail-closed handling", () => {
  const failure = describeCombineFailure({
    category: "stale_head",
    message: "Stale operation: Active branch HEAD has moved",
  });
  assert.equal(failure.category, "stale_head");
  assert.match(failure.message, /Stale operation/);
});

test("errors and timeouts normalize without throwing", () => {
  assert.equal(describeCombineFailure(new Error("timed out")).message, "timed out");
  assert.equal(describeCombineFailure("plain failure").message, "plain failure");
  const objectFailure = describeCombineFailure({
    category: "internal",
    message: "boom",
  });
  assert.equal(objectFailure.category, "internal");
  assert.equal(objectFailure.message, "boom");
});

test("combine dialog always forwards the expected head and has no 'ours' default", () => {
  assert.match(DIALOG, /expectedHeadRef/, "dialog must snapshot the review base");
  assert.match(
    DIALOG,
    /combineBranches\(\s*targetBranch\.head_commit_id,\s*plan \? plan\.choices : undefined,\s*expectedHeadId\s*\)/,
    "the expected head must be the third argument of the combine call",
  );
  assert.match(DIALOG, /planCombineResolutions/, "explicit-resolution planning is wired");
  assert.match(DIALOG, /failure\.category === "stale_head"/, "stale rejection is handled distinctly");
  assert.doesNotMatch(DIALOG, /\|\|\s*"ours"/, "no silent 'ours' fallback may remain");
  assert.doesNotMatch(DIALOG, /initialRes/, "no default resolution map may remain");
});

test("bridge combineBranches requires and forwards expectedHeadCommitId", () => {
  const block = CLIENT.slice(
    CLIENT.indexOf("async combineBranches("),
    CLIENT.indexOf("async cherryPick("),
  );
  assert.match(block, /expectedHeadCommitId: string/, "expected head must be a required parameter");
  assert.match(block, /expectedHeadCommitId,/, "expected head must be sent to the shell");
  assert.match(block, /octavius_vcs_combine_branches/, "the native combine command is invoked");
});