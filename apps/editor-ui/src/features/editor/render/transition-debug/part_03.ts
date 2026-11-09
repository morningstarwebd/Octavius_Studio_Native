// Part 3 of the split module (mechanical; logic unchanged).
import type { FrameAvailabilityState, FrameTiming, StageStats } from "./part_02";
import { PERF_WINDOW_SIZE, computeConsecutiveSpikes, computePercentile, computeVariance, getReadyStateLabel, isSpike } from "./part_02";


export class TransitionPerformanceStats {
  private frameHistory: FrameTiming[] = [];
  private stageStats: Map<string, StageStats> = new Map();
  private transitionId: string = "";
  private kind: string = "";

  startTransition(transitionId: string, kind: string): void {
    this.transitionId = transitionId;
    this.kind = kind;
    this.frameHistory = [];
    this.stageStats.clear();
  }

  recordFrame(timing: FrameTiming): void {
    this.frameHistory.push(timing);
    if (this.frameHistory.length > PERF_WINDOW_SIZE) {
      this.frameHistory.shift();
    }

    // Update per-stage stats
    const stages: [string, number][] = [
      ["resolveOutFind", timing.resolveOutFind],
      ["resolveOutSeek", timing.resolveOutSeek],
      ["resolveInFind", timing.resolveInFind],
      ["resolveInSeek", timing.resolveInSeek],
      ["bakeOut", timing.bakeOut],
      ["bakeIn", timing.bakeIn],
      ["uploadOut", timing.uploadOut],
      ["uploadIn", timing.uploadIn],
      ["shader", timing.shader],
      ["blit", timing.blit],
    ];

    for (const [name, value] of stages) {
      let stats = this.stageStats.get(name);
      if (!stats) {
        stats = {
          values: [],
          p50: 0,
          p95: 0,
          max: 0,
          variance: 0,
          maxConsecutiveSpikes: 0,
          spikeRunStartFrame: 0,
          spikeRunEndFrame: 0,
        };
        this.stageStats.set(name, stats);
      }

      stats.values.push(value);
      if (stats.values.length > PERF_WINDOW_SIZE) {
        stats.values.shift();
      }

      stats.p50 = computePercentile(stats.values, 0.5);
      stats.p95 = computePercentile(stats.values, 0.95);
      stats.max = stats.values.length > 0 ? Math.max(...stats.values) : 0;
      stats.variance = computeVariance(stats.values);

      const spikes = computeConsecutiveSpikes(stats.values, stats);
      stats.maxConsecutiveSpikes = spikes.count;
      stats.spikeRunStartFrame = spikes.start;
      stats.spikeRunEndFrame = spikes.end;
    }
  }

  isSpike(currentMs: number, stageName: string): boolean {
    const stats = this.stageStats.get(stageName);
    if (!stats || stats.values.length < 10) return false;
    return isSpike(currentMs, stats);
  }

  getStats(): Record<string, StageStats> {
    const result: Record<string, StageStats> = {};
    for (const [key, value] of this.stageStats) {
      result[key] = value;
    }
    return result;
  }

  computeFrameAvailability(): FrameAvailabilityState {
    const recent = this.frameHistory.slice(-30); // last 1 second
    const waitingFrames = recent.filter(f => !f.incomingFrameUsable);
    const drifts = recent.map(f => f.incomingDrift);
    const readyStates = recent.map(f => f.incomingReadyState);

    return {
      framesWaiting: waitingFrames.length,
      totalDrift: drifts.reduce((a, b) => a + Math.abs(b), 0),
      maxDrift: Math.max(...drifts.map(d => Math.abs(d))),
      avgDrift: drifts.reduce((a, b) => a + Math.abs(b), 0) / drifts.length,
      avgReadyState: readyStates.reduce((a, b) => a + b, 0) / readyStates.length,
      readyStateLabel: getReadyStateLabel(Math.round(readyStates.reduce((a, b) => a + b, 0) / readyStates.length)),
    };
  }

  findWorstFrame(): { frame: FrameTiming; index: number } | null {
    if (this.frameHistory.length === 0) return null;
    let worst = { frame: this.frameHistory[0], index: 0 };
    for (let i = 1; i < this.frameHistory.length; i++) {
      if (this.frameHistory[i].total > worst.frame.total) {
        worst = { frame: this.frameHistory[i], index: i };
      }
    }
    return worst;
  }

