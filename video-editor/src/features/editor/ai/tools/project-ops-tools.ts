import { tool, zodSchema } from "ai";
import { z } from "zod";
import { startExport } from "../export-bridge";
import { requiresApproval } from "./approval-policy";

export function buildProjectOpsTools() {
  return {
    export_video: tool({
      description:
        "Render the current project to an MP4 video. This runs the same export flow the user triggers from the editor's Export button (a progress modal appears). Destructive-ish / long-running, so it requires approval. backend defaults to 'browser'.",
      inputSchema: zodSchema(z.object({ backend: z.enum(["native", "browser"]).optional() })),
      needsApproval: requiresApproval("export_video"),
      execute: async ({ backend }) => {
        const res = await startExport({ backend: backend ?? "browser" });
        if (!res.ok) return { ok: false, error: res.error ?? "Export failed." };
        return { ok: true, verified: true, url: res.url ?? null, exported: true };
      },
    }),
  };
}
