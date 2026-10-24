import {
  computeTransitionOverlap,
  type TransitionOverlap,
} from "../../engine/transition-overlap";
import {
  transitionIntervalMs,
  type Transition,
  type TransitionPlacement,
  type TransitionSource,
} from "../../engine/engine-core";

export type RendererPath = "live" | "cached";
export type SourceType = "DOM" | "OFFSCREEN" | "BLACK" | "NONE";
export type MotionState = "ADVANCING" | "STALLED" | "FROZEN";
export type SyncState = "ON_TIME" | "LATE" | "AHEAD";

export interface SourceStats {
  domSelections: number;
  offscreenSelections: number;
  nullSelections: number;
  advancingFrames: number;
  stalledFrames: number;
  frozenFrames: number;
  onTimeFrames: number;
  lateFrames: number;
  aheadFrames: number;
  firstStalledFrame: number | null;
  firstFrozenFrame: number | null;
  firstOffscreenFrame: number | null;
}

export const EMPTY_SOURCE_STATS: Readonly<SourceStats> = Object.freeze({
  domSelections: 0,
  offscreenSelections: 0,
  nullSelections: 0,
  advancingFrames: 0,
  stalledFrames: 0,
  frozenFrames: 0,
  onTimeFrames: 0,
  lateFrames: 0,
  aheadFrames: 0,
  firstStalledFrame: null,
  firstFrozenFrame: null,
  firstOffscreenFrame: null,
});

export function createEmptySourceStats(): SourceStats {
  return { ...EMPTY_SOURCE_STATS };
}

export interface BoundaryProbe {
  frame: number;
  timeMs: number;
  phase: "PRE" | "AT" | "POST";
  outSource: string;
  inSource: string;
  outElTime: number;
  inElTime: number;
  outExpectedTime: number;
  inExpectedTime: number;
  outDriftMs: number;
  inDriftMs: number;
  progress: number;
  outHash: number;
  inHash: number;
}

export interface WebGLTransitionCompositorProps {
  timeMs: number;
  rendererPath: RendererPath;
  onFirstFrame?: () => void;
  transitionId: string;
  placement: TransitionPlacement;
  outgoingSource: TransitionSource;
  incomingSource: TransitionSource;
  holdAtEnd?: boolean;
  onBoundaryFrameReady?: () => void;
}

export function getClipSrc(clipId: string, clips: { id: string; details: Record<string, unknown> }[]): string | null {
  const clip = clips.find((c) => c.id === clipId);
  if (!clip) return null;
  return (clip.details?.src as string) || null;
}

export function buildTransitionOverlap(
  placement: TransitionPlacement,
  transition: Pick<Transition, "alignment" | "durationMs">,
  outgoing: TransitionSource & { type: "clip" },
  incoming: (TransitionSource & { type: "clip" }) | null,
): TransitionOverlap | null {
  const alignment = transition.alignment ?? "center";

  if (placement === "BETWEEN") {
    if (!incoming) return null;
    return computeTransitionOverlap(
      alignment,
      transition.durationMs,
      outgoing.clip.display.to,
      outgoing.clip,
      incoming.clip,
    );
  }

  const interval = transitionIntervalMs(
    placement,
    alignment,
    transition.durationMs,
    outgoing.clip as any,
  );
  const presentationWindow = { start: interval.start, end: interval.end };
  return {
    presentationWindow,
    renderWindow: {
      status: "renderable" as const,
      start: interval.start,
      end: interval.end,
      duration: transition.durationMs,
    },
    handles: { left: transition.durationMs, right: transition.durationMs },
    requestedDuration: transition.durationMs,
    cut: placement === "OUT" ? outgoing.clip.display.to : outgoing.clip.display.from,
    isActive(time: number): boolean {
      return time >= presentationWindow.start && time <= presentationWindow.end;
    },
  };
}
