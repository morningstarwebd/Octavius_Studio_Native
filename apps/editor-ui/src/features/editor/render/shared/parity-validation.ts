/**
 * render/shared/parity-validation.ts — Parity validation script
 *
 * Run this to validate parity between Preview and Export.
 * Not a test runner test — just a validation script.
 */

import { evaluateClipAtTime, interpolateKeyframes } from "./preview-evaluation";
import { validateSnapshot } from "./snapshot-validator";
import { generateCapabilityReport } from "./capability-report";
import { createParityDashboard } from "./parity-dashboard";
import type { ExportSnapshot } from "../export/types";
import { SNAPSHOT_VERSION, EVALUATOR_VERSION } from "../export/types";

// ─── Test Helpers ───────────────────────────────────────────────────────────

function createTestSnapshot(): ExportSnapshot {
  return {
    version: SNAPSHOT_VERSION,
    evaluatorVersion: EVALUATOR_VERSION,
    sceneRevision: 0,
    id: "test-project",
    name: "Test Project",
    fps: 30,
    width: 1920,
    height: 1080,
    durationMs: 10000,
    startFrame: 0,
    endFrame: 300,
    totalFrames: 300,
    background: { type: "color", value: "#000000" },
    tracks: [
      {
        id: "track-1",
        type: "video",
        group: "video",
        name: "Video Track",
        order: 0,
        locked: false,
        muted: false,
        hidden: false,
        clipIds: ["clip-1"],
      },
    ],
    clips: [
      {
        id: "clip-1",
        type: "video",
        trackId: "track-1",
        name: "Test Video",
        display: { from: 0, to: 5000 },
        trim: { from: 0, to: 5000 },
        transform: {
          x: 100,
          y: 50,
          scaleX: 1.2,
          scaleY: 1.2,
          rotate: 45,
          opacity: 0.8,
          flipX: false,
          flipY: false,
          anchorX: 0.5,
          anchorY: 0.5,
        },
        details: {
          src: "blob:http://localhost:3000/test-video.mp4",
          width: 1920,
          height: 1080,
          blur: 2,
          brightness: 110,
          contrast: 90,
          saturation: 120,
        },
        appliedEffects: [],
        keyframeIds: [],
      },
    ],
    transitions: [],
    keyframesByClip: {},
    fonts: [],
    globalGrading: { enabled: false, params: {} },
  };
}

// ─── Validation ─────────────────────────────────────────────────────────────

export function runParityValidation(): void {
  console.log("=== Parity Validation ===\n");

  // Test 1: Snapshot Validation
  console.log("1. Snapshot Validation");
  const snapshot = createTestSnapshot();
  const validation = validateSnapshot(snapshot);
  console.log(`   Valid: ${validation.valid}`);
  console.log(`   Structural errors: ${validation.structural.length}`);
  console.log(`   Semantic warnings: ${validation.semantic.length}`);

  // Test 2: Clip Evaluation
  console.log("\n2. Clip Evaluation");
  const clip = snapshot.clips[0];
  const evaluation = evaluateClipAtTime(clip, 1000, snapshot);
  console.log(`   Position: (${evaluation.transform.x}, ${evaluation.transform.y})`);
  console.log(`   Scale: ${evaluation.transform.scaleX}x${evaluation.transform.scaleY}`);
  console.log(`   Rotation: ${evaluation.transform.rotate}°`);
  console.log(`   Opacity: ${evaluation.opacity}`);
  console.log(`   Filter: ${evaluation.filter}`);

  // Test 3: Keyframe Interpolation
  console.log("\n3. Keyframe Interpolation");
  const keyframes = [
    { id: "kf-1", time: 0, value: 0, interpolation: "linear" as const },
    { id: "kf-2", time: 1000, value: 100, interpolation: "linear" as const },
  ];
  console.log(`   t=0: ${interpolateKeyframes(keyframes, 0, 0)}`);
  console.log(`   t=500: ${interpolateKeyframes(keyframes, 500, 0)}`);
  console.log(`   t=1000: ${interpolateKeyframes(keyframes, 1000, 0)}`);

  // Test 4: Capability Report
  console.log("\n4. Capability Report");
  const report = generateCapabilityReport("exportCanvas");
  console.log(`   Backend: ${report.backend}`);
  console.log(`   Guaranteed: ${report.guaranteed.length}`);
  console.log(`   Approximate: ${report.approximate.length}`);
  console.log(`   Unsupported: ${report.unsupported.length}`);
  console.log(`   Estimated parity: ${report.estimatedParity}%`);

  // Test 5: Parity Dashboard
  console.log("\n5. Parity Dashboard");
  const dashboard = createParityDashboard();
  console.log(`   Features: ${dashboard.features.length}`);
  console.log(`   Score: ${dashboard.score}%`);

  console.log("\n=== Validation Complete ===");
}

// Run validation if executed directly
if (typeof window !== "undefined") {
  runParityValidation();
}
