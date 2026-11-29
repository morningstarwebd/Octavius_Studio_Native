import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { stage5Telemetry } from "../src/features/editor/bridge/stage5-telemetry";

const HERE = dirname(fileURLToPath(import.meta.url));
const COLLECTOR_SOURCE = readFileSync(
	join(HERE, "..", "src", "features", "editor", "bridge", "stage5-telemetry.ts"),
	"utf8",
);

test("the Stage 5 collector wires the documented native telemetry surfaces", () => {
	for (const command of [
		"octavius_clock_anchor",
		"octavius_resource_telemetry_summary",
		"octavius_resource_telemetry_export",
		"octavius_perf_snapshot",
		"octavius_preview_diag",
		"octavius_audio_session_stats",
		"octavius_system_telemetry",
	]) {
		assert.match(COLLECTOR_SOURCE, new RegExp(`"${command}"`), `${command} must be invoked`);
	}
});

test("stage5 telemetry reports real command latency percentiles off-shell", async () => {
	stage5Telemetry.reset();
	for (let i = 1; i <= 10; i += 1) {
		stage5Telemetry.recordCommandLatency({
			command: "octavius_dispatch",
			priority: "interactive",
			queued_ms: i,
			execution_ms: i * 2,
			total_ms: i * 3,
			at_ms: performance.now(),
		});
	}
	const report = await stage5Telemetry.collectNativeTelemetry();
	assert.equal(report.schema, "octavius.stage5-telemetry/1");
	assert.equal(report.command_latency_ms.samples, 10);
	assert.equal(report.command_latency_ms.queued_p50_ms, 5);
	assert.equal(report.command_latency_ms.queued_p95_ms, 10);
	assert.equal(report.command_latency_ms.execution_p95_ms, 20);
	assert.equal(report.clock_anchor, null);
	stage5Telemetry.reset();
});

test("stage5 telemetry does not substitute zero-valued frame times for measured ones", async () => {
	stage5Telemetry.reset();
	const report = await stage5Telemetry.collectNativeTelemetry();
	assert.equal(report.ui_frame_time_ms.samples, 0);
	assert.equal(report.ui_frame_time_ms.p95_ms, 0);
	assert.ok(
		"native" in report && "resource_summary" in report.native,
		"the collector must call the existing native telemetry surfaces",
	);
});
