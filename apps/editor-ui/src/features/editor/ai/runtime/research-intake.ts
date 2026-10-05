/**
 * The durable media/research intake.
 *
 * ## The failure this exists to prevent, exactly as it shipped
 *
 * ```
 * USER   "I need desert dune footage"
 * AGENT  "free or paid? vertical or wide?"          <- plain prose, no tool call
 * USER   "free, vertical, duration doesn't matter"
 *        ↓
 * NEW MODEL TURN, NEW RUN
 * planner sees only "free, vertical, duration doesn't matter"
 *        ↓
 * that sentence is not a research request  →  editor_core only  →  67 tools
 *        ↓
 * small model reasons 209 events and emits neither text nor a tool call
 *        ↓
 * AI_REASONING_ONLY
 * ```
 *
 * Nothing here is a browser fault. The browser opened, the CDP calls completed in
 * milliseconds, and the pages were real. What failed is that the *task* lived
 * only inside one model turn, so the moment the user answered, the answer was
 * treated as a brand-new standalone request and the original intent was
 * unreachable.
 *
 * There was already a pending-task mechanism for exactly this, and it could not
 * help, for two independent reasons:
 *
 * 1. **It was keyed by run id.** `getPendingForRun(runId)` looks the question up
 *    under the *current* run. A clarification answer necessarily arrives in a
 *    later run, so the lookup could never match. This was not an oversight in
 *    the answer path; it was an addressing scheme that made cross-turn
 *    questions impossible by construction.
 *
 * 2. **It only existed if a tool produced `needsInput`.** Agent X's clarification
 *    was ordinary text, so no machine record was ever created.
 *
 * ## The three rules this module enforces
 *
 * 1. **The intent outlives the run that created it.** It is stored under its own
 *    id with an explicit "open" slot, and nothing clears it on run completion.
 *    A run ending is not the user changing their mind — only an explicit
 *    `closeResearchIntent`, a resolved-and-consumed intent, or a request for
 *    something unrelated closes it.
 *
 * 2. **The user's next sentence is an answer, not a new request.** While an
 *    intent is open, planning reads the ORIGINAL request plus the answer. The
 *    answer alone ("free, vertical…") carries no intent; the original request
 *    ("desert dune footage") carries all of it.
 *
 * 3. **A resolved intake needs no second full tool-loaded model turn.** Once the
 *    deterministic parser below has filled every field, the task is a
 *    `browser_research_start` call with known arguments. Spending a 67-tool model
 *    turn to interpret "free, vertical" is the failure mode, not the fix.
 */

/** The fields the intake collects before a search may start. */
export type ConstraintField =
	| "license"
	| "aspect"
	| "resolution"
	| "duration";

/** Why a research intent is open, so the prompt and the log can be honest. */
export type IntentOrigin = "intake" | "resume" | "explicit";

export interface ResearchIntent {
	/** Stable id. Survives every run. */
	id: string;
	/**
	 * The user's original words. Never overwritten by an answer.
	 *
	 * This is the field that makes the task recoverable. Everything else is
	 * derived; this is the only record of what was actually asked for.
	 */
	originalRequest: string;
	/** The query the search must type, verbatim, once constraints are settled. */
	canonicalQuery: string;
	/** `video` | `image` | `audio` | `any`. */
	mediaType: string;
	/** Profiles the continuation must be granted, regardless of what the answer says. */
	requiredProfiles: string[];
	/** Fields still unanswered. */
	missing: ConstraintField[];
	/** Fields answered so far. Never overwritten once set. */
	resolved: Partial<Record<ConstraintField, string>>;
	/** How many results the user asked for, when they said. */
	requestedCount: number | null;
	/** Why this intent exists. */
	origin: IntentOrigin;
	createdAt: number;
}

/**
 * The intent fields that must be answered before a search is allowed to start.
 *
 * Deliberately four, and deliberately all of them. The registry prompt has said
 * "ask license, aspect, resolution and duration" since before this module
 * existed, but as prose — so nothing enforced it and the model decided case by
 * case, usually asking for two of the four and searching anyway.
 */
export const REQUIRED_CONSTRAINTS: readonly ConstraintField[] = [
	"license",
	"aspect",
	"resolution",
	"duration",
] as const;

