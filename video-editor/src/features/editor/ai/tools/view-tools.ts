import { tool, zodSchema } from "ai";
import { z } from "zod";
import { engineStore } from "@/features/editor/engine";
import { setZoom, setScroll } from "@/features/editor/engine/commands";
import { requiresApproval } from "./approval-policy";

export function buildViewTools() {
  return {
    set_zoom: tool({
      description:
        "Set the timeline zoom level (pixels per second). Pass zoom directly, or fit:true to zoom-to-fit the whole timeline. Higher zoom = more detail.",
      inputSchema: zodSchema(z.object({ zoom: z.number().positive().optional(), fit: z.boolean().optional() })),
      needsApproval: requiresApproval("set_zoom"),
      execute: async ({ zoom, fit }) => {
        let target = zoom;
        if (fit) {
          const s = engineStore.getState() as any;
          const seq = s.sequences?.[s.rootSequenceId];
          const durationMs = seq?.duration ?? 0;
          const width = (s.ui?.timelineWidth as number) ?? 1200;
          target = durationMs > 0 ? width / durationMs : 1;
        }
        if (!target || target <= 0) return { ok: false, error: "No zoom or fit duration available." };
        engineStore.dispatch(setZoom(target));
        return { ok: true, verified: engineStore.getState().ui?.zoom === target, zoom: target };
      },
    }),

    set_scroll: tool({
      description: "Pan the timeline view horizontally/vertically (in pixels).",
      inputSchema: zodSchema(z.object({ x: z.number().optional(), y: z.number().optional() })),
      needsApproval: requiresApproval("set_scroll"),
      execute: async ({ x, y }) => {
        engineStore.dispatch(setScroll(x, y));
        const ui = engineStore.getState().ui;
        return { ok: true, verified: true, scroll: { x: ui?.scrollX ?? 0, y: ui?.scrollY ?? 0 } };
      },
    }),
  };
}
