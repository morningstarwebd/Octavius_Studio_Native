/**
 * gateway-model.ts — `LanguageModelV3` backed by the Rust AI Gateway.
 *
 * Agent X (ToolLoopAgent) believes it talks to a model directly. In reality
 * every call is translated here from AI-SDK V3 semantics to an
 * OpenAI-compatible body, forwarded verbatim by Rust (which attaches the
 * vault credential), and translated back. Provider quirks stay in
 * Rust `providers.rs`; this file owns *only* AI-SDK semantics.
 *
 * Shapes verified against the installed `ai@7.0.83` /
 * `@ai-sdk/provider@4.0.8` `.d.ts` — not from memory. If the SDK is
 * upgraded, the compiler (not runtime) reports drift, because every V3 type
 * below is imported, never redeclared.
 */
import type {
	LanguageModelV3,
	LanguageModelV3CallOptions,
	LanguageModelV3Content,
	LanguageModelV3FinishReason,
	LanguageModelV3GenerateResult,
	LanguageModelV3Prompt,
	LanguageModelV3StreamPart,
	LanguageModelV3Usage,
	SharedV3Warning,
} from "@ai-sdk/provider";
import {
	type GatewayEvent,
	type GatewayLlmResponse,
	type GatewayTransport,
	gatewayGenerate,
	gatewayStream,
	nativeTransport,
} from "./gateway-client";

export interface GatewayModelConfig {
	providerId: string;
	model: string;
	baseUrl?: string;
	headers?: Record<string, string>;
	transport?: GatewayTransport;
}

/** Fired on the global scope when a stream is silent past the first-token budget. */
export const AI_SLOW_EVENT = "octavius:ai-slow";

/** Budgets are module-level (not per-call) so tests can shrink them. */
export let gatewayFirstTokenMs = 45_000;
export let gatewayHardCapMs = 180_000;

/** Test-only budget override (ES module bindings are read-only to importers). */
export function __setGatewayBudgetsForTests(firstMs: number, capMs: number) {
	gatewayFirstTokenMs = firstMs;
	gatewayHardCapMs = capMs;
}

type OpenAIMessage = Record<string, unknown>;
type OpenAITool = Record<string, unknown>;

function dataToDataUrl(
	data: Uint8Array | string | URL,
	mediaType?: string,
): string {
	if (typeof data === "string") return data;
	if (data instanceof URL) return data.href;
	const bytes = data instanceof Uint8Array ? data : new Uint8Array();
	let binary = "";
	for (const byte of bytes) binary += String.fromCharCode(byte);
	const mime = mediaType ?? "application/octet-stream";
	return `data:${mime};base64,${btoa(binary)}`;
}

/** V3 prompt → OpenAI-compatible messages. Returns dropped-part warnings. */
export function translatePrompt(prompt: LanguageModelV3Prompt): {
	messages: OpenAIMessage[];
	warnings: SharedV3Warning[];
} {
	const messages: OpenAIMessage[] = [];
	const warnings: SharedV3Warning[] = [];
	for (const message of prompt) {
		if (message.role === "system") {
			messages.push({ role: "system", content: message.content });
			continue;
		}
		if (message.role === "user") {
			const content: unknown[] = [];
			for (const part of message.content) {
				if (part.type === "text") {
					content.push({ type: "text", text: part.text });
				} else if (part.type === "file") {
					content.push({
						type: "image_url",
						image_url: { url: dataToDataUrl(part.data, part.mediaType) },
					});
				}
			}
			messages.push({ role: "user", content });
			continue;
		}
		if (message.role === "assistant") {
			const texts: string[] = [];
			const toolCalls: unknown[] = [];
			for (const part of message.content) {
				if (part.type === "text") texts.push(part.text);
				else if (part.type === "tool-call") {
					toolCalls.push({
						id: part.toolCallId,
						type: "function",
						function: { name: part.toolName, arguments: part.input },
					});
				} else if (part.type === "reasoning") {
					warnings.push({
						type: "other",
						message:
							"Reasoning history is not forwarded to OpenAI-compatible providers.",
					});
				}
			}
			const outgoing: OpenAIMessage = {
				role: "assistant",
				content: texts.join("") || null,
			};
			if (toolCalls.length > 0) outgoing.tool_calls = toolCalls;
			messages.push(outgoing);
			continue;
		}
		if (message.role === "tool") {
			for (const part of message.content) {
				if (part.type === "tool-result") {
					messages.push({
						role: "tool",
						tool_call_id: part.toolCallId,
						content:
							typeof part.output === "string"
								? part.output
								: JSON.stringify(part.output),
					});
				}
			}
		}
	}
	return { messages, warnings };
}

