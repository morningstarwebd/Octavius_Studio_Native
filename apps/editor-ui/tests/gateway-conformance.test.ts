import assert from "node:assert/strict";
import { test } from "node:test";
import {
	type GatewayEvent,
	type GatewayTransport,
	__setGraceTimingsForTests,
	gatewayStream,
} from "../src/features/editor/ai/gateway/gateway-client";
import {
	AI_SLOW_EVENT,
	__setGatewayBudgetsForTests,
	createGatewayModel,
	mapFinishReason,
	mapUsage,
	translatePrompt,
	translateTools,
} from "../src/features/editor/ai/gateway/gateway-model";

// Phase 2 conformance spike: prove GatewayEvent → V3 → ToolLoopAgent fidelity
// WITHOUT a live key or Tauri. The stub transport stands in for Rust; the
// V3 shapes below mirror the installed ai@7.0.83 types (never redeclared).

interface StubChannel {
	id: number;
	push: (event: GatewayEvent) => void;
	disposed: boolean;
}

function makeStub(script?: (channel: StubChannel) => void) {
	const calls: Array<{ command: string; args?: Record<string, unknown> }> = [];
	let nextId = 1;
	const channels = new Map<number, StubChannel>();
	const transport: GatewayTransport = {
		invoke<T>(
			command: string,
			args?: Record<string, unknown>,
		): Promise<T> | null {
			calls.push({ command, args });
			if (command === "octavius_ai_stream" && script) {
				const id = (args?.request as { stream_id?: string })?.stream_id ?? "s";
				void id;
			}
			return Promise.resolve(undefined as T);
		},
		registerChannel(onEvent: (event: GatewayEvent) => void) {
			const id = nextId++;
			const channel: StubChannel = {
				id,
				disposed: false,
				push: (event: GatewayEvent) => onEvent(event),
			};
			channels.set(id, channel);
			if (script) script(channel);
			return {
				id,
				dispose: () => {
					channel.disposed = true;
				},
			};
		},
	};
	return { calls, channels, transport };
}

test("translatePrompt maps system/user/file/assistant/tool messages", () => {
	const { messages, warnings } = translatePrompt([
		{ role: "system", content: "Be brief." },
		{
			role: "user",
			content: [
				{ type: "text", text: "Inspect this" },
				{
					type: "file",
					mediaType: "image/jpeg",
					data: "data:image/jpeg;base64,AAA",
				},
			],
		},
		{
			role: "assistant",
			content: [
				{ type: "text", text: "Calling trim" },
				{
					type: "tool-call",
					toolCallId: "c1",
					toolName: "trim_clip",
					input: '{"clipId":"a"}',
				} as never,
			],
		},
		{
			role: "tool",
			content: [
				{
					type: "tool-result",
					toolCallId: "c1",
					toolName: "trim_clip",
					output: "ok",
				} as never,
			],
		},
	]);
	assert.equal(messages.length, 4);
	assert.equal(messages[0]?.role, "system");
	const userContent = messages[1]?.content as Array<Record<string, unknown>>;
	assert.equal(userContent[1]?.type, "image_url");
	const assistant = messages[2] as Record<string, unknown>;
	assert.equal((assistant.tool_calls as unknown[]).length, 1);
	assert.equal(messages[3]?.role, "tool");
	assert.equal(warnings.length, 0);
});

test("translatePrompt drops reasoning with a warning", () => {
	const { warnings } = translatePrompt([
		{
			role: "assistant",
			content: [{ type: "reasoning", text: "hmm" } as never],
		},
	]);
	assert.equal(warnings.length, 1);
});

test("translateTools maps functions and skips provider tools", () => {
	const { tools, warnings } = translateTools([
		{
			type: "function",
			name: "trim_clip",
			description: "Trim",
			inputSchema: { type: "object" },
		},
		{ type: "provider-defined", name: "x" } as never,
	]);
	assert.equal(tools?.length, 1);
	assert.equal(warnings.length, 1);
});