  getBottleneck(): { stage: string; percentage: number } {
    const totals: Record<string, number> = {};
    for (const [name, stats] of this.stageStats) {
      totals[name] = stats.p50; // use p50 as representative
    }
    const totalP50 = Object.values(totals).reduce((a, b) => a + b, 0);
    if (totalP50 === 0) return { stage: "none", percentage: 0 };

    let maxStage = "";
    let maxPct = 0;
    for (const [name, val] of Object.entries(totals)) {
      const pct = (val / totalP50) * 100;
      if (pct > maxPct) {
        maxPct = pct;
        maxStage = name;
      }
    }
    return { stage: maxStage, percentage: maxPct };
  }

  printSummary(overBudgetFrames: number, fps: number): void {
    const worst = this.findWorstFrame();
    const availability = this.computeFrameAvailability();
    const bottleneck = this.getBottleneck();

    console.log(`\n${"═".repeat(80)}`);
    console.log(`[Transition] SUMMARY (${this.kind}, ${this.frameHistory.length} frames)`);
    console.log(`${"═".repeat(80)}`);

    // Header
    const header = [
      "Stage".padEnd(30),
      "avg".padStart(6),
      "p50".padStart(6),
      "p95".padStart(6),
      "max".padStart(6),
      "var".padStart(8),
      "spikes".padStart(7),
      "maxRun".padStart(7),
      "% total".padStart(8),
    ].join(" ");
    console.log(header);
    console.log("─".repeat(80));

    // Compute total p50 for percentages
    let totalP50 = 0;
    for (const stats of this.stageStats.values()) {
      totalP50 += stats.p50;
    }

    // Stage rows
    const stageOrder = [
      "resolveOutFind", "resolveOutSeek",
      "resolveInFind", "resolveInSeek",
      "bakeOut", "bakeIn",
      "uploadOut", "uploadIn",
      "shader", "blit",
    ];
    const stageLabels: Record<string, string> = {
      resolveOutFind: "Resolve Out (Find)",
      resolveOutSeek: "Resolve Out (Seek)",
      resolveInFind: "Resolve In (Find)",
      resolveInSeek: "Resolve In (Seek)",
      bakeOut: "Bake Out",
      bakeIn: "Bake In",
      uploadOut: "Upload Out",
      uploadIn: "Upload In",
      shader: "Shader",
      blit: "Blit",
    };

    for (const stageName of stageOrder) {
      const stats = this.stageStats.get(stageName);
      if (!stats) continue;
      const label = stageLabels[stageName] ?? stageName;
      const avg = stats.values.length > 0
        ? stats.values.reduce((a, b) => a + b, 0) / stats.values.length
        : 0;
      const pct = totalP50 > 0 ? (stats.p50 / totalP50) * 100 : 0;
      const isBottleneck = stageName === bottleneck.stage;

      console.log(
        `${label.padEnd(30)}${avg.toFixed(1).padStart(6)}${stats.p50.toFixed(1).padStart(6)}${stats.p95.toFixed(1).padStart(6)}${stats.max.toFixed(1).padStart(6)}${stats.variance.toFixed(1).padStart(8)}${String(stats.maxConsecutiveSpikes).padStart(7)}${String(stats.maxConsecutiveSpikes).padStart(7)}${pct.toFixed(0).padStart(7)}%${isBottleneck ? "  ← BOTTLENECK" : ""}`
      );
    }

    console.log("─".repeat(80));

    // Totals
    const allTotals = this.frameHistory.map(f => f.total);
    const totalAvg = allTotals.length > 0 ? allTotals.reduce((a, b) => a + b, 0) / allTotals.length : 0;
    const totalP50Val = computePercentile(allTotals, 0.5);
    const totalP95 = computePercentile(allTotals, 0.95);
    const totalMax = allTotals.length > 0 ? Math.max(...allTotals) : 0;
    console.log(
      `${"Total".padEnd(30)}${totalAvg.toFixed(1).padStart(6)}${totalP50Val.toFixed(1).padStart(6)}${totalP95.toFixed(1).padStart(6)}${totalMax.toFixed(1).padStart(6)}`
    );

    console.log(`\nOver-budget frames: ${overBudgetFrames}/${this.frameHistory.length} (${((overBudgetFrames / Math.max(1, this.frameHistory.length)) * 100).toFixed(0)}%)`);

    if (worst) {
      console.log(`Worst frame: ${worst.frame.total.toFixed(1)}ms at progress ${worst.frame.progress.toFixed(2)} (frame ${worst.frame.frameNumber})`);
    }

    // Frame availability
    console.log(`\nIncoming Frame Availability:`);
    console.log(`  Frames waiting: ${availability.framesWaiting}/30`);
    console.log(`  Average drift: ${availability.avgDrift.toFixed(3)}s`);
    console.log(`  Maximum drift: ${availability.maxDrift.toFixed(3)}s`);
    console.log(`  Average readyState: ${availability.readyStateLabel}`);

    // Bottleneck analysis
    console.log(`\nBottleneck analysis:`);
    console.log(`  ${stageLabels[bottleneck.stage] ?? bottleneck.stage} (p50) consumes ${bottleneck.percentage.toFixed(0)}% of frame budget`);

    // Find spike runs
    for (const stageName of stageOrder) {
      const stats = this.stageStats.get(stageName);
      if (stats && stats.maxConsecutiveSpikes >= 3) {
        console.log(`  ${stageLabels[stageName] ?? stageName} has ${stats.maxConsecutiveSpikes} consecutive spikes at frames ${stats.spikeRunStartFrame}-${stats.spikeRunEndFrame}`);
      }
    }

    console.log(`${"═".repeat(80)}\n`);
  }

