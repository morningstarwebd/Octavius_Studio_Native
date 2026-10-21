"use client";

/**
 * panels/preview-performance-panel.tsx
 *
 * Preview Performance Diagnostics panel.
 *
 * WHAT THIS SHOWS
 * ---------------
 * The native preview pipeline's own attribution of its own slowness:
 * the verdict, the frame budget, the deadline-miss rate, the per-stage
 * timing distribution, and the resource counters that explain WHY a stage
 * is slow (a decoder that restarts every frame, a cache that never hits, a
 * PNG fallback that fires on every frame).
 *
 * WHY IT POLLS
 * ------------
 * The shell owns the samples; there is no push surface for them. One
 * snapshot per second is enough to see a trend and cheap enough to leave
 * running while a session is being diagnosed. The state is LOCAL to this
 * component — the editor tree is never re-rendered by it.
 *
 * WHY IT CANNOT CRASH
 * -------------------
 * Outside the native shell (browser dev, an older shell that predates the
 * command) the command is unavailable. The panel renders an explicit
 * "unavailable" state with the reason instead of throwing: a diagnostics
 * surface that takes the editor down when it cannot measure is worse than
 * no diagnostics surface at all.
 */

import React, {
	useCallback,
	useEffect,
	useMemo,
	useRef,
	useState,
} from "react";
import { previewDiagEnabled, pvLog } from "../bridge/preview-diag";
import {
	type PerfStageRow,
	type PerfSummaryRow,
	formatDurationUs,
	formatPercentMilli,
	formatResourceRows,
	formatStageRows,
} from "../bridge/preview-perf-summary";
import {
	type PerfReport,
	type ResourceSnapshot,
	previewPerfTransport,
} from "../bridge/preview-perf-transport";

// The console half of the same numbers, re-exported so a caller that
// already holds the panel does not have to know a second module exists.
export { printPerfSummary } from "../bridge/preview-perf-console";

/** How often the panel asks the shell for a fresh report. */
const REFRESH_INTERVAL_MS = 1000;

/** Turn anything a rejected promise carries into a readable string. */
function errorMessage(error: unknown): string {
	if (error instanceof Error) return error.message;
	if (typeof error === "string") return error;
	try {
		return JSON.stringify(error);
	} catch {
		return String(error);
	}
}

/**
 * Call a transport leg and ALWAYS get a promise back.
 *
 * A synchronous throw inside a `useEffect` body takes the whole editor
 * tree down. A diagnostics panel that can crash the editor is worse than
 * no diagnostics panel, so every call goes through here.
 */
function toPromise<T>(call: () => Promise<T>): Promise<T> {
	try {
		return call();
	} catch (cause) {
		return Promise.reject(
			cause instanceof Error ? cause : new Error(String(cause)),
		);
	}
}

