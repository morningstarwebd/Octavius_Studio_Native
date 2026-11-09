/**
 * scripts/w1-snapshot-codec.ts — snake_case (native wire) ↔ camelCase (browser
 * ExportSnapshot) conversion for the W-1 parity harness. Single source of truth
 * shared by the browser producer and debug tooling.
 */
import type { ExportSnapshot, ExportClip } from "../src/features/editor/render/export/types";
import { getFamily } from "../src/features/editor/transitions/family-map";
import { resolveUniformBag } from "../src/features/editor/transitions/params";
import { getTransitionDef } from "../src/features/editor/data/video-transitions";
import { TRANSITION_DEFAULT_UNIFORMS } from "../src/features/editor/transitions/uniform-defaults";

function rustClipToBrowser(raw: Record<string, unknown>): ExportClip {
  const t = (raw.transform ?? {}) as Record<string, unknown>;
  const children = (raw.merged_clip_data as Array<Record<string, unknown>> | null) ?? undefined;
  return {
    id: String(raw.id),
    type: String(raw.type) as ExportClip["type"],
    trackId: String(raw.track_id),
    name: String(raw.name ?? ""),
    display: raw.display as ExportClip["display"],
    trim: raw.trim as ExportClip["trim"],
    transform: {
      x: (t.x as number) ?? 0,
      y: (t.y as number) ?? 0,
      scaleX: (t.scale_x as number) ?? 1,
      scaleY: (t.scale_y as number) ?? 1,
      rotate: (t.rotate as number) ?? 0,
      opacity: (t.opacity as number) ?? 1,
      flipX: (t.flip_x as boolean) ?? false,
      flipY: (t.flip_y as boolean) ?? false,
      anchorX: (t.anchor_x as number) ?? 0.5,
      anchorY: (t.anchor_y as number) ?? 0.5,
    },
    details: (raw.details ?? {}) as Record<string, unknown>,
    appliedEffects: (raw.applied_effects ?? []) as ExportClip["appliedEffects"],
    keyframeIds: (raw.keyframe_ids ?? []) as string[],
    sourceFps: (raw.source_fps as number | null | undefined) ?? undefined,
    sourceDuration: (raw.source_duration as number | null | undefined) ?? undefined,
    isMerged: (raw.is_merged as boolean | null | undefined) ?? undefined,
    mergedClipData: children ? children.map((c) => rustClipToBrowser(c)) : undefined,
  };
}

export function rustToBrowser(raw: Record<string, unknown>): ExportSnapshot {
  const kf = raw.keyframes_by_clip as Record<string, Record<string, Record<string, unknown>>>;
  const keyframesByClip: ExportSnapshot["keyframesByClip"] = {};
  for (const [clipId, tracks] of Object.entries(kf ?? {})) {
    keyframesByClip[clipId] = {};
    for (const [prop, track] of Object.entries(tracks ?? {})) {
      keyframesByClip[clipId][prop] = {
        property: String(track.property),
        keyframes: ((track.keyframes ?? []) as Array<Record<string, unknown>>).map((k) => ({
          id: String(k.id),
          time: k.time as number,
          value: k.value as number,
          interpolation: String(k.interpolation) as ExportSnapshot["keyframesByClip"][string][string]["keyframes"][number]["interpolation"],
        })),
        defaultValue: (track.default_value as number) ?? 0,
      };
    }
  }
  return {
    version: raw.version as number,
    evaluatorVersion: raw.evaluator_version as number,
    sceneRevision: raw.scene_revision as number,
    id: String(raw.id),
    name: String(raw.name ?? ""),
    fps: raw.fps as number,
    width: raw.width as number,
    height: raw.height as number,
    durationMs: raw.duration_ms as number,
    startFrame: raw.start_frame as number,
    endFrame: raw.end_frame as number,
    totalFrames: raw.total_frames as number,
    background: raw.background as ExportSnapshot["background"],
    tracks: ((raw.tracks ?? []) as Array<Record<string, unknown>>).map((t) => ({
      id: String(t.id),
      type: t.type as ExportSnapshot["tracks"][number]["type"],
      group: String(t.group ?? "") as ExportSnapshot["tracks"][number]["group"],
      name: String(t.name ?? ""),
      order: (t.order as number) ?? 0,
      locked: (t.locked as boolean) ?? false,
      muted: (t.muted as boolean) ?? false,
      hidden: (t.hidden as boolean) ?? false,
      clipIds: (t.clip_ids ?? []) as string[],
    })),
    clips: ((raw.clips ?? []) as Array<Record<string, unknown>>).map((c) => rustClipToBrowser(c)),
    transitions: ((raw.transitions ?? []) as Array<Record<string, unknown>>).map((tr) => {
      const kind = String(tr.kind);
      const params = (tr.params ?? {}) as Record<string, number>;
      // v2 contract: family/shader/resolvedControls are resolved exactly like
      // the browser writer in render/export/snapshot.ts.
      return {
        id: String(tr.id),
        kind,
        outgoingClipId: String(tr.outgoing_clip_id),
        incomingClipId: (tr.incoming_clip_id as string | null) ?? null,
        durationMs: tr.duration_ms as number,
        alignment: String(tr.alignment) as ExportSnapshot["transitions"][number]["alignment"],
        easing: String(tr.easing) as ExportSnapshot["transitions"][number]["easing"],
        params,
        reverse: (tr.reverse as boolean) ?? false,
        family: getFamily(kind) ?? "",
        shader: kind,
        resolvedControls: resolveUniformBag(getTransitionDef(kind), params, TRANSITION_DEFAULT_UNIFORMS[kind]),
      };
    }),
    keyframesByClip,
    fonts: ((raw.fonts ?? []) as Array<Record<string, unknown>>).map((f) => ({
      name: (f.name as string | undefined) ?? (f.post_script_name as string),
      postScriptName: f.post_script_name as string,
      url: f.url as string | undefined,
    })),
    globalGrading: raw.global_grading as ExportSnapshot["globalGrading"],
  };
}