/**
 * render/shared/pipeline-instrumentor.ts — Pipeline Audit Checkpoints
 *
 * Replaces 4 overlapping logging systems with structured audit checkpoints.
 * Each checkpoint answers exactly one architectural question.
 *
 * The Pipeline Ledger is the primary diagnostic artifact.
 * Phase logs are supporting evidence.
 *
 * Activation:
 *   window.__PIPELINE_DEBUG__ = true;
 *   // or
 *   PIPELINE_DEBUG=true npm run dev
 */

import type { ExportSnapshot } from "../export/types";
import type { SceneIR, SceneNode, TransitionNode, EffectNode } from "./scene-ir";

// ─── Activation ──────────────────────────────────────────────────────────────

const PIPELINE_DEBUG_ENABLED =
  typeof window !== "undefined" &&
  (window as unknown as Record<string, unknown>).__PIPELINE_DEBUG__ === true;

const ENABLED =
  PIPELINE_DEBUG_ENABLED ||
  (typeof process !== "undefined" && process.env?.PIPELINE_DEBUG === "true");

// ─── Types ───────────────────────────────────────────────────────────────────

export type CheckpointResult = "PASS" | "FAIL" | "SKIP";

export interface ObjectCheckpoint {
  snapshot: CheckpointResult;
  compile: CheckpointResult;
  evaluate: CheckpointResult;
  render: CheckpointResult;
  canvas: CheckpointResult;
  encode: CheckpointResult;
  reason?: string;
}

export interface TrackedObject {
  id: string;
  kind: string;
  label: string;
  parent?: string;
  checkpoints: ObjectCheckpoint;
}

export interface TransitionCheckpointInfo {
  id: string;
  discovered: boolean;
  evaluated: boolean;
  rendererEntered: boolean;
  frameCompleted: boolean;
  failurePoint?: string;
}

export interface IntegritySummary {
  testLabel: string;
  totalObjects: number;
  passed: number;
  failed: number;
  firstFailure?: { id: string; checkpoint: string; reason: string };
}

// ─── Object Registry ─────────────────────────────────────────────────────────

let _objects: TrackedObject[] = [];
let _transitionCheckpoint: TransitionCheckpointInfo | null = null;
let _testLabel: string = "TEST";

function findOrCreate(id: string, kind: string, label: string, parent?: string): TrackedObject {
  let obj = _objects.find((o) => o.id === id);
  if (!obj) {
    obj = {
      id,
      kind,
      label,
      parent,
      checkpoints: {
        snapshot: "FAIL",
        compile: "FAIL",
        evaluate: "FAIL",
        render: "FAIL",
        canvas: "FAIL",
        encode: "FAIL",
      },
    };
    _objects.push(obj);
  } else {
    // Update metadata for existing objects
    obj.kind = kind;
    obj.label = label;
    if (parent !== undefined) obj.parent = parent;
  }
  return obj;
}

// ─── Checkpoint Functions ────────────────────────────────────────────────────

/**
 * Phase 1: Project Snapshot
 * Question: Did the editor state contain the object?
 */