test("mapFinishReason and mapUsage cover the provider surface", () => {
	assert.equal(mapFinishReason("tool_calls").unified, "tool-calls");
	assert.equal(mapFinishReason("stop").unified, "stop");
	assert.equal(mapFinishReason("length").unified, "length");
	assert.equal(mapFinishReason("weird").unified, "other");
	assert.equal(mapFinishReason(null).raw, undefined);
	const usage = mapUsage({ input_tokens: 10, output_tokens: 4 });
	assert.equal(usage.inputTokens.total, 10);
	assert.equal(usage.outputTokens.total, 4);
});

test("doGenerate maps text plus multiple tool calls", async () => {
	const { transport } = makeStub();
	const stubTransport: GatewayTransport = {
		...transport,
		invoke<T>(command: string): Promise<T> | null {
			assert.equal(command, "octavius_ai_generate");
			return Promise.resolve({
				message: {
					content: "Trimming now",
					tool_calls: [
						{
							id: "c1",
							type: "function",
							function: { name: "trim_clip", arguments: '{"a":1}' },
						},
						{
							id: "c2",
							type: "function",
							function: { name: "move_clip", arguments: '{"b":2}' },
						},
					],
				},
				usage: { input_tokens: 120, output_tokens: 30 },
				finish_reason: "tool_calls",
			} as T);
		},
	};
	const model = createGatewayModel({
		providerId: "openai",
		model: "gpt-x",
		transport: stubTransport,
	});
	const result = await model.doGenerate({
		prompt: [{ role: "user", content: [{ type: "text", text: "hi" }] }],
	});
	assert.equal(result.content.length, 3);
	assert.equal(result.finishReason.unified, "tool-calls");
	assert.equal(result.usage.inputTokens.total, 120);
	assert.equal(result.warnings.length, 0);
});

async function collectParts(
	model: ReturnType<typeof createGatewayModel>,
	prompt: Parameters<ReturnType<typeof createGatewayModel>["doStream"]>[0],
) {
	const { stream } = await model.doStream(prompt);
	const reader = stream.getReader();
	const parts: unknown[] = [];
	for (;;) {
		const { done, value } = await reader.read();
		if (done) break;
		parts.push(value);
	}
	return parts;
}

test("doStream replays split tool-call arguments in order", async () => {
	const script = (channel: StubChannel) => {
		queueMicrotask(() => {
			channel.push({ type: "text_delta", delta: "Working " });
			channel.push({
				type: "tool_call_delta",
				index: 0,
				id: "call_1",
				name: "trim_clip",
				arguments: '{"clip',
			});
			channel.push({
				type: "tool_call_delta",
				index: 0,
				arguments: 'Id":"abc"}',
			});
			channel.push({
				type: "tool_call_delta",
				index: 1,
				id: "call_2",
				name: "move_clip",
				arguments: "{}",
			});
			channel.push({ type: "usage", input_tokens: 120, output_tokens: 30 });
			channel.push({ type: "done", finish_reason: "tool_calls" });
		});
	};
	const { transport } = makeStub(script);
	const stubTransport: GatewayTransport = {
		...transport,
		invoke<T>(command: string): Promise<T> | null {
			if (command === "octavius_ai_stream") return Promise.resolve("s1" as T);
			return Promise.resolve(undefined as T);
		},
	};
	const model = createGatewayModel({
		providerId: "openai",
		model: "gpt-x",
		transport: stubTransport,
	});
	const parts = await collectParts(model, {
		prompt: [{ role: "user", content: [{ type: "text", text: "trim it" }] }],
	});
	const types = parts.map((part) => (part as { type: string }).type);
	assert.deepEqual(types, [
		"text-start",
		"text-delta",
		"text-end",
		"tool-input-start",
		"tool-input-delta",
		"tool-input-delta",
		"tool-input-start",
		"tool-input-delta",
		"tool-input-end",
		"tool-input-end",
		"tool-call",
		"tool-call",
		"finish",
	]);
	const start = parts[3] as { id: string; toolName: string };
	assert.equal(start.toolName, "trim_clip");
	const finish = parts[parts.length - 1] as {
		usage: { inputTokens: { total?: number } };
		finishReason: { unified: string };
	};
	assert.equal(finish.finishReason.unified, "tool-calls");
	assert.equal(finish.usage.inputTokens.total, 120);
});