/** What "any" means for a field, so the parser and the prompt agree. */
const UNSPECIFIED = "any";

/** Normalise a free-text reply into per-field constraint values.
 *
 * This is the whole point of the module. The reply "free, vertical, duration
 * doesn't matter" is three clauses answering three fields, and the previous
 * machinery wrote ONE string into EVERY missing field — so "aspect" would have
 * become the literal sentence "free, vertical, duration doesn't matter". The
 * single-value assumption was not a limitation of that code; it was an
 * assumption that a clarification answers exactly one question, which is false
 * for any real intake.
 *
 * Every field the reply does not mention resolves to `any` rather than being
 * left unanswered, because "duration doesn't matter" is an answer: it is the
 * absence of a requirement. Treating silence as a question is what makes an
 * intake feel endless.
 */
export function resolveConstraints(reply: string): {
	values: Partial<Record<ConstraintField, string>>;
	matched: ConstraintField[];
} {
	const text = reply.toLowerCase().replace(/[_-]+/g, " ");
	const values: Partial<Record<ConstraintField, string>> = {};
	const matched: ConstraintField[] = [];

	const take = (field: ConstraintField, pattern: RegExp, value: string) => {
		if (pattern.test(text)) {
			values[field] = value;
			matched.push(field);
		}
	};

	// License. "free", "no cost", "royalty free" are the free signals; "paid",
	// "premium", "licensed" are the paid ones. Both are explicit answers.
	//
	// `budget` is deliberately absent from the free list. "budget is fine" and
	// "no budget" mean opposite things, and a bare "budget" is not a licence
	// statement — treating it as one is how a paid task silently becomes a
	// free-only search.
	if (/\b(free|no cost|royalty free|royaltyfree|without cost|cheapest)\b/.test(text)) {
		values.license = "free";
		matched.push("license");
	} else if (/\b(paid|premium|paid stock|licensed|any budget|budget is (fine|not an issue))\b/.test(text)) {
		values.license = "paid";
		matched.push("license");
	}

	// Aspect. Vertical/portrait and landscape/wide are the two real answers;
	// "either" is an explicit refusal to choose, which is a valid answer.
	if (/\b(vertical|portrait|tiktok|reels|shorts|9\s*[:x/]\s*16|story)\b/.test(text)) {
		values.aspect = "9:16";
		matched.push("aspect");
	} else if (/\b(horizontal|landscape|widescreen|wide|16\s*[:x/]\s*9|1920)\b/.test(text)) {
		values.aspect = "16:9";
		matched.push("aspect");
	} else if (/\b(square|1\s*[:x/]\s*1)\b/.test(text)) {
		values.aspect = "1:1";
		matched.push("aspect");
	} else if (/\b(either|any orientation|does not matter|doesn'?t matter|no preference)\b/.test(text)) {
		values.aspect = UNSPECIFIED;
		matched.push("aspect");
	}

	// Resolution. Minimums, not exacts: "1080p" is a floor.
	if (/\b(4k|uhd|2160|3840)\b/.test(text)) {
		values.resolution = "4K";
		matched.push("resolution");
	} else if (/\b(1080|full ?hd|fhd|hd)\b/.test(text)) {
		values.resolution = "1080p";
		matched.push("resolution");
	} else if (/\b(720|p720|hd ?ready)\b/.test(text)) {
		values.resolution = "720p";
		matched.push("resolution");
	} else if (/\b(any resolution|no preference|does not matter|doesn'?t matter|whatever)\b/.test(text)) {
		values.resolution = UNSPECIFIED;
		matched.push("resolution");
	}

	// Duration. Explicit windows only; an unstated duration is `any`, never a
	// guess, because inventing one would filter out perfectly good footage.
	if (/\b(any length|does not matter|doesn'?t matter|no preference|whatever|duration is not important)\b/.test(text)) {
		values.duration = UNSPECIFIED;
		matched.push("duration");
	} else if (/\b(short|brief|under ?10|less than ?10|< ?10)\b/.test(text)) {
		values.duration = "<10s";
		matched.push("duration");
	} else if (/\b(10\s*(to|-|\.\.)\s*30|ten to thirty|medium length)\b/.test(text)) {
		values.duration = "10-30s";
		matched.push("duration");
	} else if (/\b(30\s*\+|long|over ?30|more than ?30|full length)\b/.test(text)) {
		values.duration = "30s+";
		matched.push("duration");
	}

	return { values, matched };
}

/** Fold a reply into an intent, in place, and report what changed.
 *
 * Already-resolved fields are NOT overwritten. A user who answered "free" and
 * then adds "and vertical" is adding a constraint, not revising the licence, and
 * the first answer to a question they already gave should not silently change.
 */
export function applyReply(
	intent: ResearchIntent,
	reply: string,
): { intent: ResearchIntent; resolvedNow: ConstraintField[] } {
	const { values, matched } = resolveConstraints(reply);
	const resolved: Partial<Record<ConstraintField, string>> = {
		...intent.resolved,
	};
	const resolvedNow: ConstraintField[] = [];
	for (const field of REQUIRED_CONSTRAINTS) {
		const value = values[field];
		if (value === undefined) continue;
		if (resolved[field] !== undefined) continue;
		resolved[field] = value;
		resolvedNow.push(field);
	}
	// Everything the user mentioned counts as answered. Anything they did not
	// mention and has never answered resolves to `any` — a stated absence of
	// preference is a decision, and refusing to search until someone says
	// "duration: any" out loud is the endless-intake bug.
	const missing: ConstraintField[] = [];
	for (const field of REQUIRED_CONSTRAINTS) {
		if (resolved[field] === undefined) {
			resolved[field] = UNSPECIFIED;
		}
	}
	return {
		intent: {
			...intent,
			resolved,
			missing,
			origin: intent.origin === "intake" ? "resume" : intent.origin,
		},
		resolvedNow,
	};
}

/** True when every required constraint has a value. */
export function isResolved(intent: ResearchIntent): boolean {
	return REQUIRED_CONSTRAINTS.every(
		(field) => intent.resolved[field] !== undefined,
	);
}

/** The machine block a continuation step is given, in place of chat archaeology.
 *
 * The model is being asked "what should I do next?", and this answers it without
 * making it re-read the conversation: here is the task, here are the settled
 * constraints, here is the confirmed query, here is the handle once it exists,
 * and here are the only actions permitted.
 */
export function renderIntentBlock(intent: ResearchIntent): string {
	const lines = [
		"RESEARCH TASK IN PROGRESS — this is the SAME task the user started earlier.",
		`original request: ${intent.originalRequest}`,
		`confirmed query (type it verbatim, do not rewrite): ${intent.canonicalQuery}`,
		`media type: ${intent.mediaType}`,
	];
	if (intent.requestedCount != null) {
		lines.push(`requested results: ${intent.requestedCount}`);
	}
	const settled = REQUIRED_CONSTRAINTS.map(
		(field) => `${field}=${intent.resolved[field] ?? "(unanswered)"}`,
	);
	lines.push(`constraints: ${settled.join(", ")}`);
	if (!isResolved(intent)) {
		lines.push(
			`still unanswered: ${intent.missing.join(", ")} — ask ONLY these, in one short question, and do not start searching.`,
		);
	} else {
		lines.push(
			"Every constraint is settled. Do not ask another question. Start with browser_research_start using the confirmed query above, then follow the returned taskId.",
		);
	}
	return lines.join("\n");
}

// ── storage ───────────────────────────────────────────────────────
//
// Module-level, like the pending-task store it replaces. Deliberately NOT keyed
// by run id: that is the specific mistake that made a cross-turn question
// impossible. Keyed by intent id, with one explicit open slot, and cleared only
// by an explicit close or by being consumed.

const byId = new Map<string, ResearchIntent>();
let openIntentId: string | null = null;

function genId(): string {
	return `ri-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

/**
 * Open an intent, superseding any previous open one.
 *
 * Superseding rather than merging is deliberate: a user who says "actually,
 * forget that, find me a photo of a lighthouse" has changed tasks, and quietly
 * folding the new request into the old one would search for dunes.
 */
export function openResearchIntent(input: {
	originalRequest: string;
	canonicalQuery?: string;
	mediaType?: string;
	requiredProfiles?: string[];
	requestedCount?: number | null;
	resolved?: Partial<Record<ConstraintField, string>>;
	origin?: IntentOrigin;
}): ResearchIntent {
	const resolved = { ...(input.resolved ?? {}) };
	const missing = REQUIRED_CONSTRAINTS.filter(
		(field) => resolved[field] === undefined,
	);
	const intent: ResearchIntent = {
		id: genId(),
		originalRequest: input.originalRequest,
		// The query defaults to the request verbatim. Never a paraphrase: the
		// search recipe types the query the user confirmed, and "help me find
		// some desert dune footage" typed into DuckDuckGo is not what they asked
		// for.
		canonicalQuery: input.canonicalQuery?.trim() || input.originalRequest.trim(),
		mediaType: input.mediaType ?? "any",
		requiredProfiles: input.requiredProfiles ?? ["deep_browser"],
		missing,
		resolved,
		requestedCount: input.requestedCount ?? null,
		origin: input.origin ?? "intake",
		createdAt: Date.now(),
	};
	if (openIntentId) byId.delete(openIntentId);
	byId.set(intent.id, intent);
	openIntentId = intent.id;
	return intent;
}

/** The currently open intent, if any. */
export function getOpenResearchIntent(): ResearchIntent | null {
	if (!openIntentId) return null;
	return byId.get(openIntentId) ?? null;
}

/**
 * Apply a reply to the open intent and persist the result.
 *
 * Returns the updated intent plus the fields this reply actually answered, so
 * the caller can tell a real answer from a sentence that only restated the
 * question.
 */
export function answerOpenIntent(reply: string): {
	intent: ResearchIntent;
	resolvedNow: ConstraintField[];
} | null {
	const open = getOpenResearchIntent();
	if (!open) return null;
	const outcome = applyReply(open, reply);
	byId.set(outcome.intent.id, outcome.intent);
	return outcome;
}

/** Close an intent by id. Safe to call for an unknown or already-closed id. */
export function closeResearchIntent(id: string): ResearchIntent | null {
	const intent = byId.get(id) ?? null;
	byId.delete(id);
	if (openIntentId === id) openIntentId = null;
	return intent;
}

/**
 * True when the reply looks like it is answering a question rather than asking
 * for something new.
 *
 * Used only to decide whether to *keep* an open intent, never to decide what the
 * user meant. A new request always wins: an open intent must never hijack a
 * later, unrelated message. That failure is worse than the one being fixed,
 * because it would make the agent answer a question nobody asked.
 *
 * Two positive signals for "this is a NEW task", and a default of "answer":
 *
 * 1. An explicit change of mind — "forget that", "never mind", "instead". These
 *    are unambiguous, and they are the ordinary way a person abandons a task
 *    they have just been asked to confirm.
 * 2. An imperative retrieval with its own object — "find me a photo of a
 *    lighthouse". BOTH halves are required, so "can you make it vertical?" (a
 *    question *about* the open task) is not mistaken for a new request.
 *
 * The default is deliberately "answer". Mid-intake, a message is far more often
 * a reply than a fresh request, and wrongly treating a reply as a fresh request
 * is the exact failure this module was written to prevent. Getting that
 * backwards would reintroduce it in a new place.
 */
export function looksLikeConstraintAnswer(reply: string, intent: ResearchIntent): boolean {
	const text = reply.trim().toLowerCase();
	if (!text) return false;
	if (
		/\b(forget (that|it)|never ?mind|nevermind|instead|different|something else|cancel (that|it)|start over)\b/.test(
			text,
		)
	) {
		return false;
	}
	const imperative =
		/\b(find|search for|look for|get me|download|import|place|add)\b/.test(text);
	const hasObject =
		/\b(clips?|footage|videos?|images?|photos?|pictures?|media|assets?|stills?|shots?)\b/.test(
			text,
		);
	if (imperative && hasObject) return false;
	return text.length <= 400;
}

/** Test-only reset. Mirrors the pending-task store's escape hatch. */
export function __resetResearchIntakeForTests(): void {
	byId.clear();
	openIntentId = null;
}