export function checkpointSnapshot(
  snapshot: ExportSnapshot,
  scene?: SceneIR,
): void {
  if (!ENABLED) return;
  _testLabel = "TEST A — Editor → Export";

  // Register all objects from snapshot
  for (const clip of snapshot.clips) {
    if (clip.type === "video" || clip.type === "image") {
      findOrCreate(clip.id, "video", `Clip: ${clip.name || clip.id}`);
      // Register effects on this clip
      for (const effect of clip.appliedEffects) {
        if (effect.enabled) {
          findOrCreate(
            effect.id,
            effect.kind.includes("brightness") ||
            effect.kind.includes("contrast") ||
            effect.kind.includes("saturat") ||
            effect.kind.includes("blur") ||
            effect.kind.includes("hue-rotate") ||
            effect.kind.includes("grayscale") ||
            effect.kind.includes("sepia") ||
            effect.kind.includes("drop-shadow") ||
            effect.kind.includes("invert")
              ? "css-effect"
              : "gpu-effect",
            `${effect.kind}: ${clip.name || clip.id}`,
            clip.id,
          );
        }
      }
    }
    if (clip.type === "audio") {
      findOrCreate(clip.id, "audio", `Audio: ${clip.name || clip.id}`);
    }
    if (clip.type === "text") {
      findOrCreate(clip.id, "text", `Text: ${clip.name || clip.id}`);
    }
    if (clip.type === "caption") {
      findOrCreate(clip.id, "subtitle", `Subtitle: ${clip.name || clip.id}`);
    }
  }

  // Register transitions
  for (const trans of snapshot.transitions) {
    findOrCreate(trans.id, "transition", `Transition: ${trans.kind} (${trans.outgoingClipId}→${trans.incomingClipId})`);
  }

  // Mark all as snapshot PASS
  for (const obj of _objects) {
    obj.checkpoints.snapshot = "PASS";
  }

  // Count by category for snapshot summary
  const counts = {
    video: _objects.filter((o) => o.kind === "video").length,
    audio: _objects.filter((o) => o.kind === "audio").length,
    "gpu-effect": _objects.filter((o) => o.kind === "gpu-effect").length,
    "css-effect": _objects.filter((o) => o.kind === "css-effect").length,
    transition: _objects.filter((o) => o.kind === "transition").length,
    text: _objects.filter((o) => o.kind === "text").length,
    subtitle: _objects.filter((o) => o.kind === "subtitle").length,
  };

  console.log("");
  console.log("╔══════════════════════════════════════════════╗");
  console.log("║  PHASE 1: PROJECT SNAPSHOT                  ║");
  console.log("╚══════════════════════════════════════════════╝");
  console.log(`  Video Clips     : ${counts.video}`);
  console.log(`  Audio Clips     : ${counts.audio}`);
  console.log(`  GPU Effects     : ${counts["gpu-effect"]}`);
  console.log(`  CSS Effects     : ${counts["css-effect"]}`);
  console.log(`  Transitions     : ${counts.transition}`);
  console.log(`  Text Layers     : ${counts.text}`);
  console.log(`  Subtitle Layers : ${counts.subtitle}`);
  console.log(`  Timeline        : ${snapshot.durationMs}ms @ ${snapshot.fps}fps`);
  console.log(`  Canvas          : ${snapshot.width}x${snapshot.height}`);
  console.log(`  Total Objects   : ${_objects.length}`);
  console.log("");
}

/**
 * Phase 2: Export Compilation
 * Question: Was the object included in the SceneIR?
 */
export function checkpointCompilation(scene: SceneIR): void {
  if (!ENABLED) return;

  console.log("");
  console.log("╔══════════════════════════════════════════════╗");
  console.log("║  PHASE 2: EXPORT COMPILATION                ║");
  console.log("╚══════════════════════════════════════════════╝");

  for (const node of scene.nodes) {
    const obj = _objects.find((o) => o.id === node.id);
    if (obj) {
      obj.checkpoints.compile = "PASS";
      console.log(`  [Compile] ${obj.label} ✓`);
    } else {
      // Node exists in scene but not in snapshot — register it
      const newObj = findOrCreate(node.id, node.kind, `${node.kind}: ${node.id}`);
      newObj.checkpoints.snapshot = "SKIP";
      newObj.checkpoints.compile = "PASS";
      console.log(`  [Compile] ${newObj.label} ✓ (extra node)`);
    }
  }

  // Mark objects that weren't compiled as FAIL
  for (const obj of _objects) {
    if (obj.checkpoints.snapshot === "PASS" && obj.checkpoints.compile === "FAIL") {
      obj.checkpoints.compile = "FAIL";
      obj.checkpoints.reason = "Not in SceneIR";
      console.log(`  [Compile] ${obj.label} ✗ — Not in SceneIR`);
    }
  }

  console.log(`  Total: ${scene.nodes.length} nodes compiled`);
  console.log("");
}

/**
 * Phase 3: Pipeline Graph
 * Question: What is the dependency chain?
 */
