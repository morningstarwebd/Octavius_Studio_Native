import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * AX-8: the readiness probe (two provider round-trips awaited inside
 * prepareStep) must be interruptible by Stop. Before the fix the probe
 * awaited an unbounded invoke — Stop appeared dead for minutes on the
 * first message to an unprobed model.
 */
import { probeAgentPath } from "../src/features/editor/ai/provider-registry";

// biome-ignore lint/suspicious/noExplicitAny: minimal connection double
const cfg = { id: "openai", model: "gpt-x", baseUrl: "https://example.invalid/v1" } as any;

test("AX-8: an abort during the probe settles it promptly as Cancelled", async () => {
	const transport = {
		invoke: () => new Promise(() => {}), // never settles (hung provider)
		registerChannel: () => null,
		// biome-ignore lint/suspicious/noExplicitAny: minimal transport double
	} as any;
	const controller = new AbortController();
	const probing = probeAgentPath(cfg, controller.signal, transport);
	controller.abort();
	const settled = await Promise.race([
		probing,
		new Promise<never>((_, reject) => {
			const timer = setTimeout(
				() => reject(new Error("probe did not settle within 2s of abort")),
				2000,
			);
			timer.unref?.();
		}),
	]);
	assert.equal(settled.ok, false);
	assert.match(settled.error ?? "", /Cancelled/);
});

test("AX-8: a pre-aborted signal returns Cancelled without invoking the gateway", async () => {
	let invoked = false;
	const transport = {
		invoke: () => {
			invoked = true;
			return Promise.resolve({});
		},
		registerChannel: () => null,
		// biome-ignore lint/suspicious/noExplicitAny: minimal transport double
	} as any;
	const controller = new AbortController();
	controller.abort();
	const res = await probeAgentPath(cfg, controller.signal, transport);
	assert.equal(res.ok, false);
	assert.match(res.error ?? "", /Cancelled/);
	assert.equal(invoked, false, "no gateway round-trip may start when already aborted");
});
