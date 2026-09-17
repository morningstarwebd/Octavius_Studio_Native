/**
 * Tests for the RenderGraph IR.
 *
 * Run with: node --import tsx --test tests/transitions/golden/render-graph-ir.test.ts
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import {
  clipNode,
  transitionNode,
  outputNode,
  buildRenderGraph,
  allDependencies,
  renderOrder,
} from "../../../src/features/editor/engine/render-graph-ir";
import type { ClipRef, TransitionRef } from "../../../src/features/editor/engine/transition-context";

// ── Helpers ─────────────────────────────────────────────────────

function makeClipRef(
  id: string,
  displayFrom: number,
  displayTo: number,
  trimFromMs: number,
  trimToMs: number,
): ClipRef {
  return {
    id,
    display: { from: displayFrom, to: displayTo },
    trim: { from: trimFromMs, to: trimToMs },
    type: "video",
    details: { playbackRate: 1 },
  };
}

function makeTransitionRef(
  id: string,
  outgoingId: string,
  incomingId: string | null,
  durationMs = 1000,
): TransitionRef {
  return {
    id,
    kind: "cross-dissolve",
    outgoingClipId: outgoingId,
    incomingClipId: incomingId,
    durationMs,
    alignment: "center",
    easing: "linear",
    params: {},
    reverse: false,
  };
}

// ── Node Creation Tests ─────────────────────────────────────────

describe("node creation", () => {
  test("clipNode: correct id and kind", () => {
    const clip = makeClipRef("A", 0, 5000, 0, 8000);
    const node = clipNode(clip);
    assert.equal(node.id, "clip:A");
    assert.equal(node.kind, "clip");
    assert.ok(node.clip);
  });

  test("clipNode with dependencies", () => {
    const clip = makeClipRef("B", 5000, 10000, 2000, 12000);
    const node = clipNode(clip, ["clip:A"]);
    assert.deepEqual(node.dependsOn, ["clip:A"]);
  });

  test("transitionNode: correct id and kind", () => {
    const t = makeTransitionRef("T1", "A", "B");
    const node = transitionNode(t, "A", "B");
    assert.equal(node.id, "trans:T1");
    assert.equal(node.kind, "transition");
    assert.deepEqual(node.dependsOn, ["clip:A", "clip:B"]);
  });

  test("outputNode: correct id and kind", () => {
    const node = outputNode(["clip:A", "clip:B"]);
    assert.equal(node.id, "output");
    assert.equal(node.kind, "output");
    assert.deepEqual(node.dependsOn, ["clip:A", "clip:B"]);
  });

  test("all nodes are frozen", () => {
    const clip = makeClipRef("A", 0, 5000, 0, 8000);
    const node = clipNode(clip);
    assert.ok(Object.isFrozen(node));
    assert.ok(Object.isFrozen(node.dependsOn));
    assert.ok(Object.isFrozen(node.dependents));
  });
});

// ── Simple Graph Tests ──────────────────────────────────────────

describe("simple graph (no transitions)", () => {
  test("two clips, no dependencies", () => {
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const clipB = makeClipRef("B", 5000, 10000, 2000, 12000);
    const graph = buildRenderGraph([clipNode(clipA), clipNode(clipB)]);

    assert.equal(graph.nodes.length, 2);
    assert.equal(graph.hasCycles, false);
    assert.equal(graph.sorted.length, 2);
  });

  test("clips appear in sorted order", () => {
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const clipB = makeClipRef("B", 5000, 10000, 2000, 12000);
    const graph = buildRenderGraph([clipNode(clipA), clipNode(clipB)]);

    // Both should be in sorted
    assert.ok(graph.sorted.includes("clip:A"));
    assert.ok(graph.sorted.includes("clip:B"));
  });
});

// ── Transition Graph Tests ──────────────────────────────────────

describe("graph with transitions", () => {
  test("transition depends on both clips", () => {
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const clipB = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B");
    const out = outputNode(["clip:A", "trans:T1", "clip:B"]);

    const graph = buildRenderGraph([
      clipNode(clipA),
      clipNode(clipB),
      transitionNode(t, "A", "B"),
      out,
    ]);

    assert.equal(graph.hasCycles, false);
    assert.equal(graph.sorted.length, 4);
    // Clips should come before transition
    const clipAIdx = graph.sorted.indexOf("clip:A");
    const clipBIdx = graph.sorted.indexOf("clip:B");
    const transIdx = graph.sorted.indexOf("trans:T1");
    assert.ok(clipAIdx < transIdx, "clip A before transition");
    assert.ok(clipBIdx < transIdx, "clip B before transition");
  });

  test("dependents are computed correctly", () => {
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const clipB = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B");
    const out = outputNode(["clip:A", "trans:T1", "clip:B"]);

    const graph = buildRenderGraph([
      clipNode(clipA),
      clipNode(clipB),
      transitionNode(t, "A", "B"),
      out,
    ]);

    const clipANode = graph.nodeMap.get("clip:A")!;
    assert.ok(clipANode.dependents.includes("trans:T1"), "A depends on T1");
    assert.ok(clipANode.dependents.includes("output"), "A depends on output");

    const clipBNode = graph.nodeMap.get("clip:B")!;
    assert.ok(clipBNode.dependents.includes("trans:T1"), "B depends on T1");
    assert.ok(clipBNode.dependents.includes("output"), "B depends on output");

    const transNode = graph.nodeMap.get("trans:T1")!;
    assert.ok(transNode.dependents.includes("output"), "T1 depends on output");
  });

  test("producer map tracks clip producers", () => {
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const t = makeTransitionRef("T1", "A", "B");

    const graph = buildRenderGraph([
      clipNode(clipA),
      transitionNode(t, "A", "B"),
    ]);

    assert.equal(graph.producers.get("A"), "clip:A");
    assert.equal(graph.producers.get("T1"), "trans:T1");
  });
});

// ── Cycle Detection Tests ───────────────────────────────────────

describe("cycle detection", () => {
  test("no cycles: clean graph", () => {
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const clipB = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B");
    const out = outputNode(["clip:A", "trans:T1", "clip:B"]);

    const graph = buildRenderGraph([
      clipNode(clipA),
      clipNode(clipB),
      transitionNode(t, "A", "B"),
      out,
    ]);

    assert.equal(graph.hasCycles, false);
    assert.equal(graph.cycleNodes.length, 0);
  });

  test("self-cycle detected", () => {
    // Node that depends on itself
    const node: ReturnType<typeof clipNode> = {
      id: "clip:A",
      kind: "clip",
      dependsOn: ["clip:A"],
      dependents: [],
      clip: makeClipRef("A", 0, 5000, 0, 8000),
    };

    const graph = buildRenderGraph([node]);
    assert.equal(graph.hasCycles, true);
    assert.ok(graph.cycleNodes.includes("clip:A"));
  });

  test("mutual cycle detected", () => {
    // A depends on B, B depends on A
    const nodeA: ReturnType<typeof clipNode> = {
      id: "clip:A",
      kind: "clip",
      dependsOn: ["clip:B"],
      dependents: [],
      clip: makeClipRef("A", 0, 5000, 0, 8000),
    };
    const nodeB: ReturnType<typeof clipNode> = {
      id: "clip:B",
      kind: "clip",
      dependsOn: ["clip:A"],
      dependents: [],
      clip: makeClipRef("B", 5000, 10000, 2000, 12000),
    };

    const graph = buildRenderGraph([nodeA, nodeB]);
    assert.equal(graph.hasCycles, true);
    assert.ok(graph.cycleNodes.includes("clip:A"));
    assert.ok(graph.cycleNodes.includes("clip:B"));
  });

  test("3-node cycle detected", () => {
    const nodeA: ReturnType<typeof clipNode> = {
      id: "clip:A",
      kind: "clip",
      dependsOn: ["clip:C"],
      dependents: [],
      clip: makeClipRef("A", 0, 5000, 0, 8000),
    };
    const nodeB: ReturnType<typeof clipNode> = {
      id: "clip:B",
      kind: "clip",
      dependsOn: ["clip:A"],
      dependents: [],
      clip: makeClipRef("B", 5000, 10000, 2000, 12000),
    };
    const nodeC: ReturnType<typeof clipNode> = {
      id: "clip:C",
      kind: "clip",
      dependsOn: ["clip:B"],
      dependents: [],
      clip: makeClipRef("C", 10000, 15000, 3000, 18000),
    };

    const graph = buildRenderGraph([nodeA, nodeB, nodeC]);
    assert.equal(graph.hasCycles, true);
    assert.equal(graph.cycleNodes.length, 3);
  });

  test("cycle in subset: non-cycle nodes still sorted", () => {
    const nodeA: ReturnType<typeof clipNode> = {
      id: "clip:A",
      kind: "clip",
      dependsOn: ["clip:B"],
      dependents: [],
      clip: makeClipRef("A", 0, 5000, 0, 8000),
    };
    const nodeB: ReturnType<typeof clipNode> = {
      id: "clip:B",
      kind: "clip",
      dependsOn: ["clip:A"],
      dependents: [],
      clip: makeClipRef("B", 5000, 10000, 2000, 12000),
    };
    const nodeC = clipNode(makeClipRef("C", 10000, 15000, 3000, 18000));

    const graph = buildRenderGraph([nodeA, nodeB, nodeC]);
    assert.equal(graph.hasCycles, true);
    // C should still be sorted even though A and B are in a cycle
    assert.ok(graph.sorted.includes("clip:C"), "C is sorted");
  });
});

// ── Topological Sort Tests ──────────────────────────────────────

describe("topological sort", () => {
  test("linear dependency chain: correct order", () => {
    // A → B → C (C depends on B depends on A)
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const clipB = makeClipRef("B", 5000, 10000, 2000, 12000);
    const clipC = makeClipRef("C", 10000, 15000, 3000, 18000);
    const t1 = makeTransitionRef("T1", "A", "B");
    const t2 = makeTransitionRef("T2", "B", "C");
    const out = outputNode(["clip:A", "trans:T1", "clip:B", "trans:T2", "clip:C"]);

    const graph = buildRenderGraph([
      clipNode(clipA),
      clipNode(clipB, ["clip:A"]),
      clipNode(clipC, ["clip:B"]),
      transitionNode(t1, "A", "B"),
      transitionNode(t2, "B", "C"),
      out,
    ]);

    assert.equal(graph.hasCycles, false);

    // Verify ordering constraints
    const order = graph.sorted;
    const idx = (id: string) => order.indexOf(id);
    assert.ok(idx("clip:A") < idx("trans:T1"), "A before T1");
    assert.ok(idx("clip:B") < idx("trans:T1"), "B before T1");
    assert.ok(idx("clip:B") < idx("trans:T2"), "B before T2");
    assert.ok(idx("clip:C") < idx("trans:T2"), "C before T2");
    assert.ok(idx("trans:T1") < idx("output"), "T1 before output");
    assert.ok(idx("trans:T2") < idx("output"), "T2 before output");
  });

  test("diamond dependency: all valid orderings", () => {
    // A → B, A → C, B → D, C → D
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const clipB = makeClipRef("B", 5000, 10000, 2000, 12000);
    const clipC = makeClipRef("C", 10000, 15000, 3000, 18000);
    const clipD = makeClipRef("D", 15000, 20000, 4000, 22000);

    const graph = buildRenderGraph([
      clipNode(clipA),
      clipNode(clipB, ["clip:A"]),
      clipNode(clipC, ["clip:A"]),
      clipNode(clipD, ["clip:B", "clip:C"]),
    ]);

    assert.equal(graph.hasCycles, false);
    const order = graph.sorted;
    const idx = (id: string) => order.indexOf(id);
    assert.ok(idx("clip:A") < idx("clip:B"), "A before B");
    assert.ok(idx("clip:A") < idx("clip:C"), "A before C");
    assert.ok(idx("clip:B") < idx("clip:D"), "B before D");
    assert.ok(idx("clip:C") < idx("clip:D"), "C before D");
  });
});

// ── All Dependencies Tests ──────────────────────────────────────

describe("allDependencies", () => {
  test("no dependencies: empty", () => {
    const clip = makeClipRef("A", 0, 5000, 0, 8000);
    const graph = buildRenderGraph([clipNode(clip)]);
    const deps = allDependencies(graph, "clip:A");
    assert.deepEqual(deps, []);
  });

  test("transitive dependencies included", () => {
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const clipB = makeClipRef("B", 5000, 10000, 2000, 12000);
    const clipC = makeClipRef("C", 10000, 15000, 3000, 18000);

    const graph = buildRenderGraph([
      clipNode(clipA),
      clipNode(clipB, ["clip:A"]),
      clipNode(clipC, ["clip:B"]),
    ]);

    const deps = allDependencies(graph, "clip:C");
    assert.ok(deps.includes("clip:B"), "C depends on B");
    assert.ok(deps.includes("clip:A"), "C transitively depends on A");
    assert.equal(deps.length, 2);
  });
});

// ── Render Order Tests ──────────────────────────────────────────

describe("renderOrder", () => {
  test("returns sorted order for acyclic graph", () => {
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const clipB = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B");

    const graph = buildRenderGraph([
      clipNode(clipA),
      clipNode(clipB),
      transitionNode(t, "A", "B"),
    ]);

    const order = renderOrder(graph);
    assert.equal(order.length, 3);
  });

  test("returns empty for cyclic graph", () => {
    const nodeA: ReturnType<typeof clipNode> = {
      id: "clip:A",
      kind: "clip",
      dependsOn: ["clip:B"],
      dependents: [],
      clip: makeClipRef("A", 0, 5000, 0, 8000),
    };
    const nodeB: ReturnType<typeof clipNode> = {
      id: "clip:B",
      kind: "clip",
      dependsOn: ["clip:A"],
      dependents: [],
      clip: makeClipRef("B", 5000, 10000, 2000, 12000),
    };

    const graph = buildRenderGraph([nodeA, nodeB]);
    const order = renderOrder(graph);
    assert.equal(order.length, 0);
  });
});

// ── Frozen Graph Tests ──────────────────────────────────────────

describe("immutability", () => {
  test("graph is frozen", () => {
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const graph = buildRenderGraph([clipNode(clipA)]);
    assert.ok(Object.isFrozen(graph));
    assert.ok(Object.isFrozen(graph.nodes));
    assert.ok(Object.isFrozen(graph.sorted));
    assert.ok(Object.isFrozen(graph.cycleNodes));
  });

  test("nodeMap and producers are frozen", () => {
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const graph = buildRenderGraph([clipNode(clipA)]);
    assert.ok(Object.isFrozen(graph.nodeMap));
    assert.ok(Object.isFrozen(graph.producers));
  });
});

// ── Complex Real-World Graph Tests ──────────────────────────────

describe("real-world graph", () => {
  test("3 clips with 2 transitions", () => {
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const clipB = makeClipRef("B", 5000, 10000, 2000, 12000);
    const clipC = makeClipRef("C", 10000, 15000, 3000, 18000);
    const t1 = makeTransitionRef("T1", "A", "B");
    const t2 = makeTransitionRef("T2", "B", "C");
    const out = outputNode(["clip:A", "trans:T1", "clip:B", "trans:T2", "clip:C"]);

    const graph = buildRenderGraph([
      clipNode(clipA),
      clipNode(clipB),
      clipNode(clipC),
      transitionNode(t1, "A", "B"),
      transitionNode(t2, "B", "C"),
      out,
    ]);

    assert.equal(graph.hasCycles, false);
    assert.equal(graph.nodes.length, 6);
    assert.equal(graph.sorted.length, 6);

    // All clips before transitions
    const order = graph.sorted;
    const idx = (id: string) => order.indexOf(id);
    assert.ok(idx("clip:A") < idx("trans:T1"));
    assert.ok(idx("clip:B") < idx("trans:T1"));
    assert.ok(idx("clip:B") < idx("trans:T2"));
    assert.ok(idx("clip:C") < idx("trans:T2"));
  });

  test("empty graph", () => {
    const graph = buildRenderGraph([]);
    assert.equal(graph.nodes.length, 0);
    assert.equal(graph.sorted.length, 0);
    assert.equal(graph.hasCycles, false);
  });

  test("single node graph", () => {
    const clip = makeClipRef("A", 0, 5000, 0, 8000);
    const graph = buildRenderGraph([clipNode(clip)]);
    assert.equal(graph.nodes.length, 1);
    assert.equal(graph.sorted.length, 1);
    assert.equal(graph.sorted[0], "clip:A");
  });
});
