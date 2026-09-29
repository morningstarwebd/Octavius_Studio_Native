"use client";

import { buildBrowserContext } from "@/features/browser-agent/browser-context";
import { useChat } from "@ai-sdk/react";
import { DirectChatTransport, ToolLoopAgent, stepCountIs } from "ai";
import { useEffect, useMemo, useRef } from "react";
import { toast } from "sonner";
import { createAgentModel } from "../model-client";
import {
	beginRun,
	cancelRun,
	getRunTelemetry,
	isCurrentRun,
	onTransition,
} from "../runtime/agent-run";
import {
	beginAgentRun,
	endAgentRun,
	recordAgentStep,
	withAgentTaskEnvelope,
} from "../runtime/agent-tasks";
import { buildProjectDigest } from "../runtime/context-digest";
import { type ContextMode, planContext } from "../runtime/context-plan";
import {
	type QueuedVisionFrame,
	useVisionQueue,
} from "../runtime/frame-capture";
import { getToolSupport } from "../runtime/model-capabilities";
import { recordAgentPlan, recordUsageStep } from "../runtime/usage-store";
import { safeError } from "../security/credentials";
import { composePersonalization } from "../skills/skills-store";
import { useAIStore } from "../store/ai-store";
import {
	extractPlanningText,
	isActionableRequest,
	isTrivialIntent,
	noToolsNotice,
	planCapabilities,
	planRequest,
} from "../tools/capability-planner";
import {
	MAX_AGENT_STEPS,
	SYSTEM_PROMPT,
	buildEditorTools,
} from "../tools/registry";
import type { AIConnectionConfig } from "../types";
import { inertCancelledParts } from "../ui/cancel-parts";

const EMPTY_CONFIG: AIConnectionConfig = {
	id: "custom",
	label: "",
	// Inert disconnected sentinel. It must pass Layer-3 shape validation
	// (custom + non-empty URL) so the agent object can exist while
	// disconnected. Guarded send paths (`sendWithRun`, vision drain) refuse
	// to transmit without a live connection, so this never reaches the vault
	// (which would reject it as AI_NOT_CONFIGURED for provider "custom").
	baseUrl: "https://localhost.invalid/v1",
	model: "",
	transport: "browser",
};

/** Extract a pending vision frame and shape it as a user message with image parts. */
function visionMessage(frame: QueuedVisionFrame) {
	return {
		text: `[SYSTEM-DELIVERED FRAME ${frame.id} @ ${Math.round(frame.timeMs)}ms — source: ${frame.source}]\nAnalyze this frame against the earlier inspect_frame question: "${frame.question}". Report concrete visual findings (clipping, readability, composition, artifacts) and whether the goal looks achieved.`,
		files: [
			{
				type: "file" as const,
				mediaType: frame.mediaType,
				filename: `${frame.id}.jpg`,
				url: frame.dataUrl,
			},
		],
	};
}

