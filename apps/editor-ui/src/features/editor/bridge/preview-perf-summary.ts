/**
 * bridge/preview-perf-summary.ts
 *
 * PURE formatting of a preview-performance report.
 *
 * WHY A PURE MODULE
 * -----------------
 * The numbers the panel shows and the numbers the console prints MUST be
 * the same numbers. If the panel formatted `12.0 ms` and the console
 * printed `12ms`, a reader comparing the two would not know which one the
 * shell reported. So the formatting lives here, once, and both consumers
 * call it.
 *
 * DETERMINISM
 * -----------
 * Every number is formatted by the same arithmetic on the same input:
 * no `toLocaleString`, no locale-dependent separators, no Date rendering.
 * The same report always produces byte-identical rows, which is what makes
 * the summary assertable in a test and diffable in a log.
 *
 * No React and no `invoke` in this file — it is safe to import from a
 * worker, a test, or a plain script.
 */

import type {
	FrameSample,
	PerfReport,
	ResourceSnapshot,
	StageStats,
} from "./preview-perf-transport";

/** One labelled line of the summary. */
export interface PerfSummaryRow {
	label: string;
	value: string;
}

/** One stage of the pipeline, in the order the shell names them. */
export interface PerfStageRow {
	name: string;
	stats: StageStats;
}

/**
 * The canonical stage order.
 *
 * Fixed rather than "whatever order the map happens to have" so two
 * reports of the same session read identically and a reader learns where
 * to look for `decode` without scanning.
 */
export const PERF_STAGE_ORDER: readonly string[] = [
	"snapshot",
	"evaluation",
	"decode",
	"effect",
	"transition",
	"composite",
	"grade",
	"readback",
	"scale",
	"png",
	"gpu_execute",
	"delivery",
];

/**
 * The default frame budget in microseconds (30 fps).
 *
 * A `FrameSample` carries no budget of its own — the budget belongs to the
 * session, not the frame — so a lone sample is compared against the
 * standard 30 fps budget unless the caller passes the session's own.
 */
export const DEFAULT_FRAME_BUDGET_US = 33333;

/** Format microseconds as a duration: `12000` -> `12.0 ms`. */
export function formatDurationUs(us: number): string {
	const safe = Number.isFinite(us) ? us : 0;
	return `${(safe / 1000).toFixed(1)} ms`;
}

/** Format a thousandths-of-a-percent as a percentage: `360` -> `36.0 %`. */
export function formatPercentMilli(milli: number): string {
	const safe = Number.isFinite(milli) ? milli : 0;
	return `${(safe / 10).toFixed(1)} %`;
}

/**
 * Format a byte count: `333` -> `333 B`, `3600` -> `3.6 kB`,
 * `3700000` -> `3.7 MB`.
 *
 * SI units (1000-based), not binary ones: a VRAM figure the user compares
 * against a driver-reported number should not silently differ by 5 %.
 */
export function formatBytes(bytes: number): string {
	const safe = Number.isFinite(bytes) ? bytes : 0;
	const abs = Math.abs(safe);
	if (abs < 1000) return `${Math.round(safe)} B`;
	if (abs < 1_000_000) return `${trimTrailingZero(safe / 1000)} kB`;
	return `${trimTrailingZero(safe / 1_000_000)} MB`;
}

/** `512.0` -> `512`, `3.6` -> `3.6`. */
function trimTrailingZero(value: number): string {
	const text = value.toFixed(1);
	return text.endsWith(".0") ? text.slice(0, -2) : text;
}

/** Compact duration for a single-line frame trace: `45600` -> `45.6ms`. */
function formatDurationCompact(us: number): string {
	const safe = Number.isFinite(us) ? us : 0;
	return `${(safe / 1000).toFixed(1)}ms`;
}

/**
 * The stage rows of a report, in the canonical order.
 *
 * A stage that the report does not mention is omitted entirely — a stage
 * that never ran has no median to report.
 */
export function formatStageRows(report: PerfReport): PerfStageRow[] {
	const stages = report.stages ?? {};
	const rows: PerfStageRow[] = [];
	const seen = new Set<string>();
	for (const name of PERF_STAGE_ORDER) {
		const stats = stages[name];
		if (!stats) continue;
		rows.push({ name, stats });
		seen.add(name);
	}
	// Any stage the shell invents later still lands, sorted, rather than
	// silently vanishing.
	for (const name of Object.keys(stages).sort()) {
		if (seen.has(name)) continue;
		const stats = stages[name];
		if (!stats) continue;
		rows.push({ name, stats });
	}
	return rows;
}