export function checkpointPipelineGraph(scene: SceneIR): void {
  if (!ENABLED) return;

  console.log("");
  console.log("╔══════════════════════════════════════════════╗");
  console.log("║  PHASE 3: PIPELINE GRAPH                    ║");
  console.log("╚══════════════════════════════════════════════╝");

  // Group effect nodes by parent clip
  const effectsByParent = new Map<string, SceneNode[]>();
  const standaloneNodes: SceneNode[] = [];

  for (const node of scene.nodes) {
    if (node.kind === "effect") {
      const existing = effectsByParent.get(node.parentClipId) ?? [];
      existing.push(node);
      effectsByParent.set(node.parentClipId, existing);
    } else if (node.kind !== "transition") {
      standaloneNodes.push(node);
    }
  }

  // Print video/audio nodes with their effects
  for (const node of standaloneNodes) {
    if (node.kind === "video") {
      console.log(`  ${node.id} (video)`);
      const effects = effectsByParent.get(node.id) ?? [];
      for (const effect of effects) {
        const effectNode = effect as EffectNode;
        console.log(`    ↓ ${effectNode.id} (${effectNode.effectKind})`);
      }
      console.log(`    ↓ Canvas`);
      console.log(`    ↓ Encoder`);
      console.log("");
    } else if (node.kind === "audio") {
      console.log(`  ${node.id} (audio)`);
      console.log(`    ↓ Audio Encoder`);
      console.log("");
    } else if (node.kind === "caption") {
      console.log(`  ${node.id} (subtitle)`);
      console.log(`    ↓ Renderer`);
      console.log("");
    }
  }

  // Print transitions
  for (const node of scene.nodes) {
    if (node.kind === "transition") {
      const transNode = node as TransitionNode;
      console.log(`  ${transNode.id} (transition)`);
      console.log(`    ↓ ${transNode.outgoingClipId} ←→ ${transNode.incomingClipId}`);
      console.log("");
    }
  }
}

/**
 * Phase 4: Frame Evaluator
 * Question: Was the object evaluated at sample frames?
 */
export function checkpointEvaluation(
  frame: number,
  activeNodeIds: string[],
  scene: SceneIR,
): void {
  if (!ENABLED) return;

  // Mark evaluated objects
  for (const nodeId of activeNodeIds) {
    const obj = _objects.find((o) => o.id === nodeId);
    if (obj && obj.checkpoints.evaluate === "FAIL") {
      obj.checkpoints.evaluate = "PASS";
    }
  }

  // Check transition evaluation
  for (const node of scene.nodes) {
    if (node.kind === "transition") {
      const inActive = activeNodeIds.includes(node.id);
      if (inActive) {
        const obj = _objects.find((o) => o.id === node.id);
        if (obj) obj.checkpoints.evaluate = "PASS";
      }
    }
  }

  const activeLabels = activeNodeIds
    .map((id) => {
      const obj = _objects.find((o) => o.id === id);
      return obj ? obj.label : id;
    })
    .join(", ");

  console.log(`  [Evaluate] Frame ${frame} — ${activeLabels || "(none)"}`);
}

/**
 * Phase 4 summary — called after all sample frames are evaluated.
 */
export function checkpointEvaluationSummary(): void {
  if (!ENABLED) return;

  console.log("");
  console.log("╔══════════════════════════════════════════════╗");
  console.log("║  PHASE 4: FRAME EVALUATION                  ║");
  console.log("╚══════════════════════════════════════════════╝");

  for (const obj of _objects) {
    if (obj.checkpoints.compile === "PASS") {
      const status = obj.checkpoints.evaluate === "PASS" ? "✓" : "✗";
      const reason = obj.checkpoints.evaluate === "FAIL" ? " — Never evaluated" : "";
      console.log(`  [Evaluate] ${obj.label} ${status}${reason}`);
    }
  }
  console.log("");
}

/**
 * Phase 5: Renderer Receipt
 * Question: Did the renderer receive the object?
 */
export function checkpointRendererReceipt(
  receivedNodeIds: string[],
): void {
  if (!ENABLED) return;

  console.log("");
  console.log("╔══════════════════════════════════════════════╗");
  console.log("║  PHASE 5: RENDERER RECEIPT                  ║");
  console.log("╚══════════════════════════════════════════════╝");

  const receivedSet = new Set(receivedNodeIds);

  for (const obj of _objects) {
    if (obj.kind === "audio") continue; // Audio handled separately
    if (obj.checkpoints.compile !== "PASS") continue;

    if (receivedSet.has(obj.id)) {
      obj.checkpoints.render = "PASS";
      console.log(`  [Renderer] ${obj.label} ✓`);
    } else {
      obj.checkpoints.render = "FAIL";
      obj.checkpoints.reason = obj.checkpoints.reason || "Not received by renderer";
      console.log(`  [Renderer] ${obj.label} ✗ — ${obj.checkpoints.reason}`);
    }
  }
  console.log("");
}

/**
 * Phase 6: Canvas Draw
 * Question: Was it actually drawn?
 */
