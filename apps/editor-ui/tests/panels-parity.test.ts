/**
 * GATE 3B.4 — panels parity pin.
 *
 * The fidelity audit (N1, N5, N9, N8) described the native panels as
 * "label-only placeholders" with a "SourceControlPanel" / "ProjectPanel" ported
 * into a `ui/main.slint` file. That UI was retired: the architecture is now
 * Tauri + React, where the React editor IS the panel UI, and `main.slint` no
 * longer exists in the repo. So the audit's "panels" gate is a STALE PREMISE
 * about a removed UI.
 *
 * This test is the contract we actually need: the two left-column panels the
 * audit named must exist as real, non-placeholder React components in the
 * reference UI, and the native engine must implement the panel-*state*
 * commands (rotoscope / audio-graph open + position) that the audit itself
 * marked VERIFIED_EQUIVALENT. A future revert to a placeholder — or removal of
 * either panel — fails this test, which is what keeps the stale claim from
 * silently coming back.
 *
 * Discipline note: previous gate items (3B.1, 3B.2, 3B.3) all turned out to be
 * stale premises. This test pins the *current* reality so the next reader does
 * not re-litigate a finding the repo has already outgrown.
 */

import { readFileSync, existsSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";
import { test } from "node:test";
import assert from "node:assert/strict";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");

const PANEL_FILES: Array<{ name: string; rel: string; minLines: number }> = [
  { name: "source-control-panel.tsx", rel: "apps/editor-ui/src/features/editor/panels/source-control-panel.tsx", minLines: 200 },
  { name: "project-panel.tsx", rel: "apps/editor-ui/src/features/editor/panels/project-panel.tsx", minLines: 200 },
];

function stripComments(src: string): string {
  return src
    .replace(/\/\*[\s\S]*?\*\//g, " ")
    .replace(/\/\/[^\n]*/g, " ");
}

/** Throws unless `src` looks like a real panel component. Reused by the negative control. */
function assertIsRealPanel(name: string, src: string, minLines: number): void {
  const lines = src.split("\n").length;
  assert.ok(lines >= minLines, `${name} is only ${lines} lines — looks like a placeholder (expected >= ${minLines})`);
  const clean = stripComments(src);
  const exportsComponent =
    /export\s+default\s+\w+/.test(clean) ||
    /export\s+function\s+\w+/.test(clean) ||
    /export\s+const\s+\w+\s*[:=]/.test(clean);
  assert.ok(exportsComponent, `${name} must export a React component`);
  assert.ok(
    /from\s*["']@\/(components|lib)\//.test(clean),
    `${name} must import shared UI infrastructure (it is a real panel, not a label)`,
  );
}

for (const { name, rel, minLines } of PANEL_FILES) {
  test(`panel "${name}" exists and is a real component (not a placeholder)`, () => {
    const abs = resolve(ROOT, rel);
    assert.ok(existsSync(abs), `${rel} must exist as a real panel`);
    // The Source Monitor is deliberately split into a renderer plus
    // `source-monitor-*` controller/components; count the whole module set so
    // modularisation cannot be mistaken for a placeholder revert.
    const modules = name === "source-control-panel.tsx"
      ? readdirSync(dirname(abs))
          .filter((file) => file.startsWith("source-monitor-"))
          .map((file) => readFileSync(resolve(dirname(abs), file), "utf8"))
          .join("\n")
      : "";
    assertIsRealPanel(name, `${readFileSync(abs, "utf8")}\n${modules}`, minLines);
  });
}

test("the panel guard rejects a placeholder (so a future stub revert is caught)", () => {
  // Negative control: the audit's exact claim was "label-only placeholder". If this
  // guard accepted such a stub, it would be vacuous. Feed it the audit's described
  // stub and assert it is rejected.
  const stub = [
    'export default function SourceControlPanel() {',
    '  return <div>Source Monitor</div>;',
    '}',
  ].join("\n");
  assert.throws(
    () => assertIsRealPanel("SourceControlPanel", stub, 200),
    /placeholder|must import shared UI primitives/,
    "a label-only placeholder must NOT satisfy the guard",
  );
});

test("the retired slint UI the audit described is gone (so its panel claims are historical)", () => {
  // The audit repeatedly referenced `ui/main.slint` and `video-editor-native`.
  // If that UI is resurrected as the panel host, this finding must be re-examined.
  assert.equal(existsSync(resolve(ROOT, "apps/desktop/src-tauri/ui/main.slint")), false, "main.slint should not exist — panels live in React now");
});

test("native engine implements the panel-state commands the audit marked VERIFIED_EQUIVALENT", () => {
  // Source scan over the Rust reducer (pure-function-over-source-text guard, so we
  // never edit it to prove the guard fires). The four commands below are the
  // panel *state* contract; they are asserted by reducer.rs tests already, this
  // just pins that they still exist where the audit expected them.
  // The reducer is a directory module (`reducer/reduce.rs` + per-area test
  // modules), so scan everything under it rather than a removed single file.
  const reducerDir = resolve(ROOT, "rust/engine/crates/octavius-core/src/reducer");
  const reducer = readdirSync(reducerDir, { withFileTypes: true })
    .flatMap((entry) => {
      const full = resolve(reducerDir, entry.name);
      return entry.isDirectory()
        ? readdirSync(full)
            .filter((file) => file.endsWith(".rs"))
            .map((file) => readFileSync(resolve(full, file), "utf8"))
        : entry.name.endsWith(".rs")
          ? [readFileSync(full, "utf8")]
          : [];
    })
    .join("\n");
  const clean = stripComments(reducer);
  for (const cmd of [
    "SetRotoscopePanelOpen",
    "SetRotoscopePanelPosition",
    "SetAudioGraphPanelOpen",
    "SetAudioGraphPanelPosition",
  ]) {
    assert.ok(clean.includes(cmd), `reducer must still handle panel-state command ${cmd}`);
  }
});
