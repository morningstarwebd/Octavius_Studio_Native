import { buildEditorTools } from "./registry";
import { TOOL_PROFILES, type ToolProfileId } from "./tool-profiles";

export {
	ALL_PROFILE_IDS,
	TOOL_PROFILES,
	type ToolProfileId,
} from "./tool-profiles";

/**
 * GATE 6: deterministic capability planner (locked plan §9).
 *
 * A COARSE pre-selector, not a semantic interpreter: it grants tool CLASSES
 * per request. Agent X decides the actual calls (including whether Makra is
 * needed) within the grant. It is never LLM-selected and runs inside
 * `prepareStep` BEFORE each model call — the SDK-native ordering of the
 * locked "Planner → Composer → ToolLoopAgent" topology.
 *
 * `slash` is authoritative when present, but slash commands bypass Agent X
 * today (`handleSend` routes them to `runSlash`), so the slash table is the
 * NL/slash CONVERGENCE contract consumed by GATE 11's remap — not a live
 * agent path yet.
 */

export type Capability =
	| "edit"
	| "web"
	| "deep_browser"
	| "media"
	| "extract"
	| "caption"
	| "export";

export interface Plan {
	profiles: ToolProfileId[];
	reasons: string[];
}

interface Signal {
	cap: Capability;
	patterns: RegExp[];
	weight: number;
}

const SIGNALS: Signal[] = [
	{
		cap: "web",
		patterns: [
			/\bwebsites?\b/i,
			/\bofficial sites?\b/i,
			/\bsearch the web\b/i,
			/\bdocumentary about\b/i,
			/\bwhat is\b/i,
			/\bwho is\b/i,
			/\bnews\b/i,
		],
		weight: 2,
	},
	{
		cap: "deep_browser",
		patterns: [
			/\bopen (this|the|that) (site|page|url|link)\b/i,
			/\bdownload from\b/i,
			/\bput .* (on|in).*timeline\b/i,
			/\badd .*to.*timeline\b/i,
			/https?:\/\//i,
		],
		weight: 3,
	},
	{
		cap: "extract",
		patterns: [
			/\bextract\b/i,
			/\bpress ?kits?\b/i,
			/\bpricing tables?\b/i,
			/\bspecs?\b/i,
			/\blists?\b/i,
			/\bcollect\b/i,
			/\bcontact details\b/i,
			/\bdownload links\b/i,
			/\bfind\b.*\b(on|in)\b.*\bpages?\b/i,
			/\bget the\b/i,
			/\bshow me the\b/i,
			/\bidentify\b/i,
		],
		weight: 2,
	},
	{
		cap: "caption",
		patterns: [/\bcaptions?\b/i, /\bsubtitles?\b/i, /\btranscribe\b/i],
		weight: 3,
	},
	{
		cap: "export",
		patterns: [/\bexport\b/i, /\brender\b/i, /\bpublish\b/i],
		weight: 3,
	},
];

const ACTIVATION_THRESHOLD = 2;

/**
 * Media scoring with a noun/modifier split. Bare nouns (`clip`, `video`,
 * `audio`, …) overwhelmingly refer to TIMELINE objects ("trim the clip",
 * "fix the audio") and must NOT trigger media search alone. They count only
 * with retrieval context (a search verb). Modifiers (`stock`, `footage`,
 * `trailer`, `4k`, …) unambiguously mean external footage and fire alone.
 */
const MEDIA_MODIFIERS: RegExp[] = [
	/\bstock\b/i,
	/\bb-?roll\b/i,
	/\bfootage\b/i,
	/\btrailers?\b/i,
	/\bteasers?\b/i,
	/\bcommercials?\b/i,
	/\b4k\b/i,
	/\bdrone shots?\b/i,
	/\baerial\b/i,
];

const MEDIA_NOUNS: RegExp[] = [
	/\bclips?\b/i,
	/\bvideos?\b/i,
	/\bmovies?\b/i,
	/\bfilms?\b/i,
	/\bscenes?\b/i,
	/\bvisuals?\b/i,
	/\baudio\b/i,
	/\bmusic\b/i,
];