export function checkpointCanvasDraw(
  drawOperations: { drawImage: number; fillText: number; filters: number; composite: number },
): void {
  if (!ENABLED) return;

  console.log("");
  console.log("╔══════════════════════════════════════════════╗");
  console.log("║  PHASE 6: CANVAS DRAW                       ║");
  console.log("╚══════════════════════════════════════════════╝");

  // Mark objects that were drawn as PASS (skip audio — they don't touch canvas)
  for (const obj of _objects) {
    if (obj.kind === "audio") {
      obj.checkpoints.canvas = "SKIP";
      continue;
    }
    if (obj.checkpoints.render === "PASS") {
      obj.checkpoints.canvas = "PASS";
    } else if (obj.checkpoints.render === "FAIL") {
      obj.checkpoints.canvas = "FAIL";
    }
  }

  console.log(`  drawImage  : ${drawOperations.drawImage}`);
  console.log(`  fillText   : ${drawOperations.fillText}`);
  console.log(`  filters    : ${drawOperations.filters}`);
  console.log(`  composite  : ${drawOperations.composite}`);
  console.log("");
}

/**
 * Phase 7: Encoder
 * Question: Was the final canvas encoded?
 */
export function checkpointEncoder(
  frameCount: number,
  firstFrame: number,
  lastFrame: number,
): void {
  if (!ENABLED) return;

  console.log("");
  console.log("╔══════════════════════════════════════════════╗");
  console.log("║  PHASE 7: ENCODER                           ║");
  console.log("╚══════════════════════════════════════════════╝");

  // All objects that made it to canvas get encode PASS (skip audio)
  for (const obj of _objects) {
    if (obj.kind === "audio") {
      obj.checkpoints.encode = "SKIP";
      continue;
    }
    if (obj.checkpoints.canvas === "PASS") {
      obj.checkpoints.encode = "PASS";
    } else if (obj.checkpoints.canvas === "FAIL") {
      obj.checkpoints.encode = "FAIL";
    }
  }

  console.log(`  Frames encoded : ${frameCount}`);
  console.log(`  Frame range    : ${firstFrame} → ${lastFrame}`);
  console.log("");
}

/**
 * Phase 8: Pipeline Ledger
 * The primary diagnostic artifact. One table shows everything.
 */
export function checkpointLedger(): void {
  if (!ENABLED) return;

  console.log("");
  console.log("╔══════════════════════════════════════════════════════════════════════════════════════╗");
  console.log("║                           PIPELINE LEDGER                                          ║");
  console.log("╚══════════════════════════════════════════════════════════════════════════════════════╝");
  console.log("");

  const header = [
    "Object".padEnd(28),
    "Snapshot".padEnd(10),
    "Compile".padEnd(10),
    "Evaluate".padEnd(10),
    "Render".padEnd(10),
    "Canvas".padEnd(10),
    "Encode".padEnd(10),
    "Result",
  ].join("│ ");

  console.log(header);
  console.log("─".repeat(header.length));

  let passed = 0;
  let failed = 0;
  let firstFailure: { id: string; checkpoint: string; reason: string } | undefined;

  for (const obj of _objects) {
    const cp = obj.checkpoints;
    const result =
      cp.encode === "PASS"
        ? "PASS"
        : cp.encode === "SKIP"
          ? "N/A (audio)"
          : cp.render === "FAIL"
            ? cp.reason || "Render Failed"
            : cp.evaluate === "FAIL"
              ? "Never Evaluated"
              : cp.compile === "FAIL"
                ? "Not Compiled"
                : "FAIL";

    const row = [
      obj.label.substring(0, 27).padEnd(28),
      cp.snapshot === "PASS" ? "  ✓     " : "  ✗     ",
      cp.compile === "PASS" ? "  ✓     " : cp.compile === "SKIP" ? "  —     " : "  ✗     ",
      cp.evaluate === "PASS" ? "  ✓     " : "  ✗     ",
      cp.render === "PASS" ? "  ✓     " : cp.render === "SKIP" ? "  —     " : "  ✗     ",
      cp.canvas === "PASS" ? "  ✓     " : cp.canvas === "SKIP" ? "  —     " : "  ✗     ",
      cp.encode === "PASS" ? "  ✓     " : cp.encode === "SKIP" ? "  —     " : "  ✗     ",
      result,
    ].join("│ ");

    console.log(`  ${row}`);

    if (result === "PASS") {
      passed++;
    } else {
      failed++;
      if (!firstFailure) {
        const failCheckpoint =
          cp.compile === "FAIL"
            ? "Compile"
            : cp.evaluate === "FAIL"
              ? "Evaluate"
              : cp.render === "FAIL"
                ? "Render"
                : cp.canvas === "FAIL"
                  ? "Canvas"
                  : "Encode";
        firstFailure = {
          id: obj.id,
          checkpoint: failCheckpoint,
          reason: cp.reason || result,
        };
      }
    }
  }

  console.log("");
  console.log(`  Total: ${_objects.length} objects | Passed: ${passed} | Failed: ${failed}`);

  if (firstFailure) {
    console.log(`  First failure: ${firstFailure.id} at ${firstFailure.checkpoint} — ${firstFailure.reason}`);
  }
  console.log("");
}

