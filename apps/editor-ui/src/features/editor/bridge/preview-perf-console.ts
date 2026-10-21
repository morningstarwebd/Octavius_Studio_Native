/**
 * bridge/preview-perf-console.ts
 *
 * The console half of the preview-performance diagnostics.
 *
 * WHY A SEPARATE MODULE
 * ---------------------
 * The console summary must be callable WITHOUT React — from a script, a
 * test, or a future "capture the current preview performance" tool. So it
 * does not live inside the panel component.
 *
 * WHY THE SAME NUMBERS AS THE PANEL
 * ---------------------------------
 * This writes the very rows the panel renders, through the very same
 * formatter. A reader comparing the panel against the console must not
 * find two different answers to "how long did decode take".
 *
 * ONE LINE PER ROW, `[PV]` PREFIXED
 * ----------------------------------
 * Every line goes through `pvLog`, so it carries the same `[PV]` prefix
 * and the same mute switch as the rest of the preview diagnostics chain.
 */

import { previewDiagEnabled, pvLog } from "./preview-diag";
import { formatPerfSummary } from "./preview-perf-summary";
import type { PerfReport } from "./preview-perf-transport";

/**
 * Print the summary of a performance report — one `[PV]` line per row.
 *
 * Silently does nothing when the preview diagnostics are muted; the panel
 * still renders, the console just stays quiet.
 */
export function printPerfSummary(report: PerfReport): void {
	if (!previewDiagEnabled()) return;
	for (const row of formatPerfSummary(report)) {
		pvLog(`perf ${row.label}: ${row.value}`);
	}
}