export function useAgentChat() {
	const connection = useAIStore((s) => s.connection);
	const sendTools = useAIStore((s) => s.sendTools);
	// P0-B: generation owned by the latest sendWithRun. prepareStep reads it
	// at STEP time (not memo time), so a superseded or cancelled run aborts
	// instead of transmitting another provider request.
	const activeGeneration = useRef<number | null>(null);

	const tools = useMemo(() => {
		if (!sendTools) return {};
		const cfg = useAIStore.getState().connection;
		return withAgentTaskEnvelope(buildEditorTools(), {
			model: cfg?.model ?? null,
			provider: cfg?.id ?? null,
		});
	}, [connection, sendTools]);

	const agent = useMemo(() => {
		const cfg: AIConnectionConfig | null = connection ?? null;
		const isFree = Boolean(
			cfg?.model && (cfg.model.includes("free") || cfg.model === "big-pickle"),
		);
		try {
			return new ToolLoopAgent({
				instructions: SYSTEM_PROMPT,
				model: cfg ? createAgentModel(cfg) : createAgentModel(EMPTY_CONFIG),
				tools,
				stopWhen: stepCountIs(isFree ? 12 : MAX_AGENT_STEPS),
				// P0-D: no blind SDK retries — free-model 429s tripled traffic.
				// Retries are status-aware and gateway-owned (ai/gateway.rs).
				maxRetries: 0,
				prepareStep: async ({ messages }) => {
					// P0-B: stale/cancelled runs never reach the provider. A
					// newer beginRun (generation bump) or a user Stop
					// (cancelRun) makes isCurrentRun false; throwing AbortError
					// ends this step without another request.
					const gen = activeGeneration.current;
					if (gen == null || !isCurrentRun(gen)) {
						throw new DOMException("Aborted", "AbortError");
					}
					// ── LAYER 1+2: classify and plan FIRST (pure string work,
					// no I/O). The control plane decides what the request is
					// before it pays to build anything for it.
					//
					// GATE 6: capability-scoped tools. The agent object holds
					// the full registry, but each provider request sends only
					// the deterministic plan's union (verified: the SDK filters
					// `activeTools` into the per-step request payload). The
					// plan derives from the latest plannable user text —
					// system-delivered vision frames are skipped so a mid-task
					// frame cannot collapse a web/media plan to editor_core.
					// Chat-only mode (no tools attached) sends no override.
					const attached = Object.keys(tools).length > 0;
					let mode: ContextMode = "agent";
					let profiles: string[] = ["editor_core"];
					let activeTools: string[] | undefined;
					let notice = "";
					if (!attached) {
						mode = "chat-only";
						profiles = [];
					} else {
						const planningText = extractPlanningText(messages);
						// P2: deterministic trivial-intent fast path. Pure
						// chatter ("hi", "thanks") runs the SAME ToolLoopAgent
						// with zero tools — no planner scoring, no tool
						// payload, no reasoning essay. Anything ambiguous
						// falls through.
						if (isTrivialIntent(planningText)) {
							mode = "trivial";
							profiles = ["editor_core"];
							activeTools = [];
							// GATE 7: ledger the zero-tool grant.
							recordAgentPlan(profiles, 0);
						} else {
							// P1: known tool-less model — the session cache
							// (probe + observed 400s) says this model cannot
							// call functions. Never build a tool payload;
							// classify intent so an actionable ask gets the
							// cannot-execute notice instead of fake success,
							// while chatter answers normally.
							const liveCfg = useAIStore.getState().connection;
							const toolSupport = liveCfg
								? getToolSupport(liveCfg.id, liveCfg.model)
								: null;
							if (toolSupport === false) {
								mode = "chat-only";
								const pre = planCapabilities(planningText, null);
								profiles = pre.profiles;
								const actionable = isActionableRequest(
									planningText,
									pre.profiles,
								);
								notice = noToolsNotice(actionable, liveCfg?.model ?? "");
								activeTools = [];
								// GATE 7: ledger the zero-tool grant.
								recordAgentPlan([], 0);
							} else {
								const request = planRequest(planningText, null, tools);
								profiles = request.profiles;
								activeTools = request.activeTools;
								// GATE 7: ledger what this provider request carries.
								recordAgentPlan(request.profiles, request.activeTools.length);
							}
						}
					}
					// ── LAYER 3: build only the context this plan will use.
					// `browser` costs an async round-trip per step; `digest`
					// walks the whole editor store. Neither is built when the
					// plan cannot act on it.
					const ctx = planContext({ mode, profiles });
					const personal = ctx.personalization ? composePersonalization() : "";
					const digest = ctx.digest ? buildProjectDigest() : "";
					const browserContext = ctx.browser ? await buildBrowserContext() : "";
					const block = [
						personal ? `ACTIVE PERSONALIZATION:\n${personal}` : "",
						digest
							? `LIVE PROJECT DIGEST (auto-injected, current as of this step):\n${digest}`
							: "",
						browserContext,
					]
						.filter(Boolean)
						.join("\n\n");
					const instructions = block
						? `${SYSTEM_PROMPT}\n\n${block}\n\n${notice}`.trimEnd()
						: `${SYSTEM_PROMPT}\n\n${notice}`.trimEnd();
					if (activeTools === undefined) return { instructions };
					return { instructions, activeTools };
				},
				onStepFinish: (step: unknown) => {
					const usage = (
						step as { usage?: { inputTokens?: number; outputTokens?: number } }
					)?.usage;
					const input = usage?.inputTokens ?? 0;
					const output = usage?.outputTokens ?? 0;
					recordAgentStep({ inputTokens: input, outputTokens: output });
					recordUsageStep(connection?.model ?? null, input, output);
				},
			});
		} catch (e) {
			safeError("agent", e);
			return null;
		}
	}, [connection, tools]);
	const transport = useMemo(
		() => (agent ? new DirectChatTransport({ agent }) : null),
		[agent],
	);

	const chat = useChat({
		id: "editor-ai",
		// transport is always defined because the agent is always built (from the
		// null-model agent when disconnected; sends fail gracefully upstream).
		// biome-ignore lint/style/noNonNullAssertion: pre-existing invariant, see comment above.
		transport: transport!,
		// After the user responds to a tool-approval prompt, automatically resume
		// the agent loop so it can continue executing (otherwise it stalls until
		// the user sends a new message). Only auto-send when the last assistant
		// message has resolved an approval and no approvals remain pending.
		sendAutomaticallyWhen: ({ messages }) => {
			const last = messages[messages.length - 1];
			if (!last || last.role !== "assistant") return false;
			const parts = (last.parts as Array<{ state?: string }>) ?? [];
			const hasResponded = parts.some((p) => p.state === "approval-responded");
			const hasPending = parts.some((p) => p.state === "approval-requested");
			if (!hasResponded || hasPending) return false;
			// P0-B: never auto-resume after Stop. A cancelled/finished run
			// reads as null telemetry, which blocks the resume.
			if (getRunTelemetry() === null) return false;
			return true;
		},
		onFinish: ({
			isAbort,
			isError,
		}: { isAbort?: boolean; isError?: boolean }) => {
			endAgentRun(isAbort ? "aborted" : isError ? "error" : "completed");
			// P0-B: close the run lifecycle so later gates read idle. The
			// terminal transition also releases the vision drain.
			const telemetry = getRunTelemetry();
			if (telemetry) onTransition(telemetry.runId, "done");
			activeGeneration.current = null;
			// Safety net for aborts that did not originate in stopRun, and for a
			// snapshot that landed between abort and the Stop sweep. A no-op when
			// the transcript is already clean.
			if (isAbort) {
				try {
					chat.setMessages((current) => inertCancelledParts(current));
				} catch {
					// Same contract as stopRun: cleanup must never become an error.
				}
			}
		},
		onError: () => {
			endAgentRun("error");
			const telemetry = getRunTelemetry();
			if (telemetry) onTransition(telemetry.runId, "done");
			activeGeneration.current = null;
		},
	});

	// Drain the vision queue: captured frames are delivered as user messages so
	// vision-capable models can actually see them. Skipped while disconnected
	// so the inert sentinel config is never transmitted (Rust would reject it
	// as AI_NOT_CONFIGURED for provider "custom").
	// P0-B: also skipped unless the current run is active AND the chat status
	// allows it — after Stop there is no resend.
	const { sendMessage, status: chatStatus } = chat;
	const statusRef = useRef(chatStatus);
	statusRef.current = chatStatus;
	useEffect(() => {
		const t = setInterval(() => {
			if (!useAIStore.getState().connection) return;
			const telemetry = getRunTelemetry();
			if (!telemetry) return;
			if (!isCurrentRun(telemetry.generation)) return;
			const st = statusRef.current;
			if (st !== "streaming" && st !== "submitted") return;
			const q = useVisionQueue.getState();
			if (!q.frames.length) return;
			const frame = q.consume();
			// `void promise` is NOT handling: a user-initiated stop rejects this
			// with AbortError, which reached the dev overlay as an unhandled
			// rejection. Swallow the expected abort, surface anything else.
			if (frame)
				void sendMessage(visionMessage(frame) as never)?.catch?.(
					() => undefined,
				);
		}, 600);
		return () => clearInterval(t);
	}, [sendMessage]);

	/** Wrapped send: opens a run-ledger entry per agent request (task granularity lives in agent-tasks). */
	const sendWithRun = (params: { text: string }) => {
		if (!connection) {
			// No live provider snapshot: never transmit (the disconnected
			// sentinel would fail in Rust as AI_NOT_CONFIGURED). The input is
			// already disabled while disconnected; this covers programmatic
			// sends. Never throws — callers ignore the return value.
			toast.error(
				"No AI provider connected — open AI settings to connect one.",
			);
			return Promise.resolve(undefined);
		}
		// P0-B: every send owns a fresh run generation. Stale steps and the
		// vision drain compare against it and abort when superseded.
		const { generation } = beginRun();
		activeGeneration.current = generation;
		beginAgentRun(params.text, {
			model: connection?.model ?? null,
			provider: connection?.id ?? null,
		});
		// The returned promise is handed to callers who do not (and should not)
		// have to handle an AbortError for a deliberate stop, so normalize it to
		// a resolved promise. Genuine failures still surface through `onError`.
		//
		// The catch is also the LAST GUARD on the run lifecycle: `isBusy` is
		// derived from the AgentRun reaching a terminal state, so a rejection
		// that never reached `onError` must close the run itself or the panel
		// would stay busy forever. When the run is ALREADY terminal (Stop,
		// `onError`, `onFinish`) this is a no-op — those paths own the ledger
		// and their own status label.
		const closeRun = () => {
			const telemetry = getRunTelemetry();
			if (!telemetry) return;
			endAgentRun("error");
			onTransition(telemetry.runId, "done");
			activeGeneration.current = null;
		};
		try {
			const pending = sendMessage(params as never) as unknown;
			if (pending && typeof (pending as Promise<void>).catch === "function") {
				return (pending as Promise<void>).catch(() => {
					closeRun();
					return undefined;
				});
			}
			return pending;
		} catch {
			// A synchronous throw never reaches `onError` either.
			closeRun();
			return Promise.resolve(undefined);
		}
	};

	/**
	 * P0-B Stop as lifecycle primitive: abort the SDK request AND move the
	 * AgentRun to terminal `cancelled` so prepareStep, the vision drain, and
	 * the auto-resume gate all observe the stop. Raw `stop` is preserved on
	 * the returned object for any direct SDK use.
	 *
	 * The abort also freezes the transcript: `runUpdateMessageJob` returns
	 * early once the signal is aborted, so whatever tool part was parked in
	 * `input-streaming` / `input-available` / `approval-requested` would stay
	 * there forever. Sweep it to an inert terminal state so nothing downstream
	 * reads the cancelled run as still alive.
	 */
	const stopRun = () => {
		try {
			const result = chat.stop() as unknown;
			if (result && typeof (result as Promise<void>)?.catch === "function") {
				void (result as Promise<void>).catch(() => undefined);
			}
		} catch {
			// A synchronous throw from stop is equally expected.
		}
		cancelRun("user-stop");
		try {
			chat.setMessages((current) => inertCancelledParts(current));
		} catch {
			// The run is already cancelled; a transcript sweep that cannot run
			// must never turn a Stop into an error.
		}
	};

	return {
		...chat,
		sendMessage: sendWithRun,
		stopRun,
		hasConnection: Boolean(connection),
	};
}
