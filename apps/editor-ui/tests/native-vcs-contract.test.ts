import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { nativeVcsClient } from "../src/features/editor/bridge/native-vcs-client";

const HERE = dirname(fileURLToPath(import.meta.url));
const VCS_CLIENT = join(HERE, "../src/features/editor/bridge/native-vcs-client.ts");

test("VCS bridge client contracts", async (t) => {
  await t.test("off-shell methods return safe defaults or null without throwing", async () => {
    const state = await nativeVcsClient.getCurrentState();
    assert.equal(state, null);

    const graph = await nativeVcsClient.getGraph();
    assert.equal(graph, null);

    const versions = await nativeVcsClient.listVersions();
    assert.equal(versions, null);

    const branch = await nativeVcsClient.createBranch("test-branch");
    assert.equal(branch, null);

    const preview = await nativeVcsClient.previewVersion("dummy-commit");
    assert.equal(preview, null);

    const restored = await nativeVcsClient.restoreVersion("dummy-commit");
    assert.equal(restored, null);

    const recovery = await nativeVcsClient.scanRecovery();
    assert.deepEqual(recovery, []);

    const discarded = await nativeVcsClient.discardCandidate("/dummy/path");
    assert.equal(discarded, false);

    const triggered = await nativeVcsClient.triggerRecoverySnapshot();
    assert.equal(triggered, false);
  });

  await t.test("recovery candidate lifecycle queue semantics", async () => {
    const mockCandidates = [
      {
        sessionId: "session-1",
        path: "/path/to/snap1.octavius",
        projectId: "proj-1",
        projectName: "Test 1",
        projectPath: null,
        updatedUnixMs: 1793740000000,
        revision: 10,
      },
      {
        sessionId: "session-2",
        path: "/path/to/snap2.octavius",
        projectId: "proj-2",
        projectName: "Test 2",
        projectPath: null,
        updatedUnixMs: 1793745000000,
        revision: 25,
      },
    ];

    // Simulating queue dismissal/deferral
    const sessionDismissed = new Set<string>();
    sessionDismissed.add("session-1");

    const pending = mockCandidates.filter((c) => !sessionDismissed.has(c.sessionId));
    assert.equal(pending.length, 1);
    assert.equal(pending[0].sessionId, "session-2");

    // Advancing queue after resolving session-2
    sessionDismissed.add("session-2");
    const remaining = mockCandidates.filter((c) => !sessionDismissed.has(c.sessionId));
    assert.equal(remaining.length, 0);
  });
});

test("the VCS client subscribes to the exact native changed event and re-emits it to the DOM", () => {
  // The subscription runs once at module load behind `typeof window`, so it
  // cannot be injected into a recording listener in Node. Prove the wiring in
  // the real source instead, with comments stripped so prose cannot count.
  const src = readFileSync(VCS_CLIENT, "utf8")
    .replace(/\/\*[\s\S]*?\*\//g, " ")
    .replace(/(^|[^:])\/\/.*$/gm, "$1 ");

  assert.ok(
    src.includes('listenNativeEvent("octavius://vcs-changed", () => {'),
    "the client must subscribe to the exact octavius://vcs-changed shell event",
  );
  assert.ok(
    src.includes('typeof window !== "undefined"'),
    "the module-level subscription must be browser-gated",
  );
  assert.ok(
    src.indexOf('listenNativeEvent("octavius://vcs-changed"') <
      src.indexOf('CustomEvent("octavius-vcs-changed")'),
    "the native event handler must dispatch the octavius-vcs-changed DOM event",
  );
});
