/**
 * PendingTask — the resumable clarification state machine (locked plan 04).
 *
 * This is the piece that makes a multi-turn natural-language task work:
 *
 *   tool needs a decision → PendingTask(kind, missing, candidates|choices,
 *   question) → agent asks in natural language → user answers naturally →
 *   resolver validates → original tool executes.
 *
 * It is INVISIBLE to the user. The UI renders only the agent's question. The
 * `kind` discriminator is what lets "aggressive" (a parameter) and "the
 * second one" (an object) resolve unambiguously:
 *
 *   clarification → a VALUE the agent must not invent (mode, language, …)
 *   selection     → an OBJECT choice (which clip/asset/browser candidate)
 *   auth          → the human must act in the browser (login), then continue
 *   approval      → a sensitive action awaiting approval
 */

export type PendingKind =
	| "clarification"
	| "selection"
	| "auth"
	| "approval";

export interface PendingCandidate {
	id: string;
	name: string;
	url?: string;
}

export interface PendingTask {
	id: string;
	runId: string;
	kind: PendingKind;
	/** Tool to (re)invoke once the answer arrives. */
	tool: string;
	/** Stable intent label for the task, e.g. "media_search_and_place". */
	intent: string;
	/** Already-decided arguments for the original tool. */
	resolved: Record<string, unknown>;
	/** Field names still needed. */
	missing: string[];
	/** Present for `selection`. */
	candidates?: PendingCandidate[];
	/** Present for `clarification` (advisory — free text is still accepted). */
	choices?: string[];
	/** Machine source for the question; the LLM phrases it naturally. */
	question: string;
	createdAt: number;
}

const byRun = new Map<string, PendingTask>();
const byId = new Map<string, PendingTask>();

