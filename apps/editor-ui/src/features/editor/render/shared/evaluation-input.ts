/**
 * Canonical abstraction for evaluation input.
 *
 * The evaluator reads from this interface, not from ExportSnapshot directly.
 * Both live engine and frozen snapshot implement it.
 */

import type {
  Transform,
  AppliedEffect,
  Clip,
  Track,
  Transition,
} from "@/features/editor/engine/engine-core";
import type {
  ExportSnapshot,
  ExportClip,
  ExportTransition,
  ExportKeyframeTrack,
} from "../export/types";
import type { RevisionToken } from "./revision-token";
import { encodeTransitionParams } from "../../transitions/params";
import { getTransitionDef } from "../../data/video-transitions";

// ─── Core Interfaces ──────────────────────────────────────────────────────

export interface EvaluationInput {
  readonly fps: number;
  readonly width: number;
  readonly height: number;
  readonly background: { readonly type: string; readonly value: string };
  readonly globalGrading: { readonly enabled: boolean; readonly params: Record<string, unknown> };

  getActiveClips(timeMs: number): readonly EvaluableClip[];
  getAllClips(): readonly EvaluableClip[];
  getDuration(): number;
  getTrackOrder(): ReadonlyMap<string, number>;
  getTransitions(): readonly EvaluableTransition[];
  getKeyframes(clipId: string): Record<string, EvaluableKeyframeTrack> | undefined;
  getFonts(): readonly { name: string; postScriptName: string; url?: string }[];

  readonly sceneRevision: RevisionToken;
}

export interface EvaluableClip {
  readonly id: string;
  readonly type: string;
  readonly trackId: string;
  readonly display: { readonly from: number; readonly to: number };
  readonly trim: { readonly from: number; readonly to: number };
  readonly transform: Transform;
  readonly details: Record<string, unknown>;
  readonly appliedEffects: readonly AppliedEffect[];
  readonly mergedClipData?: readonly EvaluableClip[];
}

export interface EvaluableTransition {
  readonly id: string;
  readonly kind: string;
  readonly outgoingClipId: string;
  readonly incomingClipId: string | null;
  readonly durationMs: number;
  readonly alignment: string;
  readonly easing: string;
  readonly params: Record<string, number>;
}

export interface EvaluableKeyframeTrack {
  readonly property: string;
  readonly keyframes: readonly { time: number; value: number | string | boolean; interpolation: string }[];
  readonly defaultValue: number;
}

// ─── Live Engine Implementation ───────────────────────────────────────────

import type { Project } from "@/features/editor/engine/engine-core";

export class LiveEvaluationInput implements EvaluationInput {
  constructor(private project: Project) {}

  get fps() {
    return this.project.sequences[this.project.rootSequenceId]?.fps ?? 30;
  }
  get width() {
    return this.project.sequences[this.project.rootSequenceId]?.canvas?.width ?? 1920;
  }
  get height() {
    return this.project.sequences[this.project.rootSequenceId]?.canvas?.height ?? 1080;
  }
  get background() {
    return this.project.background;
  }
  get globalGrading() {
    return this.project.globalGrading;
  }

  readonly sceneRevision: RevisionToken = {
    scene: 0,
    clips: new Map(),
  };

  getActiveClips(timeMs: number): readonly EvaluableClip[] {
    const clips = Object.values(this.project.clips) as Clip[];
    return clips
      .filter(
        (c): c is Clip =>
          c != null && c.display?.from != null && timeMs >= c.display.from && timeMs < c.display.to,
      )
      .sort((a, b) => (a.display.from ?? 0) - (b.display.from ?? 0));
  }

  getAllClips(): readonly EvaluableClip[] {
    return (Object.values(this.project.clips) as Clip[]).filter(
      (c): c is Clip => c != null,
    );
  }

  getDuration(): number {
    const seq = this.project.sequences[this.project.rootSequenceId];
    return seq?.duration ?? 0;
  }

  getTrackOrder(): ReadonlyMap<string, number> {
    const tracks = (Object.values(this.project.tracks) as Track[]).sort((a, b) => a.order - b.order);
    return new Map(tracks.map((t, i) => [t.id, i]));
  }

  getTransitions(): readonly EvaluableTransition[] {
    // EvaluableTransition.params is the numeric uniform bag (what the
    // evaluator consumes); encode at this boundary so the typed project
    // state never leaks a string into evaluation. See transitions/params.ts.
    return (Object.values(this.project.transitions) as Transition[])
      .filter((t): t is Transition => t != null)
      .map((t) => ({
        ...t,
        params: encodeTransitionParams(getTransitionDef(t.kind), t.params),
      }));
  }

  getKeyframes(clipId: string): Record<string, EvaluableKeyframeTrack> | undefined {
    return this.project.keyframesByClip[clipId] as Record<string, EvaluableKeyframeTrack> | undefined;
  }

  getFonts(): readonly { name: string; postScriptName: string; url?: string }[] {
    return (this.project.fonts ?? []).map((f) => ({
      name: f.name,
      postScriptName: f.postScriptName,
      url: f.url,
    }));
  }
}

// ─── Export Snapshot Implementation ───────────────────────────────────────

export class SnapshotEvaluationInput implements EvaluationInput {
  readonly sceneRevision: RevisionToken;

  constructor(private snapshot: ExportSnapshot) {
    this.sceneRevision = {
      scene: this.snapshot.sceneRevision,
      clips: new Map(),
    };
  }

  get fps() {
    return this.snapshot.fps;
  }
  get width() {
    return this.snapshot.width;
  }
  get height() {
    return this.snapshot.height;
  }
  get background() {
    return this.snapshot.background;
  }
  get globalGrading() {
    return this.snapshot.globalGrading;
  }

  getActiveClips(timeMs: number): readonly EvaluableClip[] {
    return this.snapshot.clips.filter(
      (c) => timeMs >= c.display.from && timeMs < c.display.to,
    );
  }

  getAllClips(): readonly EvaluableClip[] {
    return this.snapshot.clips;
  }

  getDuration(): number {
    return this.snapshot.durationMs;
  }

  getTrackOrder(): ReadonlyMap<string, number> {
    return new Map(this.snapshot.tracks.map((t, i) => [t.id, i]));
  }

  getTransitions(): readonly EvaluableTransition[] {
    // Snapshot params are the typed project bag; the evaluator consumes the
    // numeric uniform bag.
    return this.snapshot.transitions.map((t) => ({
      ...t,
      params: encodeTransitionParams(getTransitionDef(t.kind), t.params),
    }));
  }

  getKeyframes(clipId: string): Record<string, EvaluableKeyframeTrack> | undefined {
    return this.snapshot.keyframesByClip[clipId] as Record<string, EvaluableKeyframeTrack> | undefined;
  }

  getFonts(): readonly { name: string; postScriptName: string; url?: string }[] {
    return this.snapshot.fonts;
  }
}