  reset(): void {
    this.frameHistory = [];
    this.stageStats.clear();
  }
}

export const transitionPerfStats = new TransitionPerformanceStats();

// ─────────────────────────────────────────────────────────────
// VIDEO STATE LOGGING
// ─────────────────────────────────────────────────────────────

export interface VideoStateResult {
  readyState: number;
  readyStateLabel: string;
  currentTime: number;
  expectedTime: number;
  drift: number;
  frameUsable: boolean;
  playbackRate: number;
  paused: boolean;
  seeking: boolean;
  ended: boolean;
}

export function logVideoState(
  label: string,
  video: HTMLVideoElement | null,
  expectedTime: number,
): VideoStateResult {
  const noResult: VideoStateResult = {
    readyState: -1,
    readyStateLabel: "NO_ELEMENT",
    currentTime: 0,
    expectedTime,
    drift: Infinity,
    frameUsable: false,
    playbackRate: 1,
    paused: true,
    seeking: false,
    ended: false,
  };

  if (!video) {
    console.log(`  ${label}: NO ELEMENT`);
    return noResult;
  }

  const readyStateMap: Record<number, string> = {
    0: "HAVE_NOTHING",
    1: "HAVE_METADATA",
    2: "HAVE_CURRENT_DATA",
    3: "HAVE_FUTURE_DATA",
    4: "HAVE_ENOUGH_DATA",
  };

  const drift = expectedTime - video.currentTime;
  const readyStateLabel = readyStateMap[video.readyState] ?? `UNKNOWN(${video.readyState})`;

  // Frame is usable if: readyState >= 2 AND drift is within 1 frame tolerance (assuming 30fps)
  const FRAME_TOLERANCE = 1 / 30;
  const frameUsable = video.readyState >= 2 && Math.abs(drift) <= FRAME_TOLERANCE;

  const result: VideoStateResult = {
    readyState: video.readyState,
    readyStateLabel,
    currentTime: video.currentTime,
    expectedTime,
    drift,
    frameUsable,
    playbackRate: video.playbackRate,
    paused: video.paused,
    seeking: video.seeking,
    ended: video.ended,
  };

  console.log(`  ${label}:`);
  console.log(`    readyState: ${readyStateLabel}`);
  console.log(`    currentTime: ${video.currentTime.toFixed(3)}`);
  console.log(`    expected: ${expectedTime.toFixed(3)}`);
  console.log(`    drift: ${drift.toFixed(3)}`);
  console.log(`    Frame Usable: ${frameUsable ? "YES" : "NO"}`);
  console.log(`    playbackRate: ${video.playbackRate}`);
  console.log(`    paused: ${video.paused}`);
  console.log(`    seeking: ${video.seeking}`);
  console.log(`    ended: ${video.ended}`);

  return result;
}
