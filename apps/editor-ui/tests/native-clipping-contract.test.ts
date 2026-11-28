/**
 * Contract tests for the offline "Clip this video" bridge.
 *
 * Proves the subsystem is genuinely native and wired end to end:
 *  - every command has a literal caller in the typed web client;
 *  - both push events are subscribed;
 *  - the Rust shell defines and registers every command;
 *  - the timeline context menu exposes the action and opens the panel;
 *  - no Python backend / FastAPI / webhook surface is referenced.
 *
 * RUN: node --import tsx --test tests/native-clipping-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(HERE, "../../..");
const read = (rel: string) => readFileSync(join(ROOT, rel), "utf8");

const CLIENT = "apps/editor-ui/src/features/editor/bridge/native-clipping-client.ts";
const COMMANDS = [
  "octavius_clipping_start",
  "octavius_clipping_cancel",
  "octavius_clipping_status",
  "octavius_clipping_results",
  "octavius_clipping_delete",
  "octavius_clipping_import",
];
const EVENTS = ["octavius://clipping-progress", "octavius://clipping-done"];

test("every native clipping command has a literal bridge caller", () => {
  const src = read(CLIENT);
  for (const command of COMMANDS) {
    assert.match(
      src,
      new RegExp(`invokeNative(?:<[^>]+>)?\\(["']${command}["']`),
      `${command} must be called with a literal command name (bridge-wiring gate)`,
    );
  }
  for (const event of EVENTS) {
    assert.ok(src.includes(`"${event}"`), `${event} must be subscribed in the client`);
  }
});

test("the Rust shell defines and registers every clipping command", () => {
  const impl = read("apps/desktop/src-tauri/src/commands/clipping.rs");
  const importImpl = read("apps/desktop/src-tauri/src/commands/clipping_import.rs");
  const app = read("apps/desktop/src-tauri/src/app.rs");
  for (const command of COMMANDS) {
    const source = command === "octavius_clipping_import" ? importImpl : impl;
    assert.match(source, new RegExp(`fn\\s+${command}\\s*[(<]`), `${command} must be defined in Rust`);
    assert.ok(app.includes(`${command},`), `${command} must be in generate_handler!`);
  }
  assert.ok(
    read("apps/desktop/src-tauri/src/state/core.rs").includes("clipping: Mutex"),
    "clipping queue must be owned by AppState",
  );
});

test("the timeline context menu opens the clipping panel", () => {
  const menu = read("apps/editor-ui/src/features/editor/timeline/clip-context-menu.tsx");
  assert.ok(menu.includes("Clip this video"), "context menu row must exist");
  const manager = read("apps/editor-ui/src/features/editor/timeline/timeline-context-menu-manager.tsx");
  assert.ok(manager.includes("ClipThisVideoPanel"), "manager must render the panel");
  assert.ok(manager.includes("onClipThisVideo"), "manager must wire the action");
});

test("typed ranking evidence crosses the native bridge", () => {
	const dto = read("apps/desktop/src-tauri/src/commands/clipping_dto.rs");
	const client = read("apps/editor-ui/src/features/editor/bridge/native-clipping-client.ts");
	const panel = read("apps/editor-ui/src/features/editor/timeline/clip-this-video-panel.tsx");
	const engine = read("rust/engine/crates/octavius-clipping/src/ranking.rs");
	const set = read("rust/engine/crates/octavius-clipping/src/types.rs");
	assert.ok(dto.includes("pub ranking_evidence"), "DTO must carry ranking evidence");
	assert.ok(dto.includes("pub final_score"), "DTO must expose the final ranking score");
	assert.ok(client.includes("ranking_evidence"), "TS result must expose ranking evidence");
	assert.ok(panel.includes("evidence.final_score"), "results panel must show the ranked outcome");
	assert.ok(engine.includes("ranking_evidence"), "rank() must preserve computed evidence");
	assert.ok(set.includes("pub ranking_evidence"), "persisted ClipSet must store evidence");
});

test("typed elimination reasons cross the native bridge", () => {
	const dto = read("apps/desktop/src-tauri/src/commands/clipping_dto.rs");
	const client = read("apps/editor-ui/src/features/editor/bridge/native-clipping-client.ts");
	const engine = read("rust/engine/crates/octavius-clipping/src/elimination.rs");
	const ranking = read("rust/engine/crates/octavius-clipping/src/ranking.rs");
	const generator = read("rust/engine/crates/octavius-clipping/src/candidates.rs");
	const worker = read("apps/desktop/src-tauri/src/commands/clipping_worker.rs");
	const set = read("rust/engine/crates/octavius-clipping/src/types.rs");
	assert.ok(dto.includes("pub eliminations"), "DTO must carry elimination evidence");
	assert.ok(dto.includes("EliminationReason"), "DTO reason must stay typed");
	assert.ok(client.includes("ClippingEliminationReason"), "TS result must mirror the typed reason");
	assert.ok(engine.includes("SourceRangeNotVisible"), "shell-emitted reason must exist in the contract");
	assert.ok(ranking.includes("elimination_evidence"), "rank() must expose its rejections");
	assert.ok(generator.includes("note_generation"), "generator must record its gate rejections");
	assert.ok(worker.includes("SourceRangeNotVisible"), "shell must classify source-range rejections");
	assert.ok(set.includes("pub eliminations"), "persisted ClipSet must store eliminations");
});

test("source-range invariant is enforced at every boundary", () => {
	const engine = read("rust/engine/crates/octavius-clipping/src/pipeline.rs");
	const gate = read("rust/engine/crates/octavius-clipping/src/source_range.rs");
	const timebase = read("rust/engine/crates/octavius-clipping/src/timebase.rs");
	const worker = read("apps/desktop/src-tauri/src/commands/clipping_worker.rs");
	const importer = read("apps/desktop/src-tauri/src/commands/clipping_import.rs");
	const dto = read("apps/desktop/src-tauri/src/commands/clipping_dto.rs");
	const client = read("apps/editor-ui/src/features/editor/bridge/native-clipping-client.ts");
	assert.ok(gate.includes("range_inside_window"), "gate must reuse the Phase 1 window primitive");
	assert.ok(gate.includes("filter_accepted_candidates"), "engine must expose the accepted-set filter");
	assert.ok(timebase.includes("candidate_is_visible"), "Phase 1 visibility contract must stay intact");
	assert.ok(engine.includes("run_with_mapping"), "pipeline must accept the Phase 1 mapping");
	assert.ok(engine.includes("filter_accepted_candidates"), "engine must enforce before acceptance");
	assert.ok(worker.includes("run_with_mapping"), "shell must pass the mapping into analysis");
	assert.ok(importer.includes("SourceRangeGate"), "import must revalidate with the same gate");
	assert.ok(dto.includes("pub rejections"), "import result must carry typed rejections");
	assert.ok(client.includes("rejections"), "TS import result must expose typed rejections");
	assert.ok(client.includes("source_range_exceeds_media"), "TS union must cover new range reasons");
});

test("duration domains are explicit across the bridge", () => {
	const types = read("rust/engine/crates/octavius-clipping/src/types.rs");
	const ranking = read("rust/engine/crates/octavius-clipping/src/ranking.rs");
	const generator = read("rust/engine/crates/octavius-clipping/src/candidates.rs");
	const timebase = read("rust/engine/crates/octavius-clipping/src/timebase.rs");
	const dto = read("apps/desktop/src-tauri/src/commands/clipping_dto.rs");
	const client = read("apps/editor-ui/src/features/editor/bridge/native-clipping-client.ts");
	assert.ok(types.includes("pub fn source_span_s"), "source span must be an explicit domain accessor");
	assert.ok(types.includes("pub fn rendered_duration_s"), "rendered duration must be an explicit domain accessor");
	assert.ok(types.includes("pub rendered_duration_s"), "ranking evidence must carry rendered duration");
	assert.ok(ranking.includes("clip.rendered_duration_s()"), "ranking gate must use rendered duration");
	assert.ok(generator.includes("rendered_duration"), "generator penalty must use rendered duration");
	assert.ok(timebase.includes("visible_duration_ms"), "visible-window duration must be explicit");
	assert.ok(dto.includes("pub rendered_duration_s"), "DTO must expose rendered duration");
	assert.ok(client.includes("rendered_duration_s"), "TS client must expose rendered duration");
});

test("MMR keeps its existing representation and weights", () => {
	const ranking = read("rust/engine/crates/octavius-clipping/src/ranking.rs");
	const embed = read("rust/engine/crates/octavius-clipping/src/embed.rs");
	const config = read("rust/engine/crates/octavius-clipping/src/config.rs");
	assert.ok(ranking.includes("hook_text"), "MMR must embed the concatenated candidate text");
	assert.ok(ranking.includes("body_text"), "MMR representation includes body text");
	assert.ok(ranking.includes("ending_text"), "MMR representation includes ending text");
	assert.ok(ranking.includes("MMR_QUALITY * candidates[i].final_score"), "quality term unchanged");
	assert.ok(ranking.includes("MMR_DIVERSITY * max_sim"), "diversity term unchanged");
	assert.ok(embed.includes("EMBEDDING_DIM"), "embedding width unchanged");
	assert.ok(config.includes("pub const MMR_QUALITY: f64 = 0.7;"), "no MMR weight tuning");
	assert.ok(config.includes("pub const MMR_DIVERSITY: f64 = 0.3;"), "no MMR weight tuning");
});

test("the bridge never touches a Python/FastAPI surface", () => {
  const files = [CLIENT, "apps/editor-ui/src/features/editor/timeline/clip-this-video-panel.tsx"];
  for (const file of files) {
    const src = read(file);
    for (const forbidden of ["fetch(", "/api/", "ensureBackendRunning", "http://localhost:8000", "webhook"]) {
      assert.ok(!src.includes(forbidden), `${file} must not contain ${forbidden}`);
    }
  }
});