test("P0-A case A: tool-call-only stream (finish_reason=tool_calls) is NOT empty", async () => {
	const script = (channel: StubChannel) => {
		queueMicrotask(() => {
			channel.push({
				type: "tool_call_delta",
				index: 0,
				id: "call_1",
				name: "trim_clip",
				arguments: '{"clipId":"a"',
			});
			channel.push({
				type: "tool_call_delta",
				index: 0,
				arguments: ',"to":8}',
			});
			channel.push({ type: "usage", input_tokens: 9000, output_tokens: 120 });
			channel.push({ type: "done", finish_reason: "tool_calls" });
		});
	};
	const { transport } = makeStub(script);
	const stubTransport: GatewayTransport = {
		...transport,
		invoke<T>(command: string): Promise<T> | null {
			if (command === "octavius_ai_stream") return Promise.resolve("s1" as T);
			return Promise.resolve(undefined as T);
		},
	};
	const model = createGatewayModel({
		providerId: "openai",
		model: "gpt-x",
		transport: stubTransport,
	});
	const parts = await collectParts(model, {
		prompt: [{ role: "user", content: [{ type: "text", text: "trim it" }] }],
	});
	const types = parts.map((part) => (part as { type: string }).type);
	assert.deepEqual(types, [
		"tool-input-start",
		"tool-input-delta",
		"tool-input-delta",
		"tool-input-end",
		"tool-call",
		"finish",
	]);
	const finish = parts[parts.length - 1] as {
		finishReason: { unified: string };
	};
	assert.equal(finish.finishReason.unified, "tool-calls");
});

test("P0-A case B: genuinely empty stream still reports AI_EMPTY_RESPONSE", async () => {
	const script = (channel: StubChannel) => {
		queueMicrotask(() => {
			channel.push({ type: "usage", input_tokens: 10, output_tokens: 1 });
			channel.push({ type: "done", finish_reason: "stop" });
		});
	};
	const { transport } = makeStub(script);
	const stubTransport: GatewayTransport = {
		...transport,
		invoke<T>(command: string): Promise<T> | null {
			if (command === "octavius_ai_stream") return Promise.resolve("s1" as T);
			return Promise.resolve(undefined as T);
		},
	};
	const model = createGatewayModel({
		providerId: "openai",
		model: "gpt-x",
		transport: stubTransport,
	});
	const parts = await collectParts(model, {
		prompt: [{ role: "user", content: [{ type: "text", text: "hi" }] }],
	});
	const types = parts.map((part) => (part as { type: string }).type);
	assert.deepEqual(types, ["error"]);
	const error = parts[0] as { error: Error };
	assert.match(
		String(error.error?.message ?? error.error),
		/AI_EMPTY_RESPONSE/,
	);
});

test("P0-A case C: parallel tool-only calls are all preserved", async () => {
	const script = (channel: StubChannel) => {
		queueMicrotask(() => {
			channel.push({
				type: "tool_call_delta",
				index: 0,
				id: "call_1",
				name: "trim_clip",
				arguments: '{"a":1}',
			});
			channel.push({
				type: "tool_call_delta",
				index: 1,
				id: "call_2",
				name: "move_clip",
				arguments: '{"b":2}',
			});
			channel.push({ type: "usage", input_tokens: 50, output_tokens: 20 });
			channel.push({ type: "done", finish_reason: "tool_calls" });
		});
	};
	const { transport } = makeStub(script);
	const stubTransport: GatewayTransport = {
		...transport,
		invoke<T>(command: string): Promise<T> | null {
			if (command === "octavius_ai_stream") return Promise.resolve("s1" as T);
			return Promise.resolve(undefined as T);
		},
	};
	const model = createGatewayModel({
		providerId: "openai",
		model: "gpt-x",
		transport: stubTransport,
	});
	const parts = await collectParts(model, {
		prompt: [{ role: "user", content: [{ type: "text", text: "do both" }] }],
	});
	const types = parts.map((part) => (part as { type: string }).type);
	assert.deepEqual(types, [
		"tool-input-start",
		"tool-input-delta",
		"tool-input-start",
		"tool-input-delta",
		"tool-input-end",
		"tool-input-end",
		"tool-call",
		"tool-call",
		"finish",
	]);
});