export function PreviewPerformancePanel(): React.JSX.Element {
	const [report, setReport] = useState<PerfReport | null>(null);
	const [error, setError] = useState<string | null>(null);
	const [exportPath, setExportPath] = useState<string | null>(null);
	const [busy, setBusy] = useState(false);

	// Guards against a slow shell: one snapshot in flight at a time.
	const inflightRef = useRef(false);
	// The last verdict logged, so the console only speaks when it changes.
	const lastVerdictRef = useRef<string | null>(null);
	// The last decoder-window state logged, for the same reason.
	const lastDecoderRef = useRef<string | null>(null);

	const load = useCallback(() => {
		if (inflightRef.current) return;
		inflightRef.current = true;
		toPromise(() => previewPerfTransport.snapshot())
			.then((next) => {
				setReport(next);
				setError(null);
				if (previewDiagEnabled() && lastVerdictRef.current !== next.verdict) {
					lastVerdictRef.current = next.verdict;
					pvLog(
						`perf verdict=${next.verdict} frames=${next.frame_count} ` +
							`misses=${next.deadline_misses} dominant=${next.dominant_stage}`,
					);
				}
				// THE DECODER'S WINDOW STATE, on the console.
				//
				// A transition whose incoming side has no frame shows up here
				// as capacity deferrals (the pool was full) or as a climbing
				// underrun count with a flat window count (the child was
				// positioned past the request). The line is printed only when
				// the numbers MOVE, so it cannot become a per-second flood.
				if (previewDiagEnabled()) {
					const resources = next.resources ?? ({} as ResourceSnapshot);
					const decoderState =
						`deferrals=${resources.decoder_capacity_deferrals ?? 0}` +
						` recycles=${resources.decoder_window_recycles ?? 0}` +
						` peak=${resources.decoder_peak_windows ?? 0}` +
						` live=${resources.decoders_live ?? 0}` +
						` underruns=${resources.live_underruns ?? 0}` +
						` hard=${resources.hard_decode_failures ?? 0}`;
					if (lastDecoderRef.current !== decoderState) {
						lastDecoderRef.current = decoderState;
						pvLog(`perf decoder ${decoderState}`);
					}
				}
			})
			.catch((cause: unknown) => {
				const message = errorMessage(cause);
				setReport(null);
				setError(message);
				if (previewDiagEnabled()) {
					pvLog(`perf snapshot unavailable: ${message}`);
				}
			})
			.finally(() => {
				inflightRef.current = false;
			});
	}, []);

	useEffect(() => {
		// The shell's sample ring is OPT-IN: the reset command is what ARMS
		// the collection, so opening the panel is what starts a measurement
		// window (and the "Reset samples" button starts the next one). A
		// failure here is not fatal — the snapshot below still answers, the
		// ring is simply empty.
		toPromise(() => previewPerfTransport.reset())
			.then(() => {
				if (previewDiagEnabled()) pvLog("perf collection armed");
			})
			.catch((cause: unknown) => {
				if (previewDiagEnabled()) {
					pvLog(`perf collection could not be armed: ${errorMessage(cause)}`);
				}
			});
		load();
		const timer = window.setInterval(load, REFRESH_INTERVAL_MS);
		return () => window.clearInterval(timer);
	}, [load]);

	const onRefresh = useCallback(() => {
		load();
	}, [load]);

	const onExport = useCallback(() => {
		setBusy(true);
		toPromise(() => previewPerfTransport.export())
			.then((result) => {
				setExportPath(result.path);
				setError(null);
				if (previewDiagEnabled()) {
					pvLog(`perf export written: ${result.path}`);
				}
			})
			.catch((cause: unknown) => {
				setError(errorMessage(cause));
			})
			.finally(() => setBusy(false));
	}, []);

	const onReset = useCallback(() => {
		setBusy(true);
		toPromise(() => previewPerfTransport.reset())
			.then(() => {
				setError(null);
				if (previewDiagEnabled()) pvLog("perf samples reset");
				load();
			})
			.catch((cause: unknown) => {
				setError(errorMessage(cause));
			})
			.finally(() => setBusy(false));
	}, [load]);

	// Derived rows. Every derivation is wrapped: a malformed report must
	// degrade the PANEL, never crash the render.
	const stageRows = useMemo<PerfStageRow[]>(() => {
		if (!report) return [];
		try {
			return formatStageRows(report);
		} catch {
			return [];
		}
	}, [report]);

	const resourceRows = useMemo<PerfSummaryRow[]>(() => {
		if (!report) return [];
		try {
			return formatResourceRows(report.resources);
		} catch {
			return [];
		}
	}, [report]);

	const header = useMemo(() => {
		if (!report) return null;
		try {
			return {
				verdict: report.verdict || "(none)",
				budget: formatDurationUs(report.budget_us),
				frames: `${report.frame_count} / ${report.frames_observed}`,
				missRate: formatPercentMilli(report.deadline_miss_rate_milli),
			};
		} catch {
			return null;
		}
	}, [report]);

	return (
		<div
			data-preview-performance-panel=""
			className="flex flex-col rounded-lg border border-border bg-[#111214] text-foreground overflow-hidden"
		>
			{/* Header — verdict, budget, frames, miss rate */}
			<div className="flex items-center justify-between px-3 py-1.5 bg-background border-b border-border shrink-0">
				<span className="text-xs font-medium text-foreground">
					Preview Performance
				</span>
				{header ? (
					<span className="text-[10px] text-muted-foreground">
						{header.verdict} · budget {header.budget} · frames {header.frames} ·
						misses {header.missRate}
					</span>
				) : null}
			</div>

			{/* Unavailable / error state */}
			{error ? (
				<div
					role="alert"
					className="px-3 py-2 text-[11px] text-destructive border-b border-border"
				>
					Preview performance diagnostics unavailable: {error}
				</div>
			) : null}

			{/* Body */}
			<div className="flex-1 overflow-y-auto overflow-x-hidden no-scrollbar">
				{!report && !error ? (
					<div className="flex items-center justify-center h-full text-[11px] text-muted-foreground">
						Waiting for the first measurement…
					</div>
				) : null}

				{report ? (
					<>
						{/* Per-stage timing distribution */}
						<div className="px-3 py-2 border-b border-border">
							<div className="text-[10px] font-medium text-foreground/70 uppercase tracking-[0.1em] mb-1">
								Stages
							</div>
							<table className="w-full text-[10px]">
								<thead>
									<tr className="text-muted-foreground/70">
										<th className="text-left font-normal pb-1">stage</th>
										<th className="text-right font-normal pb-1">median</th>
										<th className="text-right font-normal pb-1">p90</th>
										<th className="text-right font-normal pb-1">p95</th>
										<th className="text-right font-normal pb-1">max</th>
										<th className="text-right font-normal pb-1 w-24">
											% budget
										</th>
									</tr>
								</thead>
								<tbody>
									{stageRows.map((row) => {
										const share = Math.min(
											Math.max(row.stats.share_of_budget_milli, 0),
											1000,
										);
										return (
											<tr key={row.name} className="align-middle">
												<td className="py-0.5 pr-2 text-foreground/80">
													{row.name}
												</td>
												<td className="py-0.5 pr-2 text-right text-muted-foreground">
													{formatDurationUs(row.stats.median_us)}
												</td>
												<td className="py-0.5 pr-2 text-right text-muted-foreground">
													{formatDurationUs(row.stats.p90_us)}
												</td>
												<td className="py-0.5 pr-2 text-right text-muted-foreground">
													{formatDurationUs(row.stats.p95_us)}
												</td>
												<td className="py-0.5 pr-2 text-right text-muted-foreground">
													{formatDurationUs(row.stats.max_us)}
												</td>
												<td className="py-0.5 pl-2">
													<div className="flex items-center justify-end gap-1">
														<span className="text-muted-foreground">
															{formatPercentMilli(
																row.stats.share_of_budget_milli,
															)}
														</span>
														<span className="inline-block h-1.5 w-10 rounded-full bg-muted overflow-hidden">
															<span
																className="block h-full bg-primary"
																style={{ width: `${share / 10}%` }}
															/>
														</span>
													</div>
												</td>
											</tr>
										);
									})}
									{stageRows.length === 0 ? (
										<tr>
											<td colSpan={6} className="py-1 text-muted-foreground/70">
												No stage timings yet.
											</td>
										</tr>
									) : null}
								</tbody>
							</table>
						</div>

						{/* Resource lifecycle */}
						<div className="px-3 py-2">
							<div className="text-[10px] font-medium text-foreground/70 uppercase tracking-[0.1em] mb-1">
								Resources
							</div>
							<table className="w-full text-[10px]">
								<tbody>
									{resourceRows.map((row) => (
										<tr key={row.label}>
											<td className="py-0.5 pr-2 text-muted-foreground">
												{row.label}
											</td>
											<td className="py-0.5 text-right text-foreground/80">
												{row.value}
											</td>
										</tr>
									))}
									{resourceRows.length === 0 ? (
										<tr>
											<td className="py-1 text-muted-foreground/70">
												No resource activity yet.
											</td>
										</tr>
									) : null}
								</tbody>
							</table>
						</div>
					</>
				) : null}
			</div>

			{/* Footer — actions */}
			<div className="flex items-center gap-2 px-3 py-1.5 bg-background border-t border-border shrink-0">
				<button
					type="button"
					onClick={onRefresh}
					disabled={busy}
					className="px-2 py-0.5 rounded text-[10px] text-foreground bg-card border border-border hover:bg-muted transition-colors disabled:opacity-50"
				>
					Refresh
				</button>
				<button
					type="button"
					onClick={onExport}
					disabled={busy}
					className="px-2 py-0.5 rounded text-[10px] text-foreground bg-card border border-border hover:bg-muted transition-colors disabled:opacity-50"
				>
					Export JSON
				</button>
				<button
					type="button"
					onClick={onReset}
					disabled={busy}
					className="px-2 py-0.5 rounded text-[10px] text-foreground bg-card border border-border hover:bg-muted transition-colors disabled:opacity-50"
				>
					Reset samples
				</button>
				{exportPath ? (
					<span
						className="text-[10px] text-muted-foreground truncate"
						title={exportPath}
					>
						{exportPath}
					</span>
				) : null}
			</div>
		</div>
	);
}

export default PreviewPerformancePanel;
