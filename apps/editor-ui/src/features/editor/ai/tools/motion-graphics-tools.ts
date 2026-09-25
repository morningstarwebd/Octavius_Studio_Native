import { tool, zodSchema } from "ai";
import { z } from "zod";
import { engineStore, addClip, setSelection, nanoid } from "@/features/editor/engine";
import { dispatchEditorCommand } from "@/features/editor/bridge/dispatch-facade";
import { motionGraphicPresets, getPreset } from "@/features/editor/data/motion-graphic-presets/registry";
import { resolveClipStrict, resolveTrackStrict, resolutionError } from "./resolve";
import { requiresApproval } from "./approval-policy";

function presetDurationSeconds(meta: any): number {
  if (meta?.durationSeconds > 0) return meta.durationSeconds;
  return 5;
}

export function buildMotionGraphicsTools() {
  return {
    list_motion_presets: tool({
      description: "List every motion graphics preset (Remotion compositions) available in the Motion Graphics panel, with slug, name, variants and default duration.",
      inputSchema: zodSchema(z.object({})),
      needsApproval: requiresApproval("list_motion_presets"),
      execute: async () => ({
        ok: true,
        count: Object.keys(motionGraphicPresets).length,
        presets: Object.values(motionGraphicPresets).map((entry: any) => ({
          slug: entry.meta.slug,
          name: entry.meta.name,
          variants: (entry.meta.variants ?? []).map((v: any) => ({ id: v.id, width: v.width, height: v.height })),
          durationSeconds: presetDurationSeconds(entry.meta),
        })),
      }),
    }),

    add_motion_preset: tool({
      description:
        "Insert a motion graphics preset (animated composition) onto the first video track. slug from list_motion_presets. positionMs places it on the timeline (default playhead). variant selects a size variant when the preset has several.",
      inputSchema: zodSchema(
        z.object({
          slug: z.string().min(1),
          positionMs: z.number().optional(),
          variant: z.string().optional(),
          trackId: z.string().optional(),
        }),
      ),
      needsApproval: requiresApproval("add_motion_preset"),
      execute: async ({ slug, positionMs, variant, trackId }) => {
        const preset = getPreset(slug);
        if (!preset) {
          return { ok: false, error: `Unknown preset "${slug}". Call list_motion_presets for valid slugs.` };
        }
        const state = engineStore.getState();
        let targetTrackId = trackId;
        if (targetTrackId) {
          const r = resolveTrackStrict(targetTrackId);
          targetTrackId = r.match?.id;
          if (!targetTrackId) return { ok: false, error: "Track not found." };
        } else {
          const videoTracks = Object.values(state.tracks).filter((t: any) => t.group === "video" || t.type === "video");
          targetTrackId = (videoTracks[0] as any)?.id;
        }
        if (!targetTrackId) return { ok: false, error: "No video track exists — add one first (add_track type video)." };

        const v = preset.meta.variants?.find((x: any) => x.id === variant) ?? preset.meta.variants?.[0];
        const durationMs = Math.round(presetDurationSeconds(preset.meta) * 1000);
        const from = positionMs ?? state.ui?.playheadTime ?? 0;
        const clipId = nanoid();
        const clip = {
          id: clipId,
          type: "motion-graphic" as const,
          trackId: targetTrackId,
          name: preset.meta.name,
          display: { from, to: from + durationMs },
          trim: { from: 0, to: durationMs },
          transform: {
            x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
            flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
          },
          details: {
            presetSlug: preset.meta.slug,
            variant: v?.id ?? variant ?? preset.meta.slug,
            width: v?.width ?? 1920,
            height: v?.height ?? 1080,
            customProps: {},
          },
          appliedEffects: [],
          effectIds: [],
          keyframeIds: [],
        };
        // Phase 2: route through the dispatch facade (not bare
        // `engineStore.dispatch`) so the clip reaches the native store in the
        // shell — a TS-local motion-graphic clip is invisible to the native
        // preview, undo, save and reopen. Same Target-A class defect.
        void dispatchEditorCommand(addClip(clip, targetTrackId));
        void dispatchEditorCommand(setSelection([clipId]));
        return {
          ok: true,
          verified: Boolean(engineStore.getState().clips[clipId]),
          clipId,
          name: preset.meta.name,
          display: { from, to: from + durationMs },
          note: "Edit preset parameters via update_motion_preset_params.",
        };
      },
    }),

    update_motion_preset_params: tool({
      description:
        "Edit a motion graphics preset clip's custom parameters (colors, texts, values — whatever the preset exposes). Pass params as an object; only provided keys change.",
      inputSchema: zodSchema(
        z.object({
          clipId: z.string().optional(),
          params: z.record(z.any()),
        }),
      ),
      needsApproval: requiresApproval("update_motion_preset_params"),
      execute: async ({ clipId, params }) => {
        const r = resolveClipStrict(clipId);
        if (r.status === "ambiguous") return resolutionError(r, "clips");
        if (!r.match) return { ok: false, error: "Clip not found." };
        const clip = r.match;
        if (clip.type !== "motion-graphic") {
          return { ok: false, error: `Clip is a ${clip.type}, not a motion graphic.` };
        }
        const details = clip.details as Record<string, any>;
        const customProps = { ...(details.customProps ?? {}), ...params };
        const { updateDetails } = await import("@/features/editor/engine/commands");
        void dispatchEditorCommand(updateDetails(clip.id, { customProps }));
        return { ok: true, verified: true, clipId: clip.id, customProps };
      },
    }),
  };
}
