/**
 * Bridge that lets an in-browser agent tool trigger project export/render.
 *
 * The export flow lives in the React UI (navbar / download-progress-modal), which
 * owns the export controller and progress modal. The agent tool calls
 * `startExport()` here; the UI registers the real implementation on mount. This
 * keeps the agent on the same code path a user uses — no separate render logic.
 */
export interface ExportOptions {
  backend?: "native" | "browser";
}

type ExportImpl = (opts: ExportOptions) => Promise<{ ok: boolean; url?: string; error?: string }>;

let impl: ExportImpl | null = null;

export function setExportRunner(fn: ExportImpl | null): void {
  impl = fn;
}

export function startExport(opts: ExportOptions = {}): Promise<{ ok: boolean; url?: string; error?: string }> {
  if (!impl) return Promise.resolve({ ok: false, error: "Export is unavailable (the editor UI is not mounted)." });
  return impl(opts);
}
