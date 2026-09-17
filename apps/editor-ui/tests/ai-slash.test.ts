import { test } from "node:test";
import assert from "node:assert/strict";

import { parseSlashCommand, SLASH_COMMAND_NAMES } from "../src/features/editor/ai/slash-commands";
import {
  executeEditorTool,
  getEditorTool,
  isToolApprovalRequired,
} from "../src/features/editor/ai/tools/run-tool";
import { buildEditorTools, APPROVAL_REQUIRED_TOOLS } from "../src/features/editor/ai/tools/registry";
import { engineStore } from "../src/features/editor/engine";

// Minimal engine state so non-destructive tools can execute.
function setEngineState(partial: Record<string, unknown> = {}) {
  (engineStore as any).state = {
    clips: {},
    uploads: [],
    folders: {},
    tracks: {},
    sequences: {},
    transitions: {},
    timelineMarkers: [],
    keyframesByClip: {},
    ui: { selection: [], playheadTime: 0 },
    ...partial,
  };
}

test("slash parser maps destructive verbs to the same tool the LLM uses", () => {
  const cfg = parseSlashCommand("/delete last clip");
  assert.equal(cfg?.kind, "tool");
  if (cfg?.kind !== "tool") return;
  assert.equal(cfg.name, "delete_clip");
  assert.equal(cfg.args.clipId, "last clip");
  // The tool resolved by the slash path is a real registered tool with an
  // executor — the same registry the LLM agent is given. (buildEditorTools()
  // returns fresh objects per call, so identity differs; convergence is proven
  // by the identical-result test below.)
  const tool = getEditorTool("delete_clip");
  assert.ok(tool && typeof (tool as any).execute === "function");
  assert.ok(buildEditorTools()["delete_clip"]);
});

test("slash parser maps engine + settings commands", () => {
  assert.deepEqual(parseSlashCommand("/undo"), { kind: "engine", op: "undo" });
  assert.deepEqual(parseSlashCommand("/redo"), { kind: "engine", op: "redo" });
  assert.deepEqual(parseSlashCommand("/model glm-5.2"), {
    kind: "settings",
    action: "model",
    value: "glm-5.2",
  });
  assert.deepEqual(parseSlashCommand("/provider opencode"), {
    kind: "settings",
    action: "provider",
    value: "opencode",
  });
  assert.equal(parseSlashCommand("/help")?.kind, "help");
});

test("slash parser extracts time from marker / trim commands", () => {
  const m = parseSlashCommand("/marker at 32s intro");
  assert.equal(m?.kind, "tool");
  if (m?.kind !== "tool") return;
  assert.equal(m.name, "add_marker");
  assert.equal(m.args.timeMs, 32000);
  assert.equal(m.args.label, "intro");

  const t = parseSlashCommand("/trim 5s to 10s last clip");
  assert.equal(t?.kind, "tool");
  if (t?.kind !== "tool") return;
  assert.equal(t.name, "trim_clip");
  assert.equal(t.args.startMs, 5000);
  assert.equal(t.args.endMs, 10000);
  assert.equal(t.args.clipId, "last clip");
});

test("slash commands are gated by the SAME approval policy as the LLM path", () => {
  const destructive = parseSlashCommand("/silence last clip");
  assert.equal(destructive?.kind, "tool");
  if (destructive?.kind !== "tool") return;
  // Both NL and slash consult the one policy set.
  assert.equal(isToolApprovalRequired(destructive.name), APPROVAL_REQUIRED_TOOLS.has(destructive.name));
  assert.equal(isToolApprovalRequired(destructive.name), true);

  const safe = parseSlashCommand("/marker at 5s note");
  assert.equal(safe?.kind, "tool");
  if (safe?.kind !== "tool") return;
  assert.equal(isToolApprovalRequired(safe.name), false);
});

test("slash and LLM converge on one executor: identical result objects", async () => {
  setEngineState();
  const cmd = parseSlashCommand("/marker at 5s note");
  assert.equal(cmd?.kind, "tool");
  if (cmd?.kind !== "tool") return;

  // What the slash path runs:
  const viaSlash = await executeEditorTool(cmd.name, cmd.args);
  // What the LLM agent runs (it calls the registry tool's .execute directly):
  const viaLLM = await (buildEditorTools()[cmd.name] as any).execute(cmd.args, {});

  assert.equal(viaSlash.ok, true);
  assert.equal(viaSlash.ok, viaLLM.ok);
  // The only difference between the two runs is a freshly generated nanoid id;
  // every deterministic field (the resolved time, label, verification) must match.
  const pick = (r: any) => ({ ok: r.ok, timeMs: r.timeMs, label: r.label, verified: r.verified });
  assert.deepEqual(pick(viaSlash.result), pick(viaLLM));
});

test("every slash tool alias resolves to a real registered editor tool", () => {
  const toolAliases = SLASH_COMMAND_NAMES.filter(
    (n) => !["undo", "redo", "model", "models", "provider", "help"].includes(n),
  );
  for (const alias of toolAliases) {
    const rest = alias === "import" ? "" : "last clip";
    const cmd = parseSlashCommand(`/${alias} ${rest}`);
    assert.equal(cmd?.kind, "tool", `alias /${alias} should map to a tool`);
    if (cmd?.kind !== "tool") continue;
    assert.ok(getEditorTool(cmd.name), `alias /${alias} -> unknown tool ${cmd.name}`);
  }
});