test("doStream surfaces gateway errors and closes", async () => {
	const script = (channel: StubChannel) => {
		queueMicrotask(() => {
			channel.push({ type: "error", message: "AI_AUTH: bad key" });
		});
	};
	const { transport } = makeStub(script);
	const stubTransport: GatewayTransport = {
		...transport,
		invoke<T>(command: string): Promise<T> | null {
			if (command === "octavius_ai_stream") return Promise.resolve("s1" as T);
			return Promise.resolve(undefined as T);
		},
	};
	const model = createGatewayModel({
		providerId: "openai",
		model: "gpt-x",
		transport: stubTransport,
	});
	const parts = await collectParts(model, {
		prompt: [{ role: "user", content: [{ type: "text", text: "hi" }] }],
	});
	assert.equal(parts.length, 1);
	assert.equal((parts[0] as { type: string }).type, "error");
	assert.match((parts[0] as { error: Error }).error.message, /AI_AUTH/);
});

test("gatewayStream cancel calls native cancel and disposes the channel", async () => {
	const fireStream: { current: (() => void) | null } = { current: null };
	const { calls, channels, transport } = makeStub();
	const stubTransport: GatewayTransport = {
		...transport,
		invoke<T>(command: string): Promise<T> | null {
			calls.push({ command });
			if (command === "octavius_ai_stream") {
				return new Promise<T>((resolve) => {
					fireStream.current = () => resolve(undefined as T);
				});
			}
			return Promise.resolve(undefined as T);
		},
	};
	const seen: GatewayEvent[] = [];
	const handle = gatewayStream(
		{
			providerId: "openai",
			model: "gpt-x",
			messages: [],
			streamId: "s-cancel",
		},
		(event) => seen.push(event),
		stubTransport,
	);
	assert.ok(handle);
	assert.equal(channels.size, 1);
	handle.cancel();
	assert.ok(calls.some((call) => call.command === "octavius_ai_cancel"));
	const channel = [...channels.values()][0];
	assert.ok(channel?.disposed);
	fireStream.current?.();
	await handle.done;
	assert.deepEqual(seen, []);
});

test("stream invoke uses Tauri wire shape: camelCase onEvent as __CHANNEL__:<id>", async () => {
	const { calls, transport } = makeStub();
	const handle = gatewayStream(
		{
			providerId: "openai",
			model: "gpt-x",
			messages: [{ role: "user", content: "hi" }],
			streamId: "s-wire",
		},
		() => undefined,
		transport,
	);
	assert.ok(handle);
	await handle.done;
	const call = calls.find((c) => c.command === "octavius_ai_stream");
	assert.ok(call, "expected an octavius_ai_stream invoke");
	const args: Record<string, unknown> = call.args ?? {};
	// Top-level command args are camelCase (Tauri maps to snake_case Rust
	// params); the Channel value is the "__CHANNEL__:<id>" string form.
	assert.match(String(args.onEvent), /^__CHANNEL__:\d+$/);
	assert.ok(!("on_event" in args), "snake_case on_event is rejected by Tauri");
	const request = args.request as Record<string, unknown>;
	assert.equal(request.stream_id, "s-wire");
	assert.ok(!("streamId" in request));
});

test("slow timer notifies the UI when the first token is late", async () => {
	const { transport } = makeStub();
	const seen: unknown[] = [];
	const scope = globalThis as unknown as {
		dispatchEvent?: (event: unknown) => boolean;
	};
	const prev = scope.dispatchEvent;
	scope.dispatchEvent = (event: unknown) => {
		seen.push(event);
		return true;
	};
	__setGatewayBudgetsForTests(20, 150);
	try {
		const model = createGatewayModel({
			providerId: "openai",
			model: "gpt-x",
			transport,
		});
		const { stream } = await model.doStream({
			prompt: [{ role: "user", content: [{ type: "text", text: "hi" }] }],
		});
		// Never settle the Rust side: no events, `done` resolves silently.
		// The slow timer must notify first, then the hard cap must terminate
		// the stream (which also clears the timers so the process can exit).
		const reader = stream.getReader();
		const parts: unknown[] = [];
		for (;;) {
			const { done, value } = await reader.read();
			if (done) break;
			parts.push(value);
			if (parts.length > 8) break;
		}
		const slow = seen.find(
			(event) =>
				typeof CustomEvent !== "undefined" &&
				event instanceof CustomEvent &&
				event.type === AI_SLOW_EVENT,
		);
		assert.ok(slow, "expected an octavius:ai-slow notification");
		const error = parts.find(
			(part) =>
				typeof part === "object" &&
				part !== null &&
				"type" in part &&
				(part as { type: string }).type === "error",
		);
		assert.ok(error, "expected the hard cap to terminate the stream");
	} finally {
		if (prev === undefined) scope.dispatchEvent = undefined;
		else scope.dispatchEvent = prev;
		__setGatewayBudgetsForTests(45_000, 180_000);
	}
});

