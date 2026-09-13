import { tool, zodSchema } from "ai";
import { z } from "zod";
import {
  analyzeClipSpeechIslands,
  buildPreviewRegions,
  buildCutPlan,
} from "@/features/editor/engine/silence-detection";
import { applyAutoCutSilence } from "@/features/editor/engine/silence-apply";
import { engineStore } from "@/features/editor/engine";
import { runTranscription } from "../utils/transcribe";
import type { AnalysisMode } from "@/features/editor/engine/silence-types";
import { resolveClipStrict, resolveUploadStrict, getClipSourceUrl, resolveUploadFile, resolutionError } from "./resolve";
import { requiresApproval } from "./approval-policy";

const INTENSITIES = ["conservative", "balanced", "aggressive"] as const;
const LANGS = ["hi", "en", "hinglish"] as const;
const TRANSCRIBE_INTENSITIES = ["light", "medium", "aggressive"] as const;

export function buildAITools() {
  return {
    transcribe_media: tool({
      description:
        "Transcribe a media asset into word-level captions. Identify the asset by fileId or fileName. Set applyToTimeline=true to write captions onto the subtitle track. ROUTING: the AI work runs through the user's configured agent provider when it has an audio transcription endpoint; otherwise it falls back to the caption backend's own pipeline automatically. May take a while for long files.",
      inputSchema: zodSchema(
        z.object({
          fileId: z.string().optional(),
          fileName: z.string().optional(),
          wordsPerLine: z.number().optional(),
          intensity: z.enum(TRANSCRIBE_INTENSITIES).optional(),
          language: z.enum(LANGS).optional(),
          applyToTimeline: z.boolean().optional(),
        }),
      ),
      needsApproval: requiresApproval("transcribe_media"),
      execute: async ({
        fileId,
        fileName,
        wordsPerLine,
        intensity,
        language,
        applyToTimeline,
      }) => {
        const r = resolveUploadStrict(fileId ?? fileName);
        if (r.status === "ambiguous") return resolutionError(r, "media assets");
        if (!r.match) return { ok: false, error: "Media asset not found." };
        const upload = r.match;
        const file = await resolveUploadFile(upload);
        if (!file) {
          return {
            ok: false,
            error:
              "Could not recover a playable file for this asset (it is neither in memory nor persisted in OPFS).",
          };
        }
        const result = await runTranscription(file, upload.id, {
          wordsPerLine,
          intensity,
          language,
          applyToTimeline,
        });
        return {
          ...result,
          mediaId: upload.id,
          persistStatus: upload.persistStatus ?? null,
        };
      },
    }),

    analyze_silence: tool({
      description:
        "Analyze a clip for silent / dead-air regions. Identify the clip by clipId or use the selected clip. Returns the silence gaps and how much time could be removed.",
      inputSchema: zodSchema(
        z.object({
          clipId: z.string().optional(),
          mode: z.enum(INTENSITIES).optional(),
        }),
      ),
      needsApproval: requiresApproval("analyze_silence"),
      execute: async ({ clipId, mode }) => {
        const r = resolveClipStrict(clipId);
        if (r.status === "ambiguous") return resolutionError(r, "clips");
        if (!r.match) return { ok: false, error: "Clip not found." };
        const clip = r.match;
        const sourceUrl = await getClipSourceUrl(clip);
        if (!sourceUrl) {
          return {
            ok: false,
            error: "Could not resolve a playable source URL for this clip.",
          };
        }
        const result = await analyzeClipSpeechIslands(
          clip.id,
          sourceUrl,
          (mode ?? "balanced") as AnalysisMode,
        );
        return {
          ok: true,
          clipId: clip.id,
          totalDurationMs: result.totalDurationMs,
          removableDurationMs: result.removableDurationMs,
          removablePercentage: Math.round(result.removablePercentage),
          gaps: result.gapRegions.map((g) => ({
            startMs: g.startMs,
            endMs: g.endMs,
            type: g.type,
          })),
        };
      },
    }),

    remove_silence: tool({
      description:
        "Remove silent / dead-air regions from a clip by cutting and rippling the timeline. Identify the clip by clipId or use the selected clip. Destructive.",
      inputSchema: zodSchema(
        z.object({
          clipId: z.string().optional(),
          mode: z.enum(INTENSITIES).optional(),
        }),
      ),
      needsApproval: requiresApproval("remove_silence"),
      execute: async ({ clipId, mode }) => {
        const r = resolveClipStrict(clipId);
        if (r.status === "ambiguous") return resolutionError(r, "clips");
        if (!r.match) return { ok: false, error: "Clip not found." };
        const clip = r.match;
        const sourceUrl = await getClipSourceUrl(clip);
        if (!sourceUrl) {
          return {
            ok: false,
            error: "Could not resolve a playable source URL for this clip.",
          };
        }
        const analysis = await analyzeClipSpeechIslands(
          clip.id,
          sourceUrl,
          (mode ?? "balanced") as AnalysisMode,
        );
        const previewRegions = buildPreviewRegions(
          analysis,
          clip.display.from,
          clip.display.to,
        );
        const cutPlan = buildCutPlan(previewRegions, analysis.totalDurationMs);
        // Wrap the multi-cut ripple so the entire silence removal is a single
        // undoable operation.
        engineStore.beginBatch();
        try {
          applyAutoCutSilence(clip as never, cutPlan, engineStore);
        } finally {
          engineStore.endBatch();
        }
        return {
          ok: true,
          clipId: clip.id,
          finalDurationMs: cutPlan.finalDurationMs,
          removedMs: cutPlan.originalDurationMs - cutPlan.finalDurationMs,
          cutCount: cutPlan.cutCount,
        };
      },
    }),
  };
}