function genId(): string {
	return `pend-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

export function createPending(
	input: Omit<PendingTask, "id" | "createdAt">,
): PendingTask {
	const task: PendingTask = { ...input, id: genId(), createdAt: Date.now() };
	// One live question per conversation (P0-3): the agent's visible
	// question is singular, and the user's answer arrives in a NEW run
	// whose id never matches the run that asked — keying liveness by run
	// (the old invariant) made resume unreachable. A newer ask therefore
	// supersedes EVERY live pending, not just same-run ones, so
	// getLatestPending() is unambiguous and stale questions cannot
	// resurrect after the conversation has moved on.
	byRun.clear();
	byId.clear();
	byRun.set(task.runId, task);
	byId.set(task.id, task);
	return task;
}

export function getPendingForRun(runId: string | null): PendingTask | null {
	if (!runId) return null;
	return byRun.get(runId) ?? null;
}

/**
 * The conversation's live pending question, regardless of which run asked
 * it. This is the lookup prepareStep must use: the answer is sent as a new
 * run (new run id), so a per-run lookup can never find the question.
 */
export function getLatestPending(): PendingTask | null {
	let latest: PendingTask | null = null;
	for (const task of byId.values()) latest = task;
	return latest;
}

export function getPendingById(id: string): PendingTask | null {
	return byId.get(id) ?? null;
}

export function hasPending(runId: string | null): boolean {
	return getPendingForRun(runId) !== null;
}

export function consumePending(id: string): PendingTask | null {
	const task = byId.get(id);
	if (!task) return null;
	byId.delete(id);
	if (byRun.get(task.runId)?.id === id) byRun.delete(task.runId);
	return task;
}

export function clearPendingForRun(runId: string): void {
	const task = byRun.get(runId);
	if (task) byId.delete(task.id);
	byRun.delete(runId);
}

export interface ResolvedAnswer {
	kind: PendingKind;
	/** The concrete value: an enum-ish string, a free-form phrase, or a real id. */
	value: string;
	/** How it was understood, for logging/telemetry only. */
	via: "choice" | "ordinal" | "name" | "freeform" | "ack";
}

/** Acknowledgements that satisfy an `auth` pending. */
const ACKS = /\b(continue|done|ready|logged ?in|finished|proceed|go ahead|resume)\b/i;

/** Ordinal words → 1-based index (`-1` means "last"). */
const ORDINAL_WORDS: Record<string, number> = {
	first: 1,
	"1st": 1,
	second: 2,
	"2nd": 2,
	third: 3,
	"3rd": 3,
	fourth: 4,
	"4th": 4,
	fifth: 5,
	"5th": 5,
	last: -1,
};

/**
 * Ordinal reference at the START of the reply.
 *
 * Anchored deliberately: in "the seventh one" the trailing "one" is a
 * pronoun, not the first item, so an unanchored search would wrongly resolve
 * it to candidate #1. An unrecognised ordinal therefore returns `null` and
 * the agent asks again instead of mutating.
 */
function ordinalIndex(text: string, count: number): number | null {
	const digits = text.match(/^\s*(?:the\s+)?(\d+)(?:st|nd|rd|th)\b/i);
	if (digits) {
		const n = Number(digits[1]);
		return n >= 1 && n <= count ? n : null;
	}
	const word = text.match(/^\s*(?:the\s+)?([a-z]+)/i);
	if (!word) return null;
	const n = ORDINAL_WORDS[word[1].toLowerCase()];
	if (n === undefined) return null;
	return n === -1 ? count : n <= count ? n : null;
}

/**
 * Attempt to interpret a natural-language user reply against a pending task.
 *
 * Returns `null` when the reply does NOT resolve — the caller must then
 * re-ask and MUST NOT mutate. This is the guard behind the "invalid response"
 * acceptance case ("the seventh one" when only three exist).
 */
export function resolvePendingAnswer(
	task: PendingTask,
	reply: string,
): ResolvedAnswer | null {
	const text = reply.trim();
	if (!text) return null;

	if (task.kind === "auth") {
		return ACKS.test(text) ? { kind: "auth", value: "continue", via: "ack" } : null;
	}

	if (task.kind === "selection") {
		const cands = task.candidates ?? [];
		if (!cands.length) return null;
		// 1. Ordinal reference ("the second one", "last").
		const idx = ordinalIndex(text, cands.length);
		if (idx !== null) {
			if (idx < 1 || idx > cands.length) return null; // out of range → ask again
			return { kind: "selection", value: cands[idx - 1].id, via: "ordinal" };
		}
		// 2. Name reference. The reply may name a candidate directly
		//    ("sunset.mp4"), by stem ("interview"), or embed it in a phrase
		//    ("the video called sunset"). Longest matching stem wins so
		//    "broll_02" beats "broll".
		const lower = text.toLowerCase();
		const exact = cands.find((c) => c.name.toLowerCase() === lower);
		if (exact) return { kind: "selection", value: exact.id, via: "name" };
		let best: { id: string; len: number } | null = null;
		for (const c of cands) {
			for (const form of nameForms(c.name)) {
				if (form.length >= 3 && lower.includes(form)) {
					if (!best || form.length > best.len) best = { id: c.id, len: form.length };
				}
			}
		}
		if (best) return { kind: "selection", value: best.id, via: "name" };
		return null;
	}

	// clarification / approval → a value for the missing parameter.
	if (task.choices?.length) {
		const lower = text.toLowerCase();
		const hit = task.choices.find((c) => {
			const cl = c.toLowerCase();
			return lower === cl || lower.includes(cl);
		});
		if (hit) return { kind: task.kind, value: hit, via: "choice" };
	}
	// Free-form phrasing: the LLM interprets it and the tool re-validates.
	// We accept it as a value only when it is not obviously a "no"/empty reply.
	if (/^(i ?don'?t know|not sure|whatever|you decide|your call)\b/i.test(text))
		return null;
	return { kind: task.kind, value: text, via: "freeform" };
}

/**
 * Generic words that must never identify an asset on their own. Without this,
 * "blue" would match the stem of "one.mp4" via the substring "one".
 */
const GENERIC_NAME_FORMS = new Set([
	"one",
	"two",
	"three",
	"first",
	"second",
	"last",
	"video",
	"clip",
	"file",
	"asset",
	"media",
	"image",
	"audio",
	"movie",
	"footage",
	"the",
	"new",
	"final",
	"copy",
]);

/**
 * Matchable forms of a candidate name: the full name, its stem without the
 * extension, and the stem with separators removed, so "sunset_aerial.mp4" is
 * reachable as "sunset_aerial" and "sunset aerial".
 *
 * Forms must be at least 4 characters and non-generic, otherwise short or
 * common words match unrelated replies.
 */
function nameForms(name: string): string[] {
	const lower = name.toLowerCase();
	const stem = lower.replace(/\.[a-z0-9]{1,5}$/, "");
	const forms = new Set<string>([lower, stem, stem.replace(/[_\-.]+/g, " ")]);
	return [...forms].filter(
		(f) => f.length >= 4 && !GENERIC_NAME_FORMS.has(f),
	);
}

/** Test-only reset. */
export function __resetPendingTasksForTests(): void {
	byRun.clear();
	byId.clear();
}
