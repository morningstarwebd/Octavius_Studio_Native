"use client";

import { browserService } from "@/features/browser-agent/browser-agent-client";
import { buildBrowserContext } from "@/features/browser-agent/browser-context";
import { useChat } from "@ai-sdk/react";
import { DirectChatTransport, ToolLoopAgent, stepCountIs } from "ai";
import { useEffect, useMemo, useRef } from "react";
import { toast } from "sonner";
import { createAgentModel } from "../model-client";
import { resolveAgentReadiness } from "../runtime/agent-readiness";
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
	getActiveAgentRun,
	recordAgentStep,
	withAgentTaskEnvelope,
} from "../runtime/agent-tasks";
import { aiTrace, byteSize, kv } from "../runtime/ai-trace";
import {
	escalateGrant,
	initRunGrant,
	releaseRunGrant,
} from "../runtime/capability-grant";
import { buildProjectDigest } from "../runtime/context-digest";
import { type ContextMode, planContext } from "../runtime/context-plan";
import {
	type QueuedVisionFrame,
	useVisionQueue,
} from "../runtime/frame-capture";
import {
	type PendingTask,
	consumePending,
	getLatestPending,
	resolvePendingAnswer,
} from "../runtime/pending-tasks";
import {
	answerOpenIntent,
	applyReply,
	closeResearchIntent,
	getOpenResearchIntent,
	isResolved,
	looksLikeConstraintAnswer,
	openResearchIntent,
	renderIntentBlock,
	resolveConstraints,
} from "../runtime/research-intake";
import {
	getTaskContext,
	renderTaskContextBlock,
} from "../runtime/task-context";
import { recordAgentPlan, recordUsageStep } from "../runtime/usage-store";
import { safeError } from "../security/credentials";
import { composePersonalization } from "../skills/skills-store";
import { useAIStore } from "../store/ai-store";
import {
	composeToolNames,
	isBrowserFirstResearchRequest,
	isWebMediaResearchRequest,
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
import type { ToolProfileId } from "../tools/tool-profiles";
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

/** The most recent user-authored text, used to answer a pending question. */
function latestUserText(messages: unknown): string {
	if (!Array.isArray(messages)) return "";
	for (let i = messages.length - 1; i >= 0; i -= 1) {
		const m = messages[i] as { role?: string; content?: unknown };
		if (m?.role !== "user") continue;
		const text = extractPlanningText([m]);
		if (text) return text;
	}
	return "";
}

/**
 * Fold the user's answer into the pending task's already-resolved arguments so
 * the ORIGINAL tool can be re-invoked with a complete input.
 */
function mergePendingAnswer(
	pending: PendingTask,
	value: string,
): Record<string, unknown> {
	const args: Record<string, unknown> = { ...pending.resolved };
	for (const field of pending.missing) {
		// A selection answer is an object id; a clarification answer is a value.
		args[field] = value;
	}
	return args;
}

/**
 * The instruction block for a pending question.
 *
 * The LLM phrases the question naturally — this text only supplies the machine
 * facts (which task, which tool, what was already decided) so it does not have
 * to reconstruct them from chat history.
 */
function renderPendingInstruction(
	pending: PendingTask,
	answer: string | null,
): string {
	if (answer === null) {
		return [
			"OPEN QUESTION — the previous reply did not answer it. Ask it again, naturally, and do NOT perform any action:",
			`question: ${pending.question}`,
			...(pending.candidates?.length
				? [
						`candidates: ${pending.candidates
							.map((c, i) => `${i + 1}. ${c.name}`)
							.join("; ")}`,
					]
				: []),
			...(pending.choices?.length
				? [`options: ${pending.choices.join(", ")}`]
				: []),
		].join("\n");
	}
	return [
		"RESUME THE OPEN TASK — do not start a new one.",
		`task: ${pending.intent}`,
		`next action: call ${pending.tool} with ${JSON.stringify(
			mergePendingAnswer(pending, answer),
		)}`,
		"then verify the result and report what actually happened.",
	].join("\n");
}

export function useAgentChat() {
	const connection = useAIStore((s) => s.connection);
	// P0-B: generation owned by the latest sendWithRun. prepareStep reads it
	// at STEP time (not memo time), so a superseded or cancelled run aborts
	// instead of transmitting another provider request.
	const activeGeneration = useRef<number | null>(null);
	// AX-8: abort handle for a readiness probe currently awaited inside
	// prepareStep, so Stop interrupts the wait instead of hanging on it.
	const probeAbort = useRef<AbortController | null>(null);

	// Agent X is always an agent. The tool registry is built unconditionally:
	// there is no user-facing switch that can turn the agent into a plain chat
	// client. Whether tool calling can actually OCCUR is decided by model
	// capability (auto-probed, cached per provider+model) inside prepareStep,
	// never by product settings.
	const tools = useMemo(() => {
		const cfg = useAIStore.getState().connection;
		return withAgentTaskEnvelope(buildEditorTools(), {
			model: cfg?.model ?? null,
			provider: cfg?.id ?? null,
		});
	}, [connection]);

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
					// Set only when this step resumes an answered PendingTask, so
					// the caller can carry the completed arguments to the tool.
					let pendingResume: {
						tool: string;
						args: Record<string, unknown>;
					} | null = null;
					// Task-scoped memory (intent, chosen candidate, download id,
					// placement) so a resumed step does not re-derive the task from
					// chat history.
					const currentTaskContext = getTaskContext(
						getActiveAgentRun()?.id ?? null,
					);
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
						// A DURABLE research intent outranks every other branch.
						//
						// This branch is placed before the pending lookup because it
						// solves the problem the pending lookup could not: the
						// original request lives here, and the user's newest
						// sentence is read as an ANSWER to it rather than as a
						// brand-new request. Without it, "free, vertical, duration
						// doesn't matter" planned as an editor chore, the task was
						// lost, and a 67-tool request left the model reasoning with
						// nothing to say.
						const openIntent = getOpenResearchIntent();
						const userReply = latestUserText(messages);
						const liveRun = getRunTelemetry();
						// P0-3: a live clarification pending is answered by the
						// NEXT user message, which arrives as a new run with a
						// new id — per-run lookup could never find it. The
						// conversation's latest pending outranks the research
						// intent: the reply answers the agent's visible
						// question, not an older research constraint.
						const pending = getLatestPending();
						const intentContinuation =
							!pending &&
							openIntent &&
							openIntent.missing.length > 0 &&
							looksLikeConstraintAnswer(userReply, openIntent)
								? answerOpenIntent(userReply)
								: null;
						// AX-4: a RESOLVED intent captures the conversation only
						// on the turn that answered it (intentContinuation).
						// After that it must not force research_only tools on
						// every later turn — "trim the selected clip" after a
						// footage search previously got NO editor tools until
						// restart. Unresolved intents still capture (that is
						// the clarification turn this machinery exists for).
						const intent =
							intentContinuation?.intent ??
							(openIntent && !isResolved(openIntent) ? openIntent : null);
						if (intent && !pending) {
							// INVARIANT (durable intent): the task's required
							// capability survives the clarification turn. The grant is
							// *seeded* from the intent, not re-derived from the answer
							// text, which is why an answer with no intent words in it
							// cannot shrink the task to editor_core.
							profiles = escalateGrant(
								liveRun?.runId ?? null,
								[
									...intent.requiredProfiles,
									"research_only",
								] as ToolProfileId[],
							);
							// THE TOOL SET IS `research_only` — not the grant.
							//
							// The grant is monotonically growing, so by the time the
							// answer arrives it already holds `editor_core` from the
							// request that opened the browser. Composing from the grant
							// therefore handed the model all 67 editor tools *plus* the
							// coordinator — the exact payload that produced
							// `AI_REASONING_ONLY`. A production run measured 113 tools
							// where 11 were intended.
							//
							// So the grant decides what the task is *allowed* to do, and
							// the phase decides what it is *shown*. During research the
							// model is being asked "what should I do next?", and a
							// timeline-edit tool cannot help it answer that — it can only
							// cost it the attention it needs to call
							// `browser_research_start` at all.
							activeTools = composeToolNames([
								"research_only",
							] as ToolProfileId[]).filter((name) => name in tools);
							notice = renderIntentBlock(intent);
							recordAgentPlan(profiles, activeTools.length);
							if (intentContinuation) {
								if (liveRun) {
									onTransition(liveRun.runId, "streaming");
								}
							}
							if (!isResolved(intent)) {
								// Constraints are still open: the only permitted action is
								// asking. Sending tools here would let the model start a
								// search whose licence, aspect, resolution and duration
								// nobody decided.
								activeTools = [];
								mode = "chat-only";
								recordAgentPlan(profiles, 0);
							}
						} else if (pending) {
							const answer = resolvePendingAnswer(
								pending,
								userReply,
							);
							if (answer) {
								// Re-invoke the ORIGINAL tool with the answer folded
								// into its already-resolved arguments.
								const merged = mergePendingAnswer(pending, answer.value);
								notice = renderPendingInstruction(pending, answer.value);
								const request = planRequest(planningText, null, tools);
								profiles = escalateGrant(
									liveRun?.runId ?? null,
									request.profiles as ToolProfileId[],
								);
								activeTools = composeToolNames(
									profiles as ToolProfileId[],
								).filter((name) => name in tools);
								consumePending(pending.id);
								if (liveRun) {
									onTransition(liveRun.runId, "streaming");
								}
								recordAgentPlan(profiles, activeTools.length);
								pendingResume = { tool: pending.tool, args: merged };
							} else {
								// The reply did not resolve the question: re-ask and
								// send no tools, so nothing can mutate.
								mode = "chat-only";
								activeTools = [];
								notice = renderPendingInstruction(pending, null);
								recordAgentPlan(profiles, 0);
							}
						} else if (isTrivialIntent(planningText)) {
							mode = "trivial";
							profiles = ["editor_core"];
							activeTools = [];
							// GATE 7: ledger the zero-tool grant.
							recordAgentPlan(profiles, 0);
							aiTrace(
								"plan-trivial",
								kv({
									run: getRunTelemetry()?.runId ?? "-",
									gen: getRunTelemetry()?.generation ?? "-",
									text_len: planningText.length,
									tools: 0,
									note: "no readiness probe, no tools — this is why greetings work",
								}),
							);
						} else {
							// INVARIANT C+D: tool capability is model-derived and
							// established AUTOMATICALLY. An unknown provider/model
							// pair is probed once here (cached per provider+model by
							// `resolveAgentReadiness`); the user never runs a probe
							// and never sees a diagnostics screen. A known tool-less
							// model never gets a tool payload: an actionable ask gets
							// the cannot-execute notice instead of fake success, while
							// chatter answers normally.
							const liveCfg = useAIStore.getState().connection;
							// INVARIANT C+D probe. This is TWO full provider
							// round-trips (`octavius_ai_stream_probe`), awaited
							// HERE — before the user's own request is sent and
							// before a single token can stream. AX-8: the wait
							// is raced against the run's AbortSignal (stopRun
							// aborts it) and the generation re-checked after,
							// so Stop interrupts it instead of hanging on
							// "Thinking…". Duration is still measured/logged.
							const probeAt = Date.now();
							aiTrace(
								"probe-begin",
								kv({
									run: getRunTelemetry()?.runId ?? "-",
									gen: getRunTelemetry()?.generation ?? "-",
									provider: liveCfg?.id ?? "-",
									model: liveCfg?.model ?? "-",
									text_len: planningText.length,
									note: "2 upstream round-trips before any visible output",
								}),
							);
							const probeController = new AbortController();
							probeAbort.current = probeController;
							let readiness: Awaited<
								ReturnType<typeof resolveAgentReadiness>
							>;
							try {
								readiness = await resolveAgentReadiness(
									liveCfg,
									{},
									probeController.signal,
								);
							} finally {
								if (probeAbort.current === probeController)
									probeAbort.current = null;
							}
							// AX-8: a Stop that landed during the probe must
							// not proceed to send the user's request on a
							// stale verdict.
							if (!isCurrentRun(gen)) {
								throw new DOMException("Aborted", "AbortError");
							}
							aiTrace(
								"probe-end",
								kv({
									run: getRunTelemetry()?.runId ?? "-",
									gen: getRunTelemetry()?.generation ?? "-",
									elapsed_ms: Date.now() - probeAt,
									ready: readiness.ready,
									tool_support: readiness.toolSupport,
									error: readiness.ready ? undefined : readiness.error,
								}),
							);
							if (!readiness.ready) {
								// Transport/stream failure: report the real reason and
								// do NOT poison the tool-support cache with `false`.
								toast.error(readiness.error);
								mode = "chat-only";
								profiles = [];
								activeTools = [];
								recordAgentPlan([], 0);
							} else if (readiness.toolSupport === false) {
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
								// INVARIANT G: the grant is MONOTONIC within a run.
								// Re-planning from the latest text alone used to shrink
								// it — "the second one" contains no browser words, so a
								// browser workflow lost the ability to keep clicking.
								// The fresh plan is merged into the run grant (grow
								// only) and released when the run ends.
								const request = planRequest(planningText, null, tools);
								const runId = getRunTelemetry()?.runId ?? null;
								profiles = escalateGrant(
									runId,
									request.profiles as ToolProfileId[],
								);
								activeTools = composeToolNames(
									profiles as ToolProfileId[],
								).filter((name) => name in tools);
								// GATE 7: ledger what this provider request carries.
								recordAgentPlan(profiles, activeTools.length);
								// The single most useful planning fact when a run
								// stalls: how large the payload actually was. A
								// small-context / rate-limited model sees this
								// number long before it produces anything.
								aiTrace(
									"plan-decided",
									kv({
										run: runId ?? "-",
										gen: getRunTelemetry()?.generation ?? "-",
										mode,
										profiles: profiles.join("+"),
										tools: activeTools.length,
										tools_bytes: byteSize(activeTools.map((n) => tools[n])),
										system_prompt_bytes: SYSTEM_PROMPT.length,
										context_bytes: 0,
									}),
								);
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
						pendingResume
							? `RESUMING TASK CONTEXT:\n${renderTaskContextBlock(currentTaskContext)}`
							: "",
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
					return {
						instructions,
						activeTools,
						...(pendingResume
							? {
									toolChoice: {
										type: "tool",
										toolName: pendingResume.tool,
									} as const,
								}
							: {}),
					};
				},
				onStepFinish: (step: unknown) => {
					const usage = (
						step as { usage?: { inputTokens?: number; outputTokens?: number } }
					)?.usage;
					const input = usage?.inputTokens ?? 0;
					const output = usage?.outputTokens ?? 0;
					recordAgentStep({ inputTokens: input, outputTokens: output });
					recordUsageStep(connection?.model ?? null, input, output);
					aiTrace(
						"step-finish",
						kv({
							run: getRunTelemetry()?.runId ?? "-",
							gen: getRunTelemetry()?.generation ?? "-",
							tok_in: input,
							tok_out: output,
							steps: getActiveAgentRun()?.steps ?? "-",
							tool_calls: getActiveAgentRun()?.toolCalls ?? "-",
							run_tok_in: getActiveAgentRun()?.inputTokens ?? "-",
							run_tok_out: getActiveAgentRun()?.outputTokens ?? "-",
						}),
					);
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
			// Outcome first, before the ledger is torn down: this is the line
			// that says whether a run ENDED or was cut off, and a run that
			// never reaches here is the actual bug.
			aiTrace(
				"run-finish",
				kv({
					run: getRunTelemetry()?.runId ?? "-",
					gen: getRunTelemetry()?.generation ?? "-",
					is_abort: Boolean(isAbort),
					is_error: Boolean(isError),
					run_status: getActiveAgentRun()?.status ?? "-",
					steps: getActiveAgentRun()?.steps ?? "-",
					tool_calls: getActiveAgentRun()?.toolCalls ?? "-",
					tok_in: getActiveAgentRun()?.inputTokens ?? "-",
					tok_out: getActiveAgentRun()?.outputTokens ?? "-",
					elapsed_ms: getActiveAgentRun()?.startedAt
						? Date.now() - (getActiveAgentRun()?.startedAt ?? Date.now())
						: "-",
				}),
			);
			endAgentRun(isAbort ? "aborted" : isError ? "error" : "completed");
			// P0-B: close the run lifecycle so later gates read idle. The
			// terminal transition also releases the vision drain.
			const telemetry = getRunTelemetry();
			if (telemetry) {
				// INVARIANT G: the grant is scoped to one run. Release it so the
				// NEXT task re-plans from its own text.
				releaseRunGrant(telemetry.runId);
				// P0-3: a live PendingTask deliberately SURVIVES this run —
				// the user's answer arrives as the next turn's message and
				// must still find its question. It is consumed on resolve
				// or superseded by the next ask, never cleared here.
				onTransition(telemetry.runId, "done");
			}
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
		onError: (error) => {
			aiTrace(
				"run-error",
				kv({
					run: getRunTelemetry()?.runId ?? "-",
					gen: getRunTelemetry()?.generation ?? "-",
					message: error instanceof Error ? error.message : String(error),
				}),
			);
			endAgentRun("error");
			const telemetry = getRunTelemetry();
			if (telemetry) {
				releaseRunGrant(telemetry.runId);
				// pending survives run end (P0-3) — next turn answers it.
				onTransition(telemetry.runId, "done");
			}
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
		const { runId, generation } = beginRun();
		activeGeneration.current = generation;
		aiTrace(
			"run-begin",
			kv({
				run: runId,
				gen: generation,
				provider: connection?.id ?? "-",
				model: connection?.model ?? "-",
				text_len: params.text.length,
			}),
		);
		// INVARIANT G: seed this run's capability grant so it only ever grows
		// for the lifetime of the task (released in onFinish/onError).
		const seededPlan = planCapabilities(params.text, null);
		// A MEDIA/WEB RESEARCH REQUEST OPENS A DURABLE INTAKE.
		//
		// The registry prompt has required a constraints gate since before any
		// code enforced one, so Agent X asked its clarifying question as ordinary
		// prose and the *only* record of the task lived inside that model turn.
		// The next user message therefore arrived with no task attached, the
		// planner read it as a standalone request, and a research continuation
		// became an editor chore. Persisting the intent here — at the boundary
		// where the request is still known and the user has not yet been asked —
		// is what makes the answer turn recoverable.
		//
		// OPENING THE BROWSER IS NOT A RESEARCH REQUEST. A live run asked for
		// licence/aspect/resolution/duration after "Open the browser", sent a
		// 113-tool request, then ran `research_start` on a browser the user had
		// only asked to see.
		//
		// The signal is the PLAN, not `deep_browser` — an open-browser request
		// grants that too. And it must not be one of the two narrow deterministic
		// predicates on their own: measured against real phrasings, both are
		// `false` for "Search for desert dune footage", "find desert dune
		// footage" and "I need desert dune footage", which all reach the
		// weighted scorer instead. Gating intake on those alone would have
		// stopped the intake for the very request that started all this.
		//
		// So: a retrieval request is one whose plan carries a retrieval
		// capability — `media` for stock search, or one of the browser-first
		// overrides. "Open the browser" has none of the three.
		const wantsRetrieval =
			isBrowserFirstResearchRequest(params.text) ||
			isWebMediaResearchRequest(params.text) ||
			seededPlan.profiles.includes("media");
		const opensResearch =
			wantsRetrieval &&
			seededPlan.profiles.includes("deep_browser") &&
			!seededPlan.profiles.includes("media_library");
		if (opensResearch) {
			const { values } = resolveConstraints(params.text);
			// AX-4: a resolved intent whose research already started must
			// not block a NEW retrieval intent (or linger as "open").
			const settledIntent = getOpenResearchIntent();
			if (settledIntent && isResolved(settledIntent)) {
				closeResearchIntent(settledIntent.id);
			}
			const existing = getOpenResearchIntent();
			// Do NOT reopen over an intent that is still waiting on an answer: the
			// clarification turn re-enters this function with the ANSWER, and
			// treating that as a fresh request would reset the task to the answer's
			// own words — the exact bug this module was written for.
			const answering =
				existing !== null &&
				looksLikeConstraintAnswer(params.text, existing);
			if (!existing || answering) {
				const intent = answering
					? applyReply(existing!, params.text).intent
					: openResearchIntent({
							originalRequest: params.text,
							requiredProfiles: seededPlan.profiles as string[],
							resolved: values,
						});
				aiTrace(
					"research-intake",
					kv({
						run: runId,
						intent: intent.id,
						origin: intent.origin,
						missing: intent.missing.join(",") || "none",
					}),
				);
			}
		}
		initRunGrant(runId, seededPlan.profiles);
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
			releaseRunGrant(telemetry.runId);
			// pending survives run end (P0-3) — next turn answers it.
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
		// STOP_CLICK, traced before anything tears the run down: the SDK abort
		// above ends the model loop, but it cannot reach a browser command
		// already inside Rust/WebView2. The out-of-band native cancel below is
		// what unwinds scan/research/perception loops at their next checkpoint
		// while the browser session, tabs and task stay intact.
		const telemetry = getRunTelemetry();
		aiTrace(
			"stop-click",
			kv({
				run: telemetry?.runId ?? "-",
				gen: telemetry?.generation ?? "-",
				browser_stop: "requested",
			}),
		);
		try {
			const pending = browserService.stop();
			if (pending && typeof pending.catch === "function") {
				void pending.catch(() => undefined);
			}
		} catch {
			// Off-shell there is no native browser; a Stop must never depend
			// on one. The run teardown below is what always runs.
		}
		// AX-8: interrupt a readiness probe currently awaited in prepareStep.
		probeAbort.current?.abort();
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