test("hard cap aborts a permanently silent stream with AI_PROVIDER_TIMEOUT", async () => {
	const { transport } = makeStub();
	__setGatewayBudgetsForTests(10_000, 60);
	try {
		const model = createGatewayModel({
			providerId: "openai",
			model: "gpt-x",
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
			if (parts.length > 8) break;
		}
		const error = parts.find(
			(part) =>
				typeof part === "object" &&
				part !== null &&
				"type" in part &&
				(part as { type: string }).type === "error",
		) as { error: Error } | undefined;
		assert.ok(error, "expected an error stream part from the hard cap");
		assert.match(error.error.message, /AI_PROVIDER_TIMEOUT/);
	} finally {
		__setGatewayBudgetsForTests(45_000, 180_000);
	}
});

// ── Terminal-event delivery (real production bug) ────────────────────────────
// `octavius_ai_stream` returns `Ok(stream_id)` as soon as its loop ends, and
// that invoke response can beat the channel events it already emitted. The
// client used to dispose the channel on invoke resolution, which DROPPED the
// final `error`/`done`: the provider failed in 1.5s and the user waited for
// the 180s hard cap instead. These tests pin the corrected lifetime.
test("an error event arriving AFTER the invoke resolves is still delivered", async () => {
	const { calls, channels, transport } = makeStub();
	const release = { current: null as null | (() => void) };
	const stubTransport: GatewayTransport = {
		...transport,
		invoke<T>(command: string): Promise<T> | null {
			calls.push({ command });
			if (command === "octavius_ai_stream") {
				return new Promise<T>((resolve) => {
					release.current = () => resolve(undefined as T);
				});
			}
			return Promise.resolve(undefined as T);
		},
	};
	const seen: GatewayEvent[] = [];
	const handle = gatewayStream(
		{ providerId: "openai", model: "gpt-x", messages: [], streamId: "s-race" },
		(event) => seen.push(event),
		stubTransport,
	);
	assert.ok(handle);
	// Rust finishes first, THEN the channel message is delivered.
	release.current?.();
	await handle.done;
	const channel = [...channels.values()][0];
	channel?.push({ type: "error", message: "ResourceExhausted: limit reached" });
	assert.equal(
		seen.some((e) => e.type === "error"),
		true,
		"the terminal error must survive even if it lands after the invoke resolves",
	);
	// The channel is disposed once the terminal event is seen.
	assert.equal(channel?.disposed, true);
});

test("a missing terminal event is closed deterministically, not mislabelled", async () => {
	__setGraceTimingsForTests(50, 300);
	try {
		const { calls, transport } = makeStub();
		const stubTransport: GatewayTransport = {
			...transport,
			invoke<T>(command: string): Promise<T> | null {
				calls.push({ command });
				return Promise.resolve(undefined as T);
			},
		};
		const seen: GatewayEvent[] = [];
		const handle = gatewayStream(
			{
				providerId: "openai",
				model: "gpt-x",
				messages: [],
				streamId: "s-nograce",
			},
			(event) => seen.push(event),
			stubTransport,
		);
		assert.ok(handle);
		await handle.done;
		// Nothing at all arrived -> that IS a failure and must say so.
		await new Promise((resolve) => setTimeout(resolve, 900));
		const empty = seen.find((e) => e.type === "error");
		assert.ok(empty, "expected an empty-stream error when zero events arrived");
		assert.match(
			String((empty as { message: string }).message),
			/AI_EMPTY_STREAM/,
		);
	} finally {
		__setGraceTimingsForTests(2000, 10_000);
	}
});

test("deltas without a terminal event finish normally, keeping their content", async () => {
	__setGraceTimingsForTests(50, 300);
	try {
		// The provider ended (the command returned) but its `done` never reached the
		// callback. Reporting TRUNCATED overwrote real answers; the correct outcome
		// is to close the stream so the content the user already received is kept.
		const { transport } = makeStub((channel) => {
			setTimeout(() => channel.push({ type: "text_delta", delta: "Hello" }), 5);
		});
		const seen: GatewayEvent[] = [];
		const handle = gatewayStream(
			{
				providerId: "openai",
				model: "gpt-x",
				messages: [],
				streamId: "s-partial",
			},
			(event) => seen.push(event),
			transport,
		);
		assert.ok(handle);
		await handle.done;
		await new Promise((resolve) => setTimeout(resolve, 900));
		assert.equal(
			seen.some((e) => e.type === "error"),
			false,
			"a partial-but-real answer must not be reported as an error",
		);
		assert.ok(
			seen.some((e) => e.type === "done"),
			"the stream must be closed so the answer is kept",
		);
		assert.ok(seen.some((e) => e.type === "text_delta" && e.delta === "Hello"));
	} finally {
		__setGraceTimingsForTests(2000, 10_000);
	}
});

test("the grace waits while events are still landing, then closes", async () => {
	// A fixed cutoff fired while late deltas were still crossing the bridge and
	// reported AI_EMPTY_RESPONSE for answers that were merely slow. The grace
	// must re-arm while events arrive and only close on quiet.
	__setGraceTimingsForTests(150, 5000);
	try {
		const { transport } = makeStub((channel) => {
			setTimeout(() => channel.push({ type: "text_delta", delta: "late" }), 5);
			setTimeout(
				() => channel.push({ type: "text_delta", delta: " arrival" }),
				450,
			);
		});
		const seen: GatewayEvent[] = [];
		const handle = gatewayStream(
			{
				providerId: "openai",
				model: "gpt-x",
				messages: [],
				streamId: "s-slow-bridge",
			},
			(event) => seen.push(event),
			transport,
		);
		assert.ok(handle);
		await handle.done;
		await new Promise((resolve) => setTimeout(resolve, 2500));
		assert.ok(
			seen.some((e) => e.type === "text_delta" && e.delta === " arrival"),
			"a delta landing after the first grace tick must still be kept",
		);
		assert.ok(
			seen.some((e) => e.type === "done"),
			"the stream must still close once the channel goes quiet",
		);
		assert.equal(
			seen.some((e) => e.type === "error"),
			false,
			"slow-but-real content must not be reported as an error",
		);
	} finally {
		__setGraceTimingsForTests(2000, 10_000);
	}
});

test("P0-4: toolChoice is forwarded to the gateway request as OpenAI tool_choice", async () => {
	const { calls, transport } = makeStub();
	const stubTransport: GatewayTransport = {
		...transport,
		invoke<T>(
			command: string,
			args?: Record<string, unknown>,
		): Promise<T> | null {
			calls.push({ command, args });
			return Promise.resolve({
				message: { content: "done" },
				finish_reason: "stop",
			} as T);
		},
	};
	const model = createGatewayModel({
		providerId: "openai",
		model: "gpt-x",
		transport: stubTransport,
	});

	await model.doGenerate({
		prompt: [{ role: "user", content: [{ type: "text", text: "aggressive" }] }],
		toolChoice: { type: "tool", toolName: "remove_silence" },
	});
	const gen = calls.find((c) => c.command === "octavius_ai_generate");
	assert.ok(gen, "generate invoke captured");
	const request = gen.args?.request as Record<string, unknown>;
	assert.deepEqual(request.tool_choice, {
		type: "function",
		function: { name: "remove_silence" },
	});

	// Without a toolChoice the field is absent entirely (provider default).
	calls.length = 0;
	await model.doGenerate({
		prompt: [{ role: "user", content: [{ type: "text", text: "hi" }] }],
	});
	const gen2 = calls.find((c) => c.command === "octavius_ai_generate");
	const request2 = gen2?.args?.request as Record<string, unknown>;
	assert.equal("tool_choice" in request2, false);
});
