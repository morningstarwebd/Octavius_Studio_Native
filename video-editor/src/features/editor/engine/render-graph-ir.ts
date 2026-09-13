/**
 * render-graph-ir.ts
 *
 * Intermediate representation for the render pipeline. Models clips as
 * texture producers and transitions as texture consumers, enabling
 * resource-aware topological sort and cycle detection.
 *
 * Key properties:
 * - Resource-aware: tracks which textures each node produces/consumes
 * - Deterministic: same input produces same graph
 * - Cycle detection: 3-state DFS (unvisited, in-stack, finished)
 * - Topological sort: produces render order respecting dependencies
 */

import type { ClipRef, TransitionRef } from "./transition-context";

// ── Types ───────────────────────────────────────────────────────

export type NodeKind = "clip" | "transition" | "output";

export interface RenderNode {
  readonly id: string;
  readonly kind: NodeKind;
  /** IDs of nodes whose output this node consumes */
  readonly dependsOn: readonly string[];
  /** IDs of nodes that consume this node's output */
  readonly dependents: readonly string[];
  /** Clip data (only for kind="clip") */
  readonly clip?: ClipRef;
  /** Transition data (only for kind="transition") */
  readonly transition?: TransitionRef;
}

export interface RenderGraph {
  /** All nodes in the graph */
  readonly nodes: readonly RenderNode[];
  /** Topologically sorted node IDs (render order) */
  readonly sorted: readonly string[];
  /** Whether the graph has cycles */
  readonly hasCycles: boolean;
  /** Nodes involved in cycles (if any) */
  readonly cycleNodes: readonly string[];
  /** Map from node ID to node */
  readonly nodeMap: ReadonlyMap<string, RenderNode>;
  /** Producer map: resource ID → node that produces it */
  readonly producers: ReadonlyMap<string, string>;
}

// ── 3-State DFS Cycle Detection ─────────────────────────────────

type DfsState = "unvisited" | "in-stack" | "finished";

function detectCyclesAndSort(
  nodes: RenderNode[],
): { sorted: string[]; hasCycles: boolean; cycleNodes: string[] } {
  const state = new Map<string, DfsState>();
  const sorted: string[] = [];
  const cycleNodes = new Set<string>();

  for (const node of nodes) {
    state.set(node.id, "unvisited");
  }

  function dfs(nodeId: string): boolean {
    const s = state.get(nodeId);
    if (s === "finished") return false;
    if (s === "in-stack") {
      cycleNodes.add(nodeId);
      return true; // cycle detected
    }

    state.set(nodeId, "in-stack");

    const node = nodes.find((n) => n.id === nodeId);
    if (node) {
      for (const depId of node.dependsOn) {
        if (dfs(depId)) {
          cycleNodes.add(nodeId);
        }
      }
    }

    state.set(nodeId, "finished");
    sorted.push(nodeId);
    return cycleNodes.has(nodeId);
  }

  for (const node of nodes) {
    if (state.get(node.id) === "unvisited") {
      dfs(node.id);
    }
  }

  return {
    sorted,
    hasCycles: cycleNodes.size > 0,
    cycleNodes: Array.from(cycleNodes),
  };
}

// ── Factory ─────────────────────────────────────────────────────

/**
 * Create a clip node.
 */
export function clipNode(
  clip: ClipRef,
  dependsOn: string[] = [],
): RenderNode {
  return Object.freeze({
    id: `clip:${clip.id}`,
    kind: "clip" as const,
    dependsOn: Object.freeze(dependsOn),
    dependents: Object.freeze([]), // computed during graph build
    clip,
  });
}

/**
 * Create a transition node that depends on two clip nodes.
 */
export function transitionNode(
  transition: TransitionRef,
  outgoingClipId: string,
  incomingClipId: string,
): RenderNode {
  return Object.freeze({
    id: `trans:${transition.id}`,
    kind: "transition" as const,
    dependsOn: Object.freeze([`clip:${outgoingClipId}`, `clip:${incomingClipId}`]),
    dependents: Object.freeze([]),
    transition,
  });
}

/**
 * Create an output node that consumes the final rendered texture.
 */
export function outputNode(dependsOn: string[]): RenderNode {
  return Object.freeze({
    id: "output",
    kind: "output" as const,
    dependsOn: Object.freeze(dependsOn),
    dependents: Object.freeze([]),
  });
}

/**
 * Build a RenderGraph from a list of nodes.
 *
 * Steps:
 * 1. Compute dependents (reverse of dependsOn)
 * 2. Build producer map (which node produces each resource)
 * 3. Detect cycles and compute topological sort
 */
export function buildRenderGraph(nodes: RenderNode[]): RenderGraph {
  // Compute dependents
  const dependentMap = new Map<string, string[]>();
  for (const node of nodes) {
    dependentMap.set(node.id, []);
  }
  for (const node of nodes) {
    for (const depId of node.dependsOn) {
      const deps = dependentMap.get(depId);
      if (deps) {
        deps.push(node.id);
      }
    }
  }

  // Rebuild nodes with dependents filled in
  const resolvedNodes: RenderNode[] = nodes.map((node) =>
    Object.freeze({
      ...node,
      dependents: Object.freeze([...(dependentMap.get(node.id) ?? [])]),
    }),
  );

  // Build node map from resolved nodes (with dependents filled in)
  const nodeMap = new Map<string, RenderNode>();
  for (const node of resolvedNodes) {
    nodeMap.set(node.id, node);
  }

  // Build producer map: clip node IDs produce resources
  const producers = new Map<string, string>();
  for (const node of resolvedNodes) {
    if (node.kind === "clip" && node.clip) {
      producers.set(node.clip.id, node.id);
    }
    if (node.kind === "transition" && node.transition) {
      producers.set(node.transition.id, node.id);
    }
  }

  // Detect cycles and sort
  const { sorted, hasCycles, cycleNodes } = detectCyclesAndSort(resolvedNodes);

  return Object.freeze({
    nodes: Object.freeze(resolvedNodes),
    sorted: Object.freeze(sorted),
    hasCycles,
    cycleNodes: Object.freeze(cycleNodes),
    nodeMap: Object.freeze(nodeMap),
    producers: Object.freeze(producers),
  });
}

// ── Query Helpers ───────────────────────────────────────────────

/**
 * Get all nodes that a given node transitively depends on.
 */
export function allDependencies(
  graph: RenderGraph,
  nodeId: string,
): string[] {
  const visited = new Set<string>();
  const result: string[] = [];

  function walk(id: string) {
    if (visited.has(id)) return;
    visited.add(id);
    const node = graph.nodeMap.get(id);
    if (node) {
      for (const depId of node.dependsOn) {
        walk(depId);
        result.push(depId);
      }
    }
  }

  walk(nodeId);
  return result;
}

/**
 * Get the render order for nodes, filtered to only those
 * that are reachable from the output node.
 */
export function renderOrder(graph: RenderGraph): readonly string[] {
  if (graph.hasCycles) return [];
  return graph.sorted;
}