/**
 * The resource rows of a report — only the counters that are non-zero.
 *
 * A zero row is noise: "cache evictions: 0" tells a reader nothing that
 * the ABSENCE of the row does not.
 */
export function formatResourceRows(
	resources: ResourceSnapshot,
): PerfSummaryRow[] {
	const rows: PerfSummaryRow[] = [];
	const push = (label: string, value: number) => {
		if (!value) return;
		rows.push({ label, value: String(value) });
	};

	push("decoders live", resources.decoders_live);
	push("decoder restarts", resources.decoder_restarts);
	push("decoder window deferrals", resources.decoder_capacity_deferrals);
	push("decoder window recycles", resources.decoder_window_recycles);
	push("decoder peak windows", resources.decoder_peak_windows);
	push("cache hits", resources.cache_hits);
	push("cache misses", resources.cache_misses);
	push("cache evictions", resources.cache_evictions);
	push("render targets live", resources.render_target_live);
	push("render target allocations", resources.render_target_allocations);
	if (resources.render_target_bytes) {
		rows.push({
			label: "render target bytes",
			value: formatBytes(resources.render_target_bytes),
		});
	}
	push("live underruns", resources.live_underruns);
	push("hard decode failures", resources.hard_decode_failures);
	push("shared post ok", resources.shared_post_ok);
	push("shared post err", resources.shared_post_err);
	push("png fallbacks", resources.png_fallbacks);
	push("audio mixes", resources.audio_mixes);
	if (resources.audio_mix_us) {
		rows.push({
			label: "audio mix time",
			value: formatDurationUs(resources.audio_mix_us),
		});
	}
	return rows;
}

/**
 * The deterministic summary of a performance report.
 *
 * The order is FIXED:
 *   verdict, budget, frames, deadline misses, dropped frames,
 *   dominant stage, one row per stage, then the non-zero resource rows.
 */
export function formatPerfSummary(report: PerfReport): PerfSummaryRow[] {
	const rows: PerfSummaryRow[] = [];

	rows.push({ label: "verdict", value: report.verdict });
	rows.push({ label: "budget", value: formatDurationUs(report.budget_us) });
	rows.push({
		label: "frames",
		value: `${report.frame_count} retained / ${report.frames_observed} observed`,
	});
	rows.push({
		label: "deadline misses",
		value: `${report.deadline_misses} (${formatPercentMilli(report.deadline_miss_rate_milli)})`,
	});
	rows.push({ label: "dropped frames", value: String(report.dropped_frames) });
	rows.push({
		label: "dominant stage",
		value: report.dominant_stage || "(none)",
	});

	for (const stage of formatStageRows(report)) {
		const stats = stage.stats;
		rows.push({
			label: `stage ${stage.name}`,
			value:
				`median ${formatDurationUs(stats.median_us)}` +
				` / p90 ${formatDurationUs(stats.p90_us)}` +
				` / p95 ${formatDurationUs(stats.p95_us)}` +
				` / max ${formatDurationUs(stats.max_us)}` +
				` / ${formatPercentMilli(stats.share_of_budget_milli)} of budget`,
		});
	}

	for (const row of formatResourceRows(report.resources)) {
		rows.push(row);
	}

	return rows;
}

/**
 * One compact line for one frame sample.
 *
 * `frame=23 total=45.6ms decode=12.7ms effect=4.2ms comp=11.1ms budget=33.3ms miss=yes`
 */
export function formatFrameSample(
	sample: FrameSample,
	budgetUs: number = DEFAULT_FRAME_BUDGET_US,
): string {
	return (
		`frame=${sample.frame_index}` +
		` total=${formatDurationCompact(sample.total_us)}` +
		` decode=${formatDurationCompact(sample.decode_us)}` +
		` effect=${formatDurationCompact(sample.effect_us)}` +
		` comp=${formatDurationCompact(sample.composite_us)}` +
		` budget=${formatDurationCompact(budgetUs)}` +
		` miss=${sample.deadline_miss ? "yes" : "no"}`
	);
}