/** V3 tools → OpenAI-compatible tools. Provider-defined tools are skipped. */
export function translateTools(tools: LanguageModelV3CallOptions["tools"]): {
	tools?: OpenAITool[];
	warnings: SharedV3Warning[];
} {
	const warnings: SharedV3Warning[] = [];
	if (!tools || tools.length === 0) return { warnings };
	const outgoing: OpenAITool[] = [];
	for (const tool of tools) {
		if (tool.type !== "function") {
			warnings.push({
				type: "other",
				message: `Provider-defined tool '${tool.type}' is not supported over the gateway and was skipped.`,
			});
			continue;
		}
		outgoing.push({
			type: "function",
			function: {
				name: tool.name,
				description: tool.description,
				parameters: tool.inputSchema,
				...(tool.strict !== undefined ? { strict: tool.strict } : {}),
			},
		});
	}
	return { tools: outgoing.length > 0 ? outgoing : undefined, warnings };
}

export function mapFinishReason(
	raw: string | null | undefined,
): LanguageModelV3FinishReason {
	switch (raw) {
		case "stop":
			return { unified: "stop", raw: raw ?? undefined };
		case "length":
			return { unified: "length", raw: raw ?? undefined };
		case "tool_calls":
			return { unified: "tool-calls", raw: raw ?? undefined };
		case "content_filter":
			return { unified: "content-filter", raw: raw ?? undefined };
		default:
			return { unified: "other", raw: raw ?? undefined };
	}
}

export function mapUsage(
	usage?: { input_tokens: number; output_tokens: number } | null,
): LanguageModelV3Usage {
	return {
		inputTokens: {
			total: usage?.input_tokens,
			noCache: undefined,
			cacheRead: undefined,
			cacheWrite: undefined,
		},
		outputTokens: {
			total: usage?.output_tokens,
			text: undefined,
			reasoning: undefined,
		},
	};
}

function mapMessageToContent(
	message: Record<string, unknown>,
): LanguageModelV3Content[] {
	const content: LanguageModelV3Content[] = [];
	const text = (message.content as string | null) ?? null;
	if (typeof text === "string" && text.length > 0) {
		content.push({ type: "text", text });
	}
	const toolCalls =
		(message.tool_calls as
			| Array<{
					id?: string;
					function?: { name?: string; arguments?: string };
			  }>
			| undefined) ?? [];
	for (const call of toolCalls) {
		content.push({
			type: "tool-call",
			toolCallId: call.id ?? `tool-${content.length}`,
			toolName: call.function?.name ?? "unknown",
			input: call.function?.arguments ?? "{}",
		});
	}
	return content;
}

/**
 * Create the gateway-backed model. `transport` defaults to native Tauri IPC;
 * conformance tests inject a stub — no live key required.
 */
