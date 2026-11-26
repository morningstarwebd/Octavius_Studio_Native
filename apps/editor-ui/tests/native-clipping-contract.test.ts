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

test("the bridge never touches a Python/FastAPI surface", () => {
  const files = [CLIENT, "apps/editor-ui/src/features/editor/timeline/clip-this-video-panel.tsx"];
  for (const file of files) {
    const src = read(file);
    for (const forbidden of ["fetch(", "/api/", "ensureBackendRunning", "http://localhost:8000", "webhook"]) {
      assert.ok(!src.includes(forbidden), `${file} must not contain ${forbidden}`);
    }
  }
});