/**
 * Transition Checkpoint
 * Four questions only. No flood.
 */
export function checkpointTransition(info: TransitionCheckpointInfo): void {
  if (!ENABLED) return;

  _transitionCheckpoint = info;

  console.log("");
  console.log("╔══════════════════════════════════════════════╗");
  console.log("║  TRANSITION CHECKPOINT                       ║");
  console.log("╚══════════════════════════════════════════════╝");
  console.log(`  Transition       : ${info.id}`);
  console.log(`  Discovered       : ${info.discovered ? "YES" : "NO"}`);
  console.log(`  Evaluated        : ${info.evaluated ? "YES" : "NO"}`);
  console.log(`  Renderer Entered : ${info.rendererEntered ? "YES" : "NO"}`);
  console.log(`  Frame Completed  : ${info.frameCompleted ? "YES" : "NO"}`);

  if (!info.frameCompleted) {
    const failurePoint = !info.discovered
      ? "Discovery"
      : !info.evaluated
        ? "Evaluation"
        : !info.rendererEntered
          ? "Renderer Entry"
          : "Frame Completion";
    console.log(`  FAILURE POINT    : ${failurePoint}`);
  }
  console.log("");
}

/**
 * Render Pipeline Checkpoints (Test B)
 */

export function checkpointRenderSession(config: {
  timelineDuration: number;
  fps: number;
  renderMode: string;
  outputFrames: number;
}): void {
  if (!ENABLED) return;
  _testLabel = "TEST B — Editor → Renderer → Export";

  console.log("");
  console.log("╔══════════════════════════════════════════════╗");
  console.log("║  RENDER PHASE 1: SESSION                    ║");
  console.log("╚══════════════════════════════════════════════╝");
  console.log(`  Timeline Duration : ${config.timelineDuration}ms`);
  console.log(`  FPS               : ${config.fps}`);
  console.log(`  Render Mode       : ${config.renderMode}`);
  console.log(`  Output Frames     : ${config.outputFrames}`);
  console.log("");
}

export function checkpointRenderScheduler(info: {
  frame: number;
  reason: string;
  segmentId?: string;
}): void {
  if (!ENABLED) return;
  console.log(
    `  [Scheduler] Frame=${info.frame} Reason=${info.reason}${info.segmentId ? ` Segment=${info.segmentId}` : ""}`,
  );
}

export function checkpointRenderEvaluation(info: {
  frame: number;
  activeClips: string[];
  transitions: string[];
  effects: string[];
}): void {
  if (!ENABLED) return;
  const parts: string[] = [];
  if (info.activeClips.length > 0) parts.push(`Clips: ${info.activeClips.join(",")}`);
  if (info.transitions.length > 0) parts.push(`Transitions: ${info.transitions.join(",")}`);
  if (info.effects.length > 0) parts.push(`Effects: ${info.effects.join(",")}`);
  console.log(`  [Render:Eval] Frame=${info.frame} — ${parts.join(" | ") || "(none)"}`);
}

export function checkpointRenderFrame(info: {
  frame: number;
  videoDrawn: number;
  effectsApplied: number;
  canvasOps: string;
}): void {
  if (!ENABLED) return;
  console.log(
    `  [Render:Frame] Frame=${info.frame} — Video=${info.videoDrawn} Effects=${info.effectsApplied} Ops=${info.canvasOps}`,
  );
}