export function createGatewayModel(
	config: GatewayModelConfig,
): LanguageModelV3 {
	const transport: GatewayTransport = config.transport ?? nativeTransport;

	const buildBody = (options: LanguageModelV3CallOptions) => {
		const { messages, warnings: promptWarnings } = translatePrompt(
			options.prompt,
		);
		const { tools, warnings: toolWarnings } = translateTools(options.tools);
		return {
			body: {
				providerId: config.providerId,
				baseUrl: config.baseUrl,
				headers: config.headers,
				model: config.model,
				messages,
				tools,
				max_tokens: options.maxOutputTokens,
				temperature: options.temperature,
			},
			warnings: [...promptWarnings, ...toolWarnings] as SharedV3Warning[],
		};
	};

	/**
	 * Request-contract snapshot: what THIS request carries to the provider.
	 * Logged per call so any failure can answer "what exactly did Agent X
	 * send?" — provider/model/endpoint identity plus payload SHAPE (counts
	 * and byte sizes) only. Never message content, never key material (the
	 * key lives in the Rust vault and never appears in this file).
	 */
	const snapshotRequest = (body: {
		providerId: string;
		baseUrl?: string;
		model: string;
		messages: OpenAIMessage[];
		tools?: OpenAITool[];
	}) => {
		let messagesBytes = 0;
		let toolsBytes = 0;
		try {
			messagesBytes = JSON.stringify(body.messages).length;
			if (body.tools) toolsBytes = JSON.stringify(body.tools).length;
		} catch {
			// Size hints are best-effort; the request itself is unaffected.
		}
		console.log(
			`[ai] request provider=${body.providerId} base=${body.baseUrl ?? "(preset default)"} model=${body.model} ` +
				`msgs=${body.messages.length} msgs_bytes=${messagesBytes} ` +
				`tools=${body.tools?.length ?? 0} tools_bytes=${toolsBytes}`,
		);
	};

	return {
		specificationVersion: "v3",
		provider: "octavius-gateway",
		modelId: `${config.providerId}/${config.model}`,
		supportedUrls: {},

		async doGenerate(
			options: LanguageModelV3CallOptions,
		): Promise<LanguageModelV3GenerateResult> {
			const { body, warnings } = buildBody(options);
			snapshotRequest(body);
			const pending = gatewayGenerate(body, transport);
			if (!pending)
				throw new Error(
					"AI_GATEWAY_UNAVAILABLE: native AI gateway is not reachable",
				);
			let response: GatewayLlmResponse;
			try {
				response = await pending;
			} catch (error) {
				throw new Error(error instanceof Error ? error.message : String(error));
			}
			const finishRaw =
				typeof response.finish_reason === "string"
					? response.finish_reason
					: null;
			return {
				content: mapMessageToContent(response.message ?? {}),
				finishReason: mapFinishReason(finishRaw),
				usage: mapUsage(response.usage),
				warnings,
			};
		},

		async doStream(
			options: LanguageModelV3CallOptions,
		): Promise<{ stream: ReadableStream<LanguageModelV3StreamPart> }> {
			const { body, warnings } = buildBody(options);
			void warnings;
			snapshotRequest(body);
			const stream = new ReadableStream<LanguageModelV3StreamPart>({
				start(controller) {
					let textOpen = false;
					let usage: { input_tokens: number; output_tokens: number } | null =
						null;
					// Provider `index` → V3 call id. First sighting emits
					// tool-input-start; arguments stream as deltas; finish
					// closes every open call.
					const openCalls = new Map<number, string>();
					const textId = "text-0";
					const reasoningId = "reasoning-0";
					let reasoningOpen = false;
					// Progress accounting. A run that ends with no answer at all used
					// to look identical to a hang, so we now say so explicitly.
					// sawToolCall latches tool activity BEFORE closeCalls() clears
					// the openCalls map — checking openCalls.size after the clear
					// would always report "no tool calls" (P0-A).
					let sawText = false;
					let sawReasoning = false;
					let sawToolCall = false;
					const eventCounts: Record<string, number> = {};
					// Discriminators/keys of unrecognized channel payloads (metadata
					// only — values never retained). Reported in the empty-response
					// summary so the dropped SSE shape can be identified BEFORE any
					// parser change is attempted.
					const unknownShapes = new Map<string, number>();

					const closeText = () => {
						if (textOpen) {
							textOpen = false;
							controller.enqueue({ type: "text-end", id: textId });
						}
					};
					// Reasoning-first models emit a long thinking prelude before any
					// answer. Forwarding it as real V3 reasoning parts is what keeps
					// the SDK (and the user) aware the run is alive instead of
					// staring at a silent "Thinking…".
					const closeReasoning = () => {
						if (reasoningOpen) {
							reasoningOpen = false;
							controller.enqueue({ type: "reasoning-end", id: reasoningId });
						}
					};
					const closeCalls = () => {
						for (const id of openCalls.values()) {
							controller.enqueue({ type: "tool-input-end", id });
						}
						openCalls.clear();
					};
					// Hang guards: a silent provider must surface instead of
					// spinning "Thinking…" forever. `markProgress` runs on every
					// gateway event; the slow timer notifies the UI (which owns
					// the nudge copy); the hard cap aborts and errors the stream.
					let settled = false;
					let firstTokenAt: number | null = null;
					let slowTimer: ReturnType<typeof setTimeout> | null = null;
					let capTimer: ReturnType<typeof setTimeout> | null = null;
					const settle = () => {
						settled = true;
						if (slowTimer != null) clearTimeout(slowTimer);
						if (capTimer != null) clearTimeout(capTimer);
						slowTimer = null;
						capTimer = null;
					};
					const markProgress = () => {
						if (firstTokenAt == null) firstTokenAt = Date.now();
					};
					const finish = (raw: string | null) => {
						// Snapshot tool presence BEFORE closeCalls() clears the map.
						const hadToolCalls = sawToolCall || openCalls.size > 0;
						settle();
						closeReasoning();
						closeText();
						closeCalls();
						if (!sawText && !hadToolCalls && !sawReasoning) {
							// The provider finished without producing a single token we
							// could show. Report it instead of ending the run silently.
							// The event breakdown is the diagnosis: `usage done` with
							// nothing else means the provider stopped with no content
							// (common when a reasoning model chokes on a large tool
							// set); `unknown=N` means payloads arrived that no parser
							// recognized — capture `unknown_shapes` first, then write
							// a regression test, then extend the SSE parser. Never
							// guess the shape. Provider HTTP/model/auth errors arrive
							// as `error` events and keep their own classification —
							// they are never converted into AI_EMPTY_RESPONSE.
							const summary =
								Object.entries(eventCounts)
									.map(([kind, count]) => `${kind}=${count}`)
									.join(" ") || "none";
							const unknownDetail =
								unknownShapes.size > 0
									? ` Unknown shapes: ${[...unknownShapes.entries()]
											.map(([shape, count]) => `${shape}×${count}`)
											.join(", ")}.`
									: "";
							console.warn(
								"[ai] gateway stream produced no output",
								eventCounts,
								unknownShapes.size > 0 ? Object.fromEntries(unknownShapes) : "",
							);
							controller.enqueue({
								type: "error",
								error: new Error(
									`AI_EMPTY_RESPONSE: the model finished (reason=${raw ?? "unknown"}) with no text, tool calls, or reasoning. Gateway events: ${summary}.${unknownDetail} Free models often stall on the large editor tool set — try turning OFF 'Send editor tools' in AI settings, or pick another model.`,
								),
							});
							controller.close();
							return;
						}
						controller.enqueue({
							type: "finish",
							usage: mapUsage(usage),
							finishReason: mapFinishReason(raw),
						});
						controller.close();
					};

					const handle = gatewayStream(
						body,
						(event: import("./gateway-client").GatewayEvent) => {
							markProgress();
							eventCounts[event.type] = (eventCounts[event.type] ?? 0) + 1;
							switch (event.type) {
								case "reasoning": {
									sawReasoning = true;
									if (!reasoningOpen) {
										reasoningOpen = true;
										controller.enqueue({
											type: "reasoning-start",
											id: reasoningId,
										});
									}
									controller.enqueue({
										type: "reasoning-delta",
										id: reasoningId,
										delta: event.delta,
									});
									break;
								}
								case "text_delta": {
									if (event.delta.trim().length > 0) sawText = true;
									closeReasoning();
									if (!textOpen) {
										textOpen = true;
										controller.enqueue({ type: "text-start", id: textId });
									}
									if (event.delta.length > 0) {
										controller.enqueue({
											type: "text-delta",
											id: textId,
											delta: event.delta,
										});
									}
									break;
								}
								case "tool_call_delta": {
									sawToolCall = true;
									closeReasoning();
									closeText();
									let id = openCalls.get(event.index);
									if (!id) {
										id = event.id ?? `tool-${event.index}`;
										openCalls.set(event.index, id);
										controller.enqueue({
											type: "tool-input-start",
											id,
											toolName: event.name ?? "unknown",
										});
									}
									if (event.arguments.length > 0) {
										controller.enqueue({
											type: "tool-input-delta",
											id,
											delta: event.arguments,
										});
									}
									break;
								}
								case "usage": {
									usage = {
										input_tokens: event.input_tokens,
										output_tokens: event.output_tokens,
									};
									break;
								}
								case "done": {
									finish(event.finish_reason);
									break;
								}
								case "unknown": {
									// An unrecognized payload: explicitly NOT progress
									// (no saw* flag) and explicitly NOT an error —
									// record its shape for diagnosis. The empty-
									// response guard below reports it.
									const shape = `${event.rawType}:[${event.keys.join(",")}]`;
									unknownShapes.set(shape, (unknownShapes.get(shape) ?? 0) + 1);
									break;
								}
								case "error": {
									settle();
									closeReasoning();
									closeText();
									closeCalls();
									controller.enqueue({
										type: "error",
										error: new Error(event.message),
									});
									controller.close();
									break;
								}
							}
						},
						transport,
					);
					if (!handle) {
						settle();
						controller.enqueue({
							type: "error",
							error: new Error(
								"AI_GATEWAY_UNAVAILABLE: native AI gateway is not reachable",
							),
						});
						controller.close();
						return;
					}
					slowTimer = setTimeout(() => {
						slowTimer = null;
						if (!settled && firstTokenAt == null) {
							try {
								const scope = globalThis as unknown as {
									dispatchEvent?: (event: unknown) => boolean;
								};
								if (
									typeof CustomEvent !== "undefined" &&
									typeof scope.dispatchEvent === "function"
								) {
									scope.dispatchEvent(
										new CustomEvent(AI_SLOW_EVENT, {
											detail: { elapsedMs: gatewayFirstTokenMs },
										}),
									);
								}
							} catch {
								// Non-DOM host (unit tests) — the hard cap below still fires.
							}
						}
					}, gatewayFirstTokenMs);
					capTimer = setTimeout(() => {
						if (settled) return;
						settle();
						try {
							handle.cancel();
						} catch {
							// Cancel is best-effort; the error part below is the signal.
						}
						try {
							controller.enqueue({
								type: "error",
								error: new Error(
									"AI_PROVIDER_TIMEOUT: no response from the provider — the free tier may be queued. Try again or switch models.",
								),
							});
							controller.close();
						} catch {
							// Consumer already gone — nothing to report to.
						}
					}, gatewayHardCapMs);
					options.abortSignal?.addEventListener(
						"abort",
						() => {
							settle();
							handle.cancel();
							try {
								controller.close();
							} catch {
								// Already closed by a terminal event — harmless.
							}
						},
						{ once: true },
					);
					void handle.done.catch((error: unknown) => {
						settle();
						try {
							controller.enqueue({
								type: "error",
								error:
									error instanceof Error ? error : new Error(String(error)),
							});
							controller.close();
						} catch {
							// Consumer already gone — nothing to report to.
						}
					});
				},
			});
			return { stream };
		},
	};
}
