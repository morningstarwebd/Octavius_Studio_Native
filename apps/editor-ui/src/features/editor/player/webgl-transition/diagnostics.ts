import { isTransitionDebugEnabled } from "../../render/transition-debug";
import { type SourceStats, createEmptySourceStats } from "./types";

export function logBoundaryWindow(
  reason: string,
  transitionId: string,
  timeMs: number,
  overlapEnd: number,
  sourcesReady: boolean,
  hasRendered: boolean,
  entryCountRef: { current: number }
): void {
  if (!isTransitionDebugEnabled()) return;
  const delta = timeMs - overlapEnd;
  if (delta < -100 || delta > 100) return;
  entryCountRef.current++;
  console.log(`[Transition:BOUNDARY-WINDOW] ${transitionId}`, {
    reason,
    entry: entryCountRef.current,
    timeMs: timeMs.toFixed(1),
    overlapEnd: overlapEnd.toFixed(1),
    deltaMs: delta.toFixed(1),
    sourcesReady,
    hasRendered,
  });
}

export function printDiagnosticSummary(
  transitionId: string,
  outgoingClipId: string,
  incomingClipId: string | null,
  totalFrames: number,
  outgoingStats: SourceStats,
  incomingStats: SourceStats,
  outCacheHitCount: number,
  inCacheHitCount: number,
  rendererSwitches: number,
  rendererSwitchFrame: number,
  rendererSwitchTime: number,
  rendererPath: string,
  maxDrift: number
): void {
  if (!isTransitionDebugEnabled() || totalFrames <= 0) return;

  const outCacheHitPercent = (outCacheHitCount / totalFrames) * 100;
  const inCacheHitPercent = (inCacheHitCount / totalFrames) * 100;

  console.log(`---`);
  console.log(`Transition Diagnostic Summary`);
  console.log(`  Transition: ${transitionId}`);
  console.log(`  Clip A: ${outgoingClipId}`);
  console.log(`  Clip B: ${incomingClipId ?? "unknown"}`);
  console.log(``);
  console.log(`  Outgoing Source Selection:`);
  console.log(`    DOM frames: ${outgoingStats.domSelections} / ${totalFrames}`);
  console.log(`    Offscreen frames: ${outgoingStats.offscreenSelections} / ${totalFrames}`);
  console.log(`    Null frames: ${outgoingStats.nullSelections} / ${totalFrames}`);
  console.log(`  Incoming Source Selection:`);
  console.log(`    DOM frames: ${incomingStats.domSelections} / ${totalFrames}`);
  console.log(`    Offscreen frames: ${incomingStats.offscreenSelections} / ${totalFrames}`);
  console.log(`    Null frames: ${incomingStats.nullSelections} / ${totalFrames}`);
  console.log(``);
  console.log(`  Outgoing Source State:`);
  console.log(`    ADVANCING frames: ${outgoingStats.advancingFrames} / ${totalFrames}`);
  console.log(`    STALLED frames: ${outgoingStats.stalledFrames} / ${totalFrames}`);
  console.log(`    FROZEN frames: ${outgoingStats.frozenFrames} / ${totalFrames}`);
  console.log(`  Incoming Source State:`);
  console.log(`    ADVANCING frames: ${incomingStats.advancingFrames} / ${totalFrames}`);
  console.log(`    STALLED frames: ${incomingStats.stalledFrames} / ${totalFrames}`);
  console.log(`    FROZEN frames: ${incomingStats.frozenFrames} / ${totalFrames}`);
  console.log(``);
  console.log(`  Outgoing Sync State:`);
  console.log(`    ON_TIME frames: ${outgoingStats.onTimeFrames} / ${totalFrames}`);
  console.log(`    LATE frames: ${outgoingStats.lateFrames} / ${totalFrames}`);
  console.log(`    AHEAD frames: ${outgoingStats.aheadFrames} / ${totalFrames}`);
  console.log(`  Incoming Sync State:`);
  console.log(`    ON_TIME frames: ${incomingStats.onTimeFrames} / ${totalFrames}`);
  console.log(`    LATE frames: ${incomingStats.lateFrames} / ${totalFrames}`);
  console.log(`    AHEAD frames: ${incomingStats.aheadFrames} / ${totalFrames}`);
  console.log(``);
  console.log(`  First Occurrences:`);
  console.log(`    Outgoing STALLED: frame ${outgoingStats.firstStalledFrame ?? "never"}`);
  console.log(`    Outgoing FROZEN: frame ${outgoingStats.firstFrozenFrame ?? "never"}`);
  console.log(`    Outgoing OFFSCREEN: frame ${outgoingStats.firstOffscreenFrame ?? "never"}`);
  console.log(`    Incoming STALLED: frame ${incomingStats.firstStalledFrame ?? "never"}`);
  console.log(`    Incoming FROZEN: frame ${incomingStats.firstFrozenFrame ?? "never"}`);
  console.log(`    Incoming OFFSCREEN: frame ${incomingStats.firstOffscreenFrame ?? "never"}`);
  console.log(``);
  console.log(`  Cache Reuse:`);
  console.log(`    Outgoing cache hits: ${outCacheHitCount} / ${totalFrames} (${outCacheHitPercent.toFixed(0)}%)`);
  console.log(`    Incoming cache hits: ${inCacheHitCount} / ${totalFrames} (${inCacheHitPercent.toFixed(0)}%)`);
  console.log(``);
  console.log(`  Renderer:`);
  console.log(`    Switches: ${rendererSwitches}`);
  if (rendererSwitchFrame > 0) {
    console.log(`    Switched at frame: ${rendererSwitchFrame}`);
    console.log(`    Timeline at switch: ${rendererSwitchTime.toFixed(3)}s`);
  }
  console.log(`    Final path: ${rendererPath}`);
  console.log(``);
  console.log(`  Drift:`);
  console.log(`    Maximum: ${maxDrift.toFixed(0)}ms`);
  console.log(`---`);
}

export class DiagnosticsTracker {
  public diagnosticFrameCount = 0;
  public outCacheHitCount = 0;
  public inCacheHitCount = 0;
  public maxDrift = 0;
  public outgoingStats: SourceStats = createEmptySourceStats();
  public incomingStats: SourceStats = createEmptySourceStats();
  public rendererSwitches = 0;
  public rendererSwitchFrame = 0;
  public rendererSwitchTime = 0;

  public reset(): void {
    this.diagnosticFrameCount = 0;
    this.outCacheHitCount = 0;
    this.inCacheHitCount = 0;
    this.maxDrift = 0;
    this.outgoingStats = createEmptySourceStats();
    this.incomingStats = createEmptySourceStats();
    this.rendererSwitches = 0;
    this.rendererSwitchFrame = 0;
    this.rendererSwitchTime = 0;
  }
}
