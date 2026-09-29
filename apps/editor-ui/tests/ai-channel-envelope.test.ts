import assert from "node:assert/strict";
/**
 * ai-channel-envelope.test.ts — Tauri v2 Channel wire-protocol regression.
 *
 * Production failure this locks in: every live event arrived as the Channel
 * ENVELOPE `{message, index}` (close: `{end, index}`) and was cast as the
 * event itself, so `type` was always undefined and every stream ended
 * `AI_EMPTY_RESPONSE ... unknown=63 done=1` with
 * `missing:[message,index]×62, missing:[end,index]×1`.
 * (tauri/src/ipc/channel.rs `channel_on`: `{ message: <json>, index: N }`
 * per send, `{ end: true, index: N }` on close.)
 */
import { test } from "node:test";
import {
	type GatewayEvent,
	type GatewayTransport,
	createChannelReceiver,
} from "../src/features/editor/ai/gateway/gateway-client";
import { createGatewayModel } from "../src/features/editor/ai/gateway/gateway-model";

test("enveloped events unwrap to typed events", () => {
	const events: GatewayEvent[] = [];
	const receiver = createChannelReceiver((e) => void events.push(e));
	receiver.push({ message: { type: "text_delta", delta: "hi" }, index: 0 });
	assert.equal(events.length, 1);
	assert.equal(events[0].type, "text_delta");
});

test("out-of-order envelopes are delivered in index order", () => {
	const events: GatewayEvent[] = [];
	const receiver = createChannelReceiver((e) => void events.push(e));
	receiver.push({
		message: { type: "text_delta", delta: "second" },
		index: 1,
	});
	assert.equal(events.length, 0);
	receiver.push({
		message: { type: "text_delta", delta: "first" },
		index: 0,
	});
	assert.equal(events.length, 2);
	assert.equal((events[0] as { delta?: string }).delta, "first");
	assert.equal((events[1] as { delta?: string }).delta, "second");
});

test("the end marker emits no event but flushes the buffered tail", () => {
	const events: GatewayEvent[] = [];
	const receiver = createChannelReceiver((e) => void events.push(e));
	receiver.push({
		message: { type: "text_delta", delta: "late" },
		index: 1,
	});
	receiver.push({ end: true, index: 2 });
	assert.equal(events.length, 1);
	assert.equal(events[0].type, "text_delta");
	// A second end marker must not duplicate the tail.
	receiver.push({ end: true, index: 3 });
	assert.equal(events.length, 1);
});

test("non-envelope objects degrade to explicit unknown (never silent)", () => {
	const events: GatewayEvent[] = [];
	const receiver = createChannelReceiver((e) => void events.push(e));
	receiver.push({ type: "text_delta", delta: "raw-stub-shape" });
	assert.equal(events.length, 1);
	assert.equal(events[0].type, "text_delta");
	receiver.push({ weird: true });
	assert.equal(events.length, 2);
	assert.equal(events[1].type, "unknown");
});

test("primitives are ignored without throwing", () => {
	const events: GatewayEvent[] = [];
	const receiver = createChannelReceiver((e) => void events.push(e));
	receiver.push(null);
	receiver.push(undefined);
	receiver.push("text");
	receiver.push(42);
	assert.equal(events.length, 0);
});

test("missing index defaults to in-order delivery", () => {
	const events: GatewayEvent[] = [];
	const receiver = createChannelReceiver((e) => void events.push(e));
	receiver.push({
		message: { type: "usage", input_tokens: 1, output_tokens: 2 },
	});
	assert.equal(events.length, 1);
	assert.equal(events[0].type, "usage");
});

test("production replay: 62 enveloped deltas + end marker yield zero unknowns", () => {
	const events: GatewayEvent[] = [];
	const receiver = createChannelReceiver((e) => void events.push(e));
	for (let i = 0; i < 62; i++) {
		receiver.push({
			message: { type: "reasoning", delta: `thought ${i}` },
			index: i,
		});
	}
	receiver.push({ end: true, index: 62 });
	assert.equal(events.length, 62);
	assert.ok(events.every((e) => e.type === "reasoning"));
});

/** Production-faithful stub: wraps every delivery in the Channel envelope. */
function envelopedTransport(
	script: (emit: (envelope: unknown) => void) => void,
): GatewayTransport {
	return {
		invoke<T>(): Promise<T> | null {
			return Promise.resolve(undefined as T);
		},
		registerChannel(onEvent: (event: GatewayEvent) => void) {
			// NOTE: onEvent here receives the RAW callback payload; the real
			// nativeTransport now unwraps via createChannelReceiver. This stub
			// reproduces the native side by routing through the same receiver.
			const receiver = createChannelReceiver(onEvent);
			script((envelope: unknown) => receiver.push(envelope));
			return { id: 1, dispose: () => undefined };
		},
	};
}

test("doStream answers through enveloped deliveries (reported bug, fixed)", async () => {
	const transport = envelopedTransport((emit) => {
		queueMicrotask(() => {
			emit({ message: { type: "text_delta", delta: "Hi! " }, index: 0 });
			emit({
				message: { type: "text_delta", delta: "How can I help?" },
				index: 1,
			});
			emit({ message: { type: "done", finish_reason: "stop" }, index: 2 });
			emit({ end: true, index: 3 });
		});
	});
	const model = createGatewayModel({
		providerId: "openrouter",
		model: "x/y",
		transport,
	});
	const { stream } = await model.doStream({
		prompt: [{ role: "user", content: [{ type: "text", text: "hi" }] }],
	});
	const reader = stream.getReader();
	const parts: unknown[] = [];
	for (;;) {
		const { done, value } = await reader.read();
		if (done) break;
		parts.push(value);
	}
	const kinds = parts.map((p) => (p as { type?: string }).type);
	assert.ok(kinds.includes("text-delta"), `expected text-delta, got ${kinds}`);
	assert.ok(kinds.includes("finish"), `expected finish, got ${kinds}`);
	assert.ok(
		!kinds.includes("error"),
		`must not end AI_EMPTY_RESPONSE, got ${JSON.stringify(parts)}`,
	);
	const text = parts
		.filter((p) => (p as { type?: string }).type === "text-delta")
		.map((p) => (p as { delta?: string }).delta ?? "")
		.join("");
	assert.equal(text, "Hi! How can I help?");
});

test("enveloped out-of-order text reassembles before done", async () => {
	const transport = envelopedTransport((emit) => {
		queueMicrotask(() => {
			emit({ message: { type: "text_delta", delta: "B" }, index: 1 });
			emit({ message: { type: "text_delta", delta: "A" }, index: 0 });
			emit({ message: { type: "done", finish_reason: "stop" }, index: 2 });
			emit({ end: true, index: 3 });
		});
	});
	const model = createGatewayModel({
		providerId: "openrouter",
		model: "x/y",
		transport,
	});
	const { stream } = await model.doStream({
		prompt: [{ role: "user", content: [{ type: "text", text: "hi" }] }],
	});
	const reader = stream.getReader();
	const parts: unknown[] = [];
	for (;;) {
		const { done, value } = await reader.read();
		if (done) break;
		parts.push(value);
	}
	const text = parts
		.filter((p) => (p as { type?: string }).type === "text-delta")
		.map((p) => (p as { delta?: string }).delta ?? "")
		.join("");
	assert.equal(text, "AB");
});