export function checkpointRenderCompletion(info: {
  frame: number;
  renderTimeMs: number;
  cacheStatus: string;
  success: boolean;
}): void {
  if (!ENABLED) return;
  console.log(
    `  [Render:Done] Frame=${info.frame} — Time=${info.renderTimeMs.toFixed(1)}ms Cache=${info.cacheStatus} Success=${info.success ? "YES" : "NO"}`,
  );
}

export function checkpointRenderAccounting(info: {
  framesExpected: number;
  framesRendered: number;
  framesSkipped: number;
  firstFailingFrame?: number;
  reason?: string;
}): void {
  if (!ENABLED) return;

  console.log("");
  console.log("╔══════════════════════════════════════════════╗");
  console.log("║  RENDER PHASE 6: ACCOUNTING                 ║");
  console.log("╚══════════════════════════════════════════════╝");
  console.log(`  Frames Expected  : ${info.framesExpected}`);
  console.log(`  Frames Rendered  : ${info.framesRendered}`);
  console.log(`  Frames Skipped   : ${info.framesSkipped}`);
  if (info.firstFailingFrame !== undefined) {
    console.log(`  First Failing    : Frame ${info.firstFailingFrame}`);
  }
  if (info.reason) {
    console.log(`  Reason           : ${info.reason}`);
  }
  console.log("");
}

/**
 * Integrity Summary — final summary after both tests.
 */
export function checkpointIntegritySummary(): IntegritySummary | null {
  if (!ENABLED) return null;

  const passed = _objects.filter((o) => o.checkpoints.encode === "PASS").length;
  const failed = _objects.length - passed;

  let firstFailure: IntegritySummary["firstFailure"];

  for (const obj of _objects) {
    const cp = obj.checkpoints;
    if (cp.encode !== "PASS") {
      const failCheckpoint =
        cp.compile === "FAIL"
          ? "Compile"
          : cp.evaluate === "FAIL"
            ? "Evaluate"
            : cp.render === "FAIL"
              ? "Render"
              : cp.canvas === "FAIL"
                ? "Canvas"
                : "Encode";
      firstFailure = {
        id: obj.id,
        checkpoint: failCheckpoint,
        reason: cp.reason || "FAIL",
      };
      break;
    }
  }

  const summary: IntegritySummary = {
    testLabel: _testLabel,
    totalObjects: _objects.length,
    passed,
    failed,
    firstFailure,
  };

  console.log("");
  console.log("╔══════════════════════════════════════════════╗");
  console.log("║  INTEGRITY SUMMARY                          ║");
  console.log("╚══════════════════════════════════════════════╝");
  console.log(`  Test              : ${summary.testLabel}`);
  console.log(`  Total Objects     : ${summary.totalObjects}`);
  console.log(`  Passed            : ${summary.passed}`);
  console.log(`  Failed            : ${summary.failed}`);

  if (summary.firstFailure) {
    console.log(`  First Failure     : ${summary.firstFailure.id} @ ${summary.firstFailure.checkpoint}`);
    console.log(`  Reason            : ${summary.firstFailure.reason}`);
  } else {
    console.log(`  Verdict           : ALL OBJECTS PASSED`);
  }

  if (_transitionCheckpoint) {
    console.log("");
    console.log(`  Transition        : ${_transitionCheckpoint.id}`);
    console.log(`  Discovered        : ${_transitionCheckpoint.discovered ? "YES" : "NO"}`);
    console.log(`  Evaluated         : ${_transitionCheckpoint.evaluated ? "YES" : "NO"}`);
    console.log(`  Renderer Entered  : ${_transitionCheckpoint.rendererEntered ? "YES" : "NO"}`);
    console.log(`  Frame Completed   : ${_transitionCheckpoint.frameCompleted ? "YES" : "NO"}`);
  }

  console.log("");

  return summary;
}

/**
 * Reset for a new test run.
 */
export function resetInstrumentor(): void {
  _objects = [];
  _transitionCheckpoint = null;
  _testLabel = "TEST";
}

/**
 * Get current objects (for external inspection).
 */
export function getTrackedObjects(): readonly TrackedObject[] {
  return _objects;
}

/**
 * Check if instrumentation is enabled.
 */
export function isInstrumentationEnabled(): boolean {
  return ENABLED;
}

// Expose to window for browser console access
if (typeof window !== "undefined") {
  (window as any).__pipelineInstrumentor = {
    getObjects: () => [..._objects],
    getTransition: () => _transitionCheckpoint,
    reset: resetInstrumentor,
  };
}
