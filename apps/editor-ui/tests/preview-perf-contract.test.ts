/**
 * tests/preview-perf-contract.test.ts
 *
 * Preview Performance Diagnostics — the TypeScript half of the contract.
 *
 * THE CONTRACT:
 *   - the transport issues the literals `octavius_preview_perf_snapshot`,
 *     `octavius_preview_perf_export`, `octavius_preview_perf_reset` and
 *     `octavius_system_telemetry`, with no args for the first, third and
 *     fourth, and camelCase `fileName` for the export;
 *   - off-shell every leg REJECTS with a readable message rather than
 *     resolving a fabricated report — a missing measurement must never
 *     read as "0 % of budget";
 *   - the summary is DETERMINISTIC and in a FIXED order, and formats a
 *     known set of numbers to exactly known strings;
 *   - the verdict is passed through VERBATIM: the shell owns the
 *     attribution, and a second attribution that disagreed would be worse
 *     than none.
 *
 * RUN: node --import tsx --test tests/preview-perf-contract.test.ts
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import {
	formatBytes,
	formatDurationUs,
	formatFrameSample,
	formatPercentMilli,
	formatPerfSummary,
} from "../src/features/editor/bridge/preview-perf-summary";
import {
	type FrameSample,
	type NativeInvoke,
	type PerfReport,
	type ResourceSnapshot,
	createPreviewPerfTransport,
} from "../src/features/editor/bridge/preview-perf-transport";

interface Call {
	command: string;
	args: Record<string, unknown> | undefined;
}

function recordingInvoke(calls: Call[], result: unknown = null): NativeInvoke {
	return <T>(command: string, args?: Record<string, unknown>) => {
		calls.push({ command, args });
		return Promise.resolve(result as unknown as T);
	};
}

function emptyResources(): ResourceSnapshot {
	return {
		decoders_live: 0,
		decoder_opens: 0,
		decoder_closes: 0,
		decoder_restarts: 0,
		decoder_frames_delivered: 0,
		decoder_bytes_delivered: 0,
		decoder_capacity_deferrals: 0,
		decoder_window_recycles: 0,
		decoder_peak_windows: 0,
		cache_hits: 0,
		cache_misses: 0,
		cache_evictions: 0,
		cache_bytes: 0,
		render_target_allocations: 0,
		render_target_live: 0,
		render_target_bytes: 0,
		texture_allocations: 0,
		texture_live: 0,
		pipeline_builds: 0,
		frames_requested: 0,
		frames_rendered: 0,
		frames_presented: 0,
		frames_superseded: 0,
		frames_coalesced: 0,
		frames_dropped: 0,
		live_underruns: 0,
		hard_decode_failures: 0,
		decode_cancelled: 0,
		shared_post_ok: 0,
		shared_post_err: 0,
		png_fallbacks: 0,
		audio_mixes: 0,
		audio_mix_us: 0,
		audio_buffer_samples: 0,
	};
}

function makeReport(overrides: Partial<PerfReport> = {}): PerfReport {
	return {
		schema_version: 1,
		session_id: "session-1",
		generated_at_ms: 1_700_000_000_000,
		budget_us: 33333,
		frame_count: 10,
		frames_observed: 20,
		deadline_misses: 3,
		deadline_miss_rate_milli: 300,
		dropped_frames: 2,
		dominant_stage: "decode",
		verdict: "decode-bound",
		stages: {
			decode: {
				count: 10,
				median_us: 12000,
				p90_us: 15000,
				p95_us: 18000,
				max_us: 22000,
				mean_us: 13000,
				share_of_budget_milli: 360,
				share_of_frame_milli: 500,
			},
			composite: {
				count: 10,
				median_us: 5000,
				p90_us: 6000,
				p95_us: 7000,
				max_us: 8000,
				mean_us: 5500,
				share_of_budget_milli: 150,
				share_of_frame_milli: 208,
			},
		},
		resources: {
			...emptyResources(),
			decoders_live: 2,
			decoder_restarts: 1,
			decoder_capacity_deferrals: 4,
			decoder_window_recycles: 2,
			decoder_peak_windows: 2,
			cache_hits: 900,
			cache_misses: 100,
			cache_evictions: 5,
			render_target_live: 3,
			render_target_allocations: 4,
			render_target_bytes: 3_700_000,
			live_underruns: 6,
			hard_decode_failures: 1,
			shared_post_ok: 120,
			shared_post_err: 2,
			png_fallbacks: 3,
			audio_mixes: 9,
			audio_mix_us: 2500,
		},
		frames: [],
		...overrides,
	};
}

// ─── transport ──────────────────────────────────────────────────────────────

test("snapshot/reset/telemetry issue their literals with no args", async () => {
	const calls: Call[] = [];
	const transport = createPreviewPerfTransport(recordingInvoke(calls));

	await transport.snapshot();
	await transport.reset();
	await transport.telemetry();

	assert.deepEqual(calls, [
		{ command: "octavius_preview_perf_snapshot", args: undefined },
		{ command: "octavius_preview_perf_reset", args: undefined },
		{ command: "octavius_system_telemetry", args: undefined },
	]);
});

test("export issues its literal with and without a fileName", async () => {
	const calls: Call[] = [];
	const transport = createPreviewPerfTransport(
		recordingInvoke(calls, { path: "C:/tmp/preview-perf.json" }),
	);

	const result = await transport.export();
	assert.deepEqual(result, { path: "C:/tmp/preview-perf.json" });
	assert.deepEqual(calls, [
		{ command: "octavius_preview_perf_export", args: undefined },
	]);

	await transport.export("capture.json");
	assert.deepEqual(calls[1], {
		command: "octavius_preview_perf_export",
		args: { fileName: "capture.json" },
	});
});

test("the transport returns what the shell returned", async () => {
	const report = makeReport();
	const calls: Call[] = [];
	const transport = createPreviewPerfTransport(recordingInvoke(calls, report));

	assert.equal(await transport.snapshot(), report);
	assert.equal(calls[0].command, "octavius_preview_perf_snapshot");
});

test("off-shell every leg rejects with a readable message", async () => {
	const transport = createPreviewPerfTransport(() => null);

	await assert.rejects(
		() => transport.snapshot(),
		/octavius_preview_perf_snapshot/,
	);
	await assert.rejects(
		() => transport.export(),
		/octavius_preview_perf_export/,
	);
	await assert.rejects(() => transport.reset(), /octavius_preview_perf_reset/);
	await assert.rejects(
		() => transport.telemetry(),
		/octavius_system_telemetry/,
	);
});

test("a leg never throws synchronously", async () => {
	const transport = createPreviewPerfTransport((() => {
		throw new Error("boom");
	}) as unknown as NativeInvoke);

	// A synchronous throw out of an effect body takes the editor tree
	// down; the transport must hand back a promise instead.
	let pending: Promise<unknown> | null = null;
	assert.doesNotThrow(() => {
		pending = transport.snapshot();
	});
	await assert.rejects(() => pending as Promise<unknown>, /boom/);
	await assert.rejects(() => transport.export(), /boom/);
	await assert.rejects(() => transport.reset(), /boom/);
	await assert.rejects(() => transport.telemetry(), /boom/);
});

test("the telemetry leg returns the shell's sections verbatim", async () => {
	const telemetry = {
		captured_at_ms: 1_700_000_000_000,
		system: {
			total_physical_bytes: 34_359_738_368,
			available_physical_bytes: 17_179_869_184,
			committed_bytes: 12_884_901_888,
			commit_limit_bytes: 0,
			commit_permille: 0,
			logical_processors: 16,
		},
		gpu: {
			available: true,
			adapter_name: "Test Adapter",
			driver_version: "1.0",
			dedicated_vram_bytes: 8_589_934_592,
			shared_gpu_memory_bytes: 0,
			used_vram_bytes: 1_073_741_824,
			vram_budget_bytes: 8_589_934_592,
			vram_used_permille: 125,
		},
		self_process: {
			working_set_bytes: 268_435_456,
			private_bytes: 134_217_728,
			thread_count: 24,
			handle_count: 512,
			cpu_time_ms: 42_000,
			uptime_ms: 90_000,
		},
		processes: [
			{
				name: "Code.exe",
				pid: 1234,
				working_set_bytes: 536_870_912,
				private_bytes: 268_435_456,
				cpu_time_ms: 120_000,
				thread_count: 30,
			},
		],
	};
	const calls: Call[] = [];
	const transport = createPreviewPerfTransport(
		recordingInvoke(calls, telemetry),
	);

	const result = await transport.telemetry();
	assert.deepEqual(result, telemetry);
	assert.deepEqual(calls, [
		{ command: "octavius_system_telemetry", args: undefined },
	]);
});

// ─── summary ────────────────────────────────────────────────────────────────

test("formatPerfSummary returns the rows in the fixed documented order", () => {
	const rows = formatPerfSummary(makeReport());

	assert.deepEqual(
		rows.map((row) => row.label),
		[
			"verdict",
			"budget",
			"frames",
			"deadline misses",
			"dropped frames",
			"dominant stage",
			"stage decode",
			"stage composite",
			"decoders live",
			"decoder restarts",
			"decoder window deferrals",
			"decoder window recycles",
			"decoder peak windows",
			"cache hits",
			"cache misses",
			"cache evictions",
			"render targets live",
			"render target allocations",
			"render target bytes",
			"live underruns",
			"hard decode failures",
			"shared post ok",
			"shared post err",
			"png fallbacks",
			"audio mixes",
			"audio mix time",
		],
	);
});

test("formatPerfSummary formats the known numbers to the exact strings", () => {
	const rows = formatPerfSummary(makeReport());
	const byLabel = new Map(rows.map((row) => [row.label, row.value]));

	assert.equal(byLabel.get("verdict"), "decode-bound");
	assert.equal(byLabel.get("budget"), "33.3 ms");
	assert.equal(byLabel.get("frames"), "10 retained / 20 observed");
	assert.equal(byLabel.get("deadline misses"), "3 (30.0 %)");
	assert.equal(byLabel.get("dropped frames"), "2");
	assert.equal(byLabel.get("dominant stage"), "decode");
	assert.equal(
		byLabel.get("stage decode"),
		"median 12.0 ms / p90 15.0 ms / p95 18.0 ms / max 22.0 ms / 36.0 % of budget",
	);
	assert.equal(
		byLabel.get("stage composite"),
		"median 5.0 ms / p90 6.0 ms / p95 7.0 ms / max 8.0 ms / 15.0 % of budget",
	);
	assert.equal(byLabel.get("render target bytes"), "3.7 MB");
	assert.equal(byLabel.get("audio mix time"), "2.5 ms");
	assert.equal(byLabel.get("shared post err"), "2");
	assert.equal(
		byLabel.get("decoder window deferrals"),
		"4",
		"the capacity deferrals must be visible: they are the transition's missing-frame diagnosis",
	);
	assert.equal(byLabel.get("decoder window recycles"), "2");
	assert.equal(byLabel.get("decoder peak windows"), "2");
});

test("formatPerfSummary is deterministic", () => {
	const report = makeReport();
	assert.deepEqual(formatPerfSummary(report), formatPerfSummary(report));
});

test("zero resource counters are omitted", () => {
	const rows = formatPerfSummary(makeReport({ resources: emptyResources() }));
	const labels = rows.map((row) => row.label);
	assert.equal(labels.includes("decoders live"), false);
	assert.equal(labels.includes("shared post ok"), false);
	assert.equal(labels.includes("render target bytes"), false);
	assert.equal(labels.includes("audio mix time"), false);
	assert.equal(labels.length, 8);
});

test("the verdict is passed through verbatim", () => {
	for (const verdict of [
		"no frames",
		"no timing",
		"frame-delivery-bound",
		"decode-bound",
		"composite-bound",
		"readback-bound",
		"effect-bound",
		"png-fallback-bound",
		"over-budget-spread",
		"balanced",
	]) {
		const rows = formatPerfSummary(makeReport({ verdict }));
		assert.equal(rows[0].label, "verdict");
		assert.equal(rows[0].value, verdict);
	}
});

test("the number formatters produce the exact expected strings", () => {
	assert.equal(formatDurationUs(12000), "12.0 ms");
	assert.equal(formatDurationUs(33333), "33.3 ms");
	assert.equal(formatPercentMilli(360), "36.0 %");
	assert.equal(formatBytes(333), "333 B");
	assert.equal(formatBytes(900), "900 B");
	assert.equal(formatBytes(3600), "3.6 kB");
	assert.equal(formatBytes(512_000), "512 kB");
	assert.equal(formatBytes(3_700_000), "3.7 MB");
});

// ─── frame sample ───────────────────────────────────────────────────────────

test("formatFrameSample renders one compact exact line", () => {
	const sample: FrameSample = {
		at_ms: 1_700_000_000_000,
		frame_index: 23,
		transport_sequence: 23,
		generation: 1,
		revision: 5,
		time_us: 1_000,
		raster_width: 1920,
		raster_height: 1080,
		out_width: 1920,
		out_height: 1080,
		snapshot_us: 1000,
		evaluation_us: 1000,
		decode_us: 12700,
		effect_us: 4200,
		transition_us: 0,
		composite_us: 11100,
		grade_us: 0,
		readback_us: 0,
		scale_us: 0,
		png_us: 0,
		gpu_execute_us: 0,
		delivery_us: 0,
		total_us: 45600,
		queue_us: 0,
		visible_clips: 1,
		media_nodes: 1,
		effect_nodes: 1,
		pipeline_builds: 0,
		underruns: 0,
		cache_hit: false,
		deadline_miss: true,
		presented: true,
		superseded: false,
		transition_active: false,
		transition_progress_milli: 0,
		transition_out_local_ms: 0,
		transition_in_local_ms: 0,
		decoders_live: 1,
		decoder_restarts: 0,
		bytes_out: 4096,
	};

	assert.equal(
		formatFrameSample(sample),
		"frame=23 total=45.6ms decode=12.7ms effect=4.2ms comp=11.1ms budget=33.3ms miss=yes",
	);
	assert.equal(
		formatFrameSample({ ...sample, deadline_miss: false }),
		"frame=23 total=45.6ms decode=12.7ms effect=4.2ms comp=11.1ms budget=33.3ms miss=no",
	);
});
