import { engineStore } from "@/features/editor/engine";
/**
 * Visual verification tools — the agent's eyes.
 * inspect_frame captures the live preview at a time and (when the configured
 * model is vision-capable) queues it so the model receives the actual image in
 * the next turn. Vision is NEVER mandatory: with a non-vision model the tool
 * degrades with an explicit, actionable message.
 */
import { tool, zodSchema } from "ai";
import { z } from "zod";
import { captureFrameAt, useVisionQueue } from "../runtime/frame-capture";
import {
	getModelCapabilities,
	visionUnavailableMessage,
} from "../runtime/model-capabilities";
import { getAIConnection } from "../store/ai-store";
import { requiresApproval } from "./approval-policy";

export function buildVisualTools() {
	return {
		inspect_frame: tool({
			description:
				"Visually inspect the preview at a time (ms; default = current playhead). Captures the ACTUAL rendered frame and shows it to you so you can check text clipping, readability, composition, mask coverage or animation state. REQUIRES a vision-capable model — with a non-vision model this returns an explicit error instead of an image.",
			inputSchema: zodSchema(
				z.object({
					timeMs: z.number().optional(),
					question: z
						.string()
						.default(
							"Analyze this video frame: readability, composition, clipping, visual issues.",
						),
				}),
			),
			needsApproval: requiresApproval("inspect_frame"),
			execute: async ({ timeMs, question }) => {
				const cfg = getAIConnection();
				const caps = getModelCapabilities(cfg?.model);
				if (!caps.vision) {
					return {
						ok: false,
						error: visionUnavailableMessage(cfg?.model),
						note: "All non-visual tools remain available. Switch models via /model to enable frame inspection.",
					};
				}
				try {
					const captured = await captureFrameAt(timeMs, question);
					return {
						ok: true,
						frameId: captured.frameId,
						timeMs: captured.timeMs,
						source: captured.source,
						visionPending: true,
						note: `Frame ${captured.frameId} captured at ${Math.round(captured.timeMs)}ms from the ${captured.source === "composition" ? "full composition" : "video layer"}. It will be delivered to you as an image in the next turn — analyze it against the question: "${question}"`,
					};
				} catch (err) {
					return {
						ok: false,
						error: err instanceof Error ? err.message : String(err),
					};
				}
			},
		}),

		get_vision_status: tool({
			description:
				"Check whether the current model supports vision and whether any captured frames are pending analysis.",
			inputSchema: zodSchema(z.object({})),
			needsApproval: requiresApproval("get_vision_status"),
			execute: async () => {
				const cfg = getAIConnection();
				const caps = getModelCapabilities(cfg?.model);
				return {
					ok: true,
					model: cfg?.model ?? null,
					visionCapable: caps.vision,
					contextWindow: caps.contextWindow,
					pendingFrames: useVisionQueue
						.getState()
						.frames.map((f) => ({ id: f.id, timeMs: f.timeMs })),
					playheadMs: (engineStore.getState() as any).ui?.playheadTime ?? 0,
				};
			},
		}),
	};
}
