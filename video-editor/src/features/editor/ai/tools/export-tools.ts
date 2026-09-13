import { tool, zodSchema } from "ai";
import { z } from "zod";
import { startExport } from "../export-bridge";
import { requiresApproval } from "./approval-policy";

export function buildExportTools() {
  return {
    export_connector_package: tool({
      description:
        "Export the project as an interchange package for Premiere Pro or DaVinci Resolve (XML + media ZIP). Opens the same flow as File > Export > Octavius → Premiere/Resolve. The user gets a download prompt; media relinking happens inside the target NLE.",
      inputSchema: zodSchema(
        z.object({
          destination: z.enum(["premiere", "resolve"]),
        }),
      ),
      needsApproval: requiresApproval("export_connector_package"),
      execute: async ({ destination }) => {
        // Route through the UI-owned connector modal: the navbar listens for
        // this event and opens the real ConnectorExportModal (same flow the
        // File > Export menu uses), so the user sees progress and downloads.
        if (typeof window !== "undefined") {
          window.dispatchEvent(
            new CustomEvent("opentconnectorexport", { detail: { destination } }),
          );
          return {
            ok: true,
            verified: true,
            destination,
            note: "Export dialog opened — confirm in the dialog to build the package.",
          };
        }
        return { ok: false, error: "Connector export requires the editor UI." };
      },
    }),

    set_export_quality: tool({
      description:
        "Open the MP4 export flow with a preferred engine backend (native runtime or browser). The user confirms in the export dialog.",
      inputSchema: zodSchema(
        z.object({
          backend: z.enum(["native", "browser"]).optional(),
        }),
      ),
      needsApproval: requiresApproval("set_export_quality"),
      execute: async ({ backend }) => {
        const res = await startExport({ backend });
        return res.ok
          ? { ok: true, verified: true, url: res.url, backend }
          : { ok: false, error: res.error ?? "Export could not start." };
      },
    }),
  };
}
