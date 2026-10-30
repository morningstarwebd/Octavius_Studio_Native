import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

// `render_on_gpu` lives in the `scene/` module split; scan both the parent
// and the context file so a future move fails loudly instead of silently
// matching an empty slice.
const sceneSource = [
	readFileSync("../../rust/engine/crates/octavius-playback/src/scene.rs", "utf8"),
	readFileSync(
		"../../rust/engine/crates/octavius-playback/src/scene/context.rs",
		"utf8",
	),
].join("\n");
const renderOnGpu = sceneSource.slice(
	sceneSource.indexOf("fn render_on_gpu("),
	sceneSource.indexOf("pub fn render_frame", sceneSource.indexOf("fn render_on_gpu(")),
);
assert.ok(renderOnGpu.length > 0, "render_on_gpu must exist in the scene module");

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
