/**
 * bridge/stage5-telemetry.ts
 *
 * Manual Stage 5 measurement collector. This is deliberately not a new
 * scheduler or a new engine: it records UI frame intervals, native command
 * latency, a monotonic↔wall-clock correlation anchor, and the already-existing
 * native telemetry commands into one exportable JSON document.
 *
 * All timings use `performance.now()` so they can be correlated with the Rust
 * `octavius_clock_anchor` sample taken during the same run.
 */

import { invokeNative } from "./native-event-bridge";

const UI_FRAME_RING_CAPACITY = 600;
const COMMAND_RING_CAPACITY = 4096;
const ANCHOR_CAPACITY = 32;

export interface FrameTimePercentiles {
	samples: number;
	p50_ms: number;
	p95_ms: number;
	p99_ms: number;
	max_ms: number;
}

export interface CommandLatencySample {
	command: string;
	priority: string;
	queued_ms: number;
	execution_ms: number;
	total_ms: number;
	at_ms: number;
}

export interface CommandLatencyPercentiles {
	samples: number;
	queued_p50_ms: number;
	queued_p95_ms: number;
	queued_p99_ms: number;
	execution_p50_ms: number;
	execution_p95_ms: number;
	execution_p99_ms: number;
}

export interface ClockAnchorSample {
	monotonic_ms: number;
	wall_clock_ms: number;
	performance_now_ms: number;
	date_now_ms: number;
	at_ms: number;
}

export interface Stage5TelemetryExport {
	schema: "octavius.stage5-telemetry/1";
	generated_at_ms: number;
	ui_frame_time_ms: FrameTimePercentiles;
	command_latency_ms: CommandLatencyPercentiles;
	clock_anchor: ClockAnchorSample | null;
	native: {
		resource_summary: unknown;
		resource_export: unknown;
		preview_diag: unknown;
		perf_snapshot: unknown;
		audio_session_stats: unknown;
		system_telemetry: unknown;
	};
}

function percentiles(input: readonly number[]): FrameTimePercentiles | null {
	if (input.length === 0) return null;
	const sorted = [...input].sort((a, b) => a - b);
	const rank = (p: number) => sorted[Math.min(sorted.length - 1, Math.ceil(p * sorted.length) - 1)];
	return {
		samples: sorted.length,
		p50_ms: rank(0.5),
		p95_ms: rank(0.95),
		p99_ms: rank(0.99),
		max_ms: sorted[sorted.length - 1],
	};
}

class BoundedRing<T> {
	private readonly items: T[] = [];

	constructor(private readonly capacity: number) {}

	push(item: T): void {
		this.items.push(item);
		if (this.items.length > this.capacity) this.items.shift();
	}

	snapshot(): T[] {
		return [...this.items];
	}

	clear(): void {
		this.items.length = 0;
	}
}

class Stage5TelemetryCollector {
	private readonly frameDeltas = new BoundedRing<number>(UI_FRAME_RING_CAPACITY);
	private readonly commandSamples = new BoundedRing<CommandLatencySample>(COMMAND_RING_CAPACITY);
	private readonly anchors = new BoundedRing<ClockAnchorSample>(ANCHOR_CAPACITY);
	private rafId: number | null = null;
	private lastFrameAt: number | null = null;

	startFrameCollector(): void {
		if (this.rafId !== null || typeof requestAnimationFrame !== "function") return;
		this.lastFrameAt = null;
		const tick = (now: number) => {
			if (this.lastFrameAt !== null) {
				const delta = now - this.lastFrameAt;
				if (delta > 0 && Number.isFinite(delta)) this.frameDeltas.push(delta);
			}
			this.lastFrameAt = now;
			this.rafId = requestAnimationFrame(tick);
		};
		this.rafId = requestAnimationFrame(tick);
	}

	stopFrameCollector(): void {
		if (this.rafId !== null && typeof cancelAnimationFrame === "function") {
			cancelAnimationFrame(this.rafId);
		}
		this.rafId = null;
		this.lastFrameAt = null;
	}

	recordCommandLatency(sample: CommandLatencySample): void {
		if (!Number.isFinite(sample.queued_ms) || !Number.isFinite(sample.execution_ms)) return;
		this.commandSamples.push(sample);
	}

	async captureClockAnchor(): Promise<ClockAnchorSample | null> {
		const anchor = await invokeNative<{ monotonic_ms: number; wall_clock_ms: number }>(
			"octavius_clock_anchor",
		);
		if (anchor === null) return null;
		const sample: ClockAnchorSample = {
			monotonic_ms: anchor.monotonic_ms,
			wall_clock_ms: anchor.wall_clock_ms,
			performance_now_ms: performance.now(),
			date_now_ms: Date.now(),
			at_ms: performance.now(),
		};
		this.anchors.push(sample);
		return sample;
	}

	async collectNativeTelemetry(): Promise<Stage5TelemetryExport> {
		const [resource_summary, resource_export, preview_diag, perf_snapshot, audio_session_stats, system_telemetry] =
			await Promise.all([
				invokeNative<unknown>("octavius_resource_telemetry_summary"),
				invokeNative<unknown>("octavius_resource_telemetry_export"),
				invokeNative<unknown>("octavius_preview_diag"),
				invokeNative<unknown>("octavius_perf_snapshot"),
				invokeNative<unknown>("octavius_audio_session_stats"),
				invokeNative<unknown>("octavius_system_telemetry"),
			]);
		const commands = this.commandSamples.snapshot();
		const queued = percentiles(commands.map((s) => s.queued_ms));
		const executed = percentiles(commands.map((s) => s.execution_ms));
		const frames = percentiles(this.frameDeltas.snapshot());
		const anchor = this.anchors.snapshot().at(-1) ?? null;
		return {
			schema: "octavius.stage5-telemetry/1",
			generated_at_ms: Date.now(),
			ui_frame_time_ms: frames ?? { samples: 0, p50_ms: 0, p95_ms: 0, p99_ms: 0, max_ms: 0 },
			command_latency_ms: {
				samples: commands.length,
				queued_p50_ms: queued?.p50_ms ?? 0,
				queued_p95_ms: queued?.p95_ms ?? 0,
				queued_p99_ms: queued?.p99_ms ?? 0,
				execution_p50_ms: executed?.p50_ms ?? 0,
				execution_p95_ms: executed?.p95_ms ?? 0,
				execution_p99_ms: executed?.p99_ms ?? 0,
			},
			clock_anchor: anchor,
			native: {
				resource_summary,
				resource_export,
				preview_diag,
				perf_snapshot,
				audio_session_stats,
				system_telemetry,
			},
		};
	}

	reset(): void {
		this.frameDeltas.clear();
		this.commandSamples.clear();
		this.anchors.clear();
		this.stopFrameCollector();
	}
}

export const stage5Telemetry = new Stage5TelemetryCollector();