const RETRIEVAL_VERBS =
	/\b(find|search|get|need|want|import|download|show|bring|locate|fetch)\b/i;

function mediaScore(text: string): number {
	let score = 0;
	for (const pattern of MEDIA_MODIFIERS) {
		if (pattern.test(text)) score += 3;
	}
	if (RETRIEVAL_VERBS.test(text)) {
		for (const pattern of MEDIA_NOUNS) {
			if (pattern.test(text)) score += 3;
		}
	}
	return score;
}

/** Locked slash → profile mapping (target state; consumed by GATE 11). */
function slashPlan(slash: string): Plan {
	const name = slash.replace(/^\//, "").toLowerCase();
	const base: ToolProfileId[] = ["editor_core"];
	const reasons = [`slash:/${name}`];
	switch (name) {
		case "search":
		case "find":
			return { profiles: [...base, "web"], reasons };
		case "footage":
		case "image":
		case "audio":
			return {
				profiles: [...base, "web", "deep_browser", "media"],
				reasons,
			};
		case "open":
			return { profiles: [...base, "web", "deep_browser"], reasons };
		case "extract":
			return {
				profiles: [...base, "web", "deep_browser", "extract"],
				reasons,
			};
		case "caption":
		case "transcribe":
			return { profiles: [...base, "caption"], reasons };
		case "export":
			return { profiles: [...base, "export"], reasons };
		default:
			return { profiles: base, reasons };
	}
}

export function planCapabilities(text: string, slash: string | null): Plan {
	if (slash) return finalize(slashPlan(slash));
	const score: Record<string, number> = {};
	for (const signal of SIGNALS) {
		for (const pattern of signal.patterns) {
			if (pattern.test(text)) {
				score[signal.cap] = (score[signal.cap] ?? 0) + signal.weight;
			}
		}
	}
	score.media = mediaScore(text);
	const on = (cap: Capability) => (score[cap] ?? 0) >= ACTIVATION_THRESHOLD;
	const set = new Set<ToolProfileId>(["editor_core"]);
	const reasons = ["editor_core: always"];
	if (
		on("deep_browser") ||
		(on("media") && /timeline|import|download/i.test(text))
	) {
		set.add("deep_browser");
		reasons.push("deep_browser: open/download/place intent");
	}
	if (on("media")) {
		set.add("media");
		reasons.push("media: footage/trailer/video intent");
	}
	if (on("extract")) {
		set.add("deep_browser");
		set.add("extract");
		reasons.push("extract: structured-from-page intent");
	}
	if (on("caption")) {
		set.add("caption");
		reasons.push("caption: caption/transcribe intent");
	}
	if (on("export")) {
		set.add("export");
		reasons.push("export: export/render intent");
	}
	// deep_browser implies web (signal OR grant — extract grants
	// deep_browser without a browser signal, and web must follow).
	if (on("web") || set.has("deep_browser")) {
		set.add("web");
		reasons.push("web: info/site intent");
	}
	return finalize({ profiles: [...set], reasons });
}

/** Canonical profile order + transitive implications + interim carrier. */
const PROFILE_ORDER: ToolProfileId[] = [
	"editor_core",
	"web",
	"deep_browser",
	"media",
	"extract",
	"caption",
	"export",
];

function finalize(plan: Plan): Plan {
	const set = new Set(plan.profiles);
	const reasons = [...plan.reasons];
	// extract implies deep_browser implies web (transitive closure).
	if (set.has("extract") && !set.has("deep_browser")) {
		set.add("deep_browser");
		reasons.push("deep_browser: implied by extract");
	}
	if (set.has("deep_browser") && !set.has("web")) {
		set.add("web");
		reasons.push("web: implied by deep_browser");
	}
	const ordered = PROFILE_ORDER.filter((id) => set.has(id));
	return withCarrier({ profiles: ordered, reasons });
}

/**
 * INTERIM carrier rule (TODO GATE-8): `web_search` does not exist yet, so a
 * plan containing `web` with an empty web profile additionally grants
 * `deep_browser` — the agent navigates to search engines manually until the
 * native `web_search` tool lands. Self-retiring: once `web_search` resolves
 * in the registry, the carrier stops being added.
 *
 * KNOWN GAP for GATE 8: after retirement, pure-web plans cannot open result
 * pages (`browser_open` lives in `deep_browser`). GATE 8 must decide whether
 * `web` implies `deep_browser` or the web profile gains open/observe tools.
 */
function withCarrier(plan: Plan): Plan {
	if (!plan.profiles.includes("web")) return plan;
	const registry = buildEditorTools() as Record<string, unknown>;
	const webResolves = TOOL_PROFILES.web.some((name) => name in registry);
	if (webResolves) return plan;
	if (plan.profiles.includes("deep_browser")) return plan;
	return {
		profiles: PROFILE_ORDER.filter(
			(id) => plan.profiles.includes(id) || id === "deep_browser",
		),
		reasons: [
			...plan.reasons,
			"deep_browser: interim web carrier (TODO GATE 8: web_search missing)",
		],
	};
}

/** Ordered, deduplicated union of profile tool names. */
export function composeToolNames(profiles: ToolProfileId[]): string[] {
	const seen = new Set<string>();
	const out: string[] = [];
	for (const id of profiles) {
		for (const name of TOOL_PROFILES[id] ?? []) {
			if (!seen.has(name)) {
				seen.add(name);
				out.push(name);
			}
		}
	}
	return out;
}

/**
 * Names the model may call for this request: the composed union, restricted
 * to tools that actually exist (profiles may name future tools).
 */
export function planActiveTools(text: string, slash: string | null): string[] {
	const registry = buildEditorTools() as Record<string, unknown>;
	const plan = planCapabilities(text, slash);
	return composeToolNames(plan.profiles).filter((name) => name in registry);
}

/**
 * One tested seam for the agent harness: plan from text, then restrict the
 * union to the ATTACHED tool set (the envelope-wrapped registry the agent
 * was constructed with). Returns profiles (for telemetry) + names (for
 * `activeTools`). `opts.toolCalling === false` short-circuits to zero tools:
 * the planner knows (via the session tool-support cache) that this model
 * cannot call functions, so no payload is built. Callers add the fallback
 * notice via `noToolsNotice`.
 */
export function planRequest(
	text: string,
	slash: string | null,
	attached: Record<string, unknown>,
	opts?: { toolCalling?: boolean | null },
): Plan & { activeTools: string[] } {
	if (opts?.toolCalling === false) {
		return {
			profiles: [],
			reasons: ["model lacks tool support — chat-only"],
			activeTools: [],
		};
	}
	const plan = planCapabilities(text, slash);
	const activeTools = composeToolNames(plan.profiles).filter(
		(name) => name in attached,
	);
	return { ...plan, activeTools };
}

/**
 * Deterministic trivial-intent classifier (P2 greeting fast-path).
 *
 * Decides BEFORE the ToolLoopAgent runs whether the message is pure chatter
 * that needs zero tools. Deliberately narrow — anything ambiguous falls
 * through to the normal planner. The MODEL never decides this (that would
 * defeat the fast path); a small explicit pattern set + structural guards do.
 * All must hold: short single segment, conversational shape, no URL, no
 * slash/file reference, no action verb, no retrieval question.
 */
const TRIVIAL_PATTERNS: RegExp[] = [
	/^(hi|hey|hello|yo|sup|howdy|hiya|ciao|aloha|namaste)$/i,
	/^(thanks?|thank you|thx|ty|much appreciated|appreciated)$/i,
	/^(ok|okay|k|got it|noted|cool|great|nice|awesome|perfect|sure|yes|yeah|yep|no|nope)$/i,
	/^(bye|goodbye|see you|good (morning|afternoon|evening|night))$/i,
	/^(how are you|what'?s up|how'?s it going)$/i,
];

export function isTrivialIntent(text: string): boolean {
	const raw = text.trim();
	if (!raw || raw.length > 24 || raw.includes("\n")) return false;
	if (/https?:\/\//i.test(raw) || raw.includes("/")) return false;
	const t = raw
		.toLowerCase()
		.replace(/[!?.,…]+$/, "")
		.trim();
	if (!t) return false;
	// Anchored full-match only: "ok, delete everything" must NOT match via
	// its first word. Anything ambiguous falls through to the normal planner.
	// (Action verbs and retrieval questions can never match these patterns,
	// so no separate guards are needed — and greeting patterns containing
	// question words like "how are you" still match.)
	return TRIVIAL_PATTERNS.some((p) => p.test(t));
}

/**
 * Editor-action verbs. The signal tables cover web/extract/caption/export/
 * media/deep_browser; PLAIN TIMELINE EDITS are the always-on `editor_core`
 * baseline and score nothing — so actionability (and the trivial-intent
 * guard above) needs its own detector.
 */
const EDIT_ACTION_VERBS =
	/\b(trim|split|cut|delete|remove|move|duplicate|copy|add|insert|append|apply|undo|redo|play|pause|rename|resize|crop|rotate|mute|import|download|create|make|generate|fix|adjust)\b/i;

/**
 * True when the request needs tool execution to be honored: either a
 * non-core capability fired, or the text names a timeline mutation.
 * Pure chatter ("hi", "thanks") returns false. Note "what is X" fires the
 * web signal, so it counts as actionable (a web lookup IS a tool action).
 */
export function isActionableRequest(
	text: string,
	profiles: ToolProfileId[],
): boolean {
	if (profiles.some((p) => p !== "editor_core")) return true;
	return EDIT_ACTION_VERBS.test(text);
}

/**
 * Transparent fallback notice injected into instructions when the session
 * model cannot call tools. Informational asks get a one-line notice;
 * actionable asks additionally forbid fake completion — the model must say
 * it cannot execute, never "Done".
 */
export function noToolsNotice(actionable: boolean, model: string): string {
	const name = model.trim() || "this model";
	if (actionable) {
		return `TOOL-LESS MODE: ${name} cannot call functions, so NO editor, browser, or media actions are possible in this run. Answer informational parts normally, but for anything requiring an action you MUST say explicitly that you cannot perform it with the current model and suggest switching to a tool-capable model. NEVER claim an action was performed, completed, downloaded, imported, deleted, or exported — nothing was executed.`;
	}
	return `TOOL-LESS MODE: ${name} cannot call functions. Answer directly from knowledge with no tool calls.`;
}

const VISION_FRAME_MARKER = "[SYSTEM-DELIVERED FRAME";

interface PlanningMessage {
	role?: unknown;
	content?: unknown;
}

function messageText(content: unknown): string {
	if (typeof content === "string") return content;
	if (!Array.isArray(content)) return "";
	const parts: string[] = [];
	for (const part of content) {
		if (
			part &&
			typeof part === "object" &&
			"text" in part &&
			typeof (part as { text: unknown }).text === "string"
		) {
			parts.push((part as { text: string }).text);
		}
	}
	return parts.join("\n");
}

/**
 * Latest plannable user text: scans from the end for the newest user message
 * with real text, SKIPPING system-delivered vision frames (they arrive as
 * user messages and must not collapse a web/media plan to editor_core
 * mid-task). Returns "" when nothing plannable exists.
 */
export function extractPlanningText(messages: unknown): string {
	if (!Array.isArray(messages)) return "";
	for (let i = messages.length - 1; i >= 0; i--) {
		const message = messages[i] as PlanningMessage;
		if (!message || message.role !== "user") continue;
		const text = messageText(message.content).trim();
		if (!text) continue;
		if (text.startsWith(VISION_FRAME_MARKER)) continue;
		return text;
	}
	return "";
}
