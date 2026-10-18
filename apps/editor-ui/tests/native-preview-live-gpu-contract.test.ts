import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const scene = readFileSync(
	"../../rust/engine/crates/octavius-playback/src/scene.rs",
	"utf8",
);
const renderOnGpu = scene.slice(
	scene.indexOf("fn render_on_gpu("),
	scene.indexOf("pub fn render_frame", scene.indexOf("fn render_on_gpu(")),
);

test("lazy-created GPU preview pipeline receives the current live policy and tick", () => {
	assert.match(renderOnGpu, /let live_nonblocking = self\.live_nonblocking;/);
	assert.match(renderOnGpu, /let live_tick = self\.live_tick;/);

	const slot = renderOnGpu.indexOf("let Some(slot) = self.gpu.as_mut() else");
	const liveMode = renderOnGpu.indexOf(
		"slot.pipeline.set_live_nonblocking(live_nonblocking);",
	);
	const liveTick = renderOnGpu.indexOf("slot.pipeline.set_live_tick(live_tick);");
	const render = renderOnGpu.indexOf(".render_frame_cancellable(frame, providers, cancel)");

	assert.ok(slot >= 0, "GPU slot should be resolved after lazy initialization");
	assert.ok(liveMode > slot, "live mode must be applied to the resolved GPU slot");
	assert.ok(liveTick > slot, "live tick must be applied to the resolved GPU slot");
	assert.ok(render > liveMode && render > liveTick, "live settings must precede GPU media fetches");
});
