import { engineStore } from "@/features/editor/engine/engine-core";
import { CAPABILITIES } from "./capability-map";
import { ANIM_KEYS } from "./tools/animation-tools";
/**
 * Slash-command layer.
 *
 * Slash commands are DETERMINISTIC ALIASES over the existing AI tools — they do
 * NOT implement any editing logic of their own. `/delete last clip` resolves to
 * the same `delete_clip` tool with `clipId: "last clip"`, which then goes through
 * the exact same semantic resolver, the same approval policy (APPROVAL_REQUIRED_TOOLS),
 * and the same tool .execute() that a natural-language request would.
 *
 * The trailing text after the command name is passed straight through as the
 * tool's primary reference argument, so positional/semantic references
 * ("last clip", "on V1", "at 32s") work identically whether typed or spoken.
 */
import { parseTimeMs } from "./tools/semantic-resolve";
import { BLEND_MODES } from "./tools/style-tools";
import { isSilenceIntensity } from "./tools/silence-modes";

/**
 * Current playhead in ms, for commands where "no time given" means "here".
 * The old parsers used a literal `0`, so a bare `/cut`, `/move`, `/marker` or
 * `/go` silently operated on time zero instead of where the user was looking —
 * a data-destroying surprise (split at 0, move the clip to 0).
 */
function playheadMs(): number {
	return engineStore.getState().ui?.playheadTime ?? 0;
}

/** Case-insensitive lookup against a tool's enum values. */
function matchEnum(
	value: string,
	values: readonly string[],
): string | undefined {
	const needle = value.trim().toLowerCase();
	return values.find((v) => v.toLowerCase() === needle);
}

export type SlashCommand =
	| { kind: "tool"; name: string; args: Record<string, unknown> }
	| { kind: "engine"; op: "undo" | "redo" }
	| { kind: "settings"; action: "model" | "provider"; value: string }
	| { kind: "help"; reason?: string; suggestion?: string };

/** Strip leading filler words that remain after a time token is removed. */
function stripFiller(text: string): string {
	return text.replace(/^(at|on|to|in|the)\s+/i, "").trim();
}

/** Pull the first time expression out of a string, returning ms and the remainder. */
function pullTime(text: string): { ms: number | null; rest: string } {
	const timeMatch = text.match(
		/(\d{1,3}:[0-5]?\d(?::[0-5]?\d)?)|\b(\d+(?:\.\d+)?\s*(?:ms|s|sec|secs|seconds|second))\b/i,
	);
	if (!timeMatch) return { ms: null, rest: text };
	const ms = parseTimeMs(timeMatch[0]);
	const rest = stripFiller(
		(
			text.slice(0, timeMatch.index) +
			" " +
			text.slice(timeMatch.index! + timeMatch[0].length)
		)
			.replace(/\s+/g, " ")
			.trim(),
	);
	return { ms, rest };
}

function pullAllTimes(text: string): { times: number[]; rest: string } {
	let rest = text;
	const times: number[] = [];
	for (;;) {
		const { ms, rest: r } = pullTime(rest);
		if (ms == null) break;
		times.push(ms);
		rest = r;
	}
	return { times, rest };
}

const TOOLS: Record<
	string,
	(rest: string) => { name: string; args: Record<string, unknown> }
> = {
	cut: (rest) => {
		const { ms, rest: clip } = pullTime(rest);
		return {
			name: "split_clip",
			args: { clipId: clip || undefined, atMs: ms ?? playheadMs() },
		};
	},
	split: (rest) => {
		const { ms, rest: clip } = pullTime(rest);
		return {
			name: "split_clip",
			args: { clipId: clip || undefined, atMs: ms ?? playheadMs() },
		};
	},
	trim: (rest) => {
		const { times, rest: clip } = pullAllTimes(rest);
		if (times.length >= 2)
			return {
				name: "trim_clip",
				args: { clipId: clip || undefined, startMs: times[0], endMs: times[1] },
			};
		if (times.length === 1)
			return {
				name: "trim_clip",
				args: { clipId: clip || undefined, startMs: 0, endMs: times[0] },
			};
		return { name: "trim_clip", args: { clipId: rest || undefined } };
	},
	delete: (rest) => ({
		name: "delete_clip",
		args: { clipId: rest || undefined },
	}),
	move: (rest) => {
		const { ms, rest: clip } = pullTime(rest);
		return {
			name: "move_clip",
			args: { clipId: clip || undefined, toMs: ms ?? playheadMs() },
		};
	},
	duplicate: (rest) => ({
		name: "duplicate_clip",
		args: { clipId: rest || undefined },
	}),
	import: (rest) => {
		// `/import folder` / `/import dir` / `/import all` → import a whole folder.
		const dir = /^(folder|directory|dir|all)\b/i.test(rest.trim());
		return { name: "import_media", args: dir ? { directory: true } : {} };
	},
	organize: (rest) => {
		// "/organize <files> to <folder>" — split the file list on commas/"and"
		// so multiple assets are named individually. The old code sent the whole
		// phrase as ONE name, which fuzzy-matched nothing and then fell back to
		// the selected upload (moving the wrong file).
		const m = rest.match(/^(.*?)\s+to\s+(.+)$/i);
		// "/organize to <folder>" (no files) — the leading "to" has no preceding
		// space, so the pattern above misses it and it would become a file name.
		const mLeadingTo = rest.match(/^to\s+(.+)$/i);
		if (mLeadingTo) {
			return {
				name: "move_media_to_folder",
				args: { folderName: mLeadingTo[1].trim() },
			};
		}
		if (m) {
			const files = m[1]
				.split(/\s*(?:,|\band\b)\s*/i)
				.map((s) => s.trim())
				.filter(Boolean);
			return {
				name: "move_media_to_folder",
				args: files.length
					? { fileNames: files, folderName: m[2].trim() }
					: { folderName: m[2].trim() },
			};
		}
		const names = rest
			.split(/\s*(?:,|\band\b)\s*/i)
			.map((s) => s.trim())
			.filter(Boolean);
		return {
			name: "move_media_to_folder",
			args: names.length ? { fileNames: names } : {},
		};
	},
	// Locked plan 05.2 / Phase 19: slash converges on the SAME tool contract
	// as natural language. `/silence aggressive` and "Remove silence
	// aggressively." both reach remove_silence(mode="aggressive"); a bare
	// `/silence` omits `mode` and therefore produces the same clarification
	// question instead of silently defaulting to balanced.
	silence: (rest) => {
		const [head, ...tail] = rest.split(/\s+/).filter(Boolean);
		const mode = isSilenceIntensity(head) ? head.toLowerCase() : undefined;
		const clipRef = mode ? tail.join(" ") : rest.trim();
		return {
			name: "remove_silence",
			args: {
				...(mode ? { mode } : {}),
				...(clipRef ? { clipId: clipRef } : {}),
			},
		};
	},
	captions: (rest) => ({
		name: "transcribe_media",
		args: { fileId: rest || undefined },
	}),
	text: (rest) => ({ name: "add_text", args: { text: rest } }),
	effect: (rest) => {
		const [kind, ...clipParts] = rest.split(/\s+/);
		return {
			name: "apply_effect",
			args: {
				kind: kind ?? undefined,
				clipId: clipParts.join(" ") || undefined,
			},
		};
	},
	transition: (rest) => {
		// "/transition crossfade 1:20 [between X and Y]" — kind first, then optional refs.
		const [kind, ...restParts] = rest.split(/\s+/);
		const tail = restParts.join(" ");
		const andMatch = tail.match(/^(.*?)\s+(?:and|between)\s+(.+)$/i);
		const reverseAnd = tail.match(/^(.+?)\s+and\s+(.+)$/i);
		if (andMatch) {
			return {
				name: "apply_transition",
				args: {
					kind: kind || undefined,
					outgoingClipId: andMatch[1].trim() || undefined,
					incomingClipId: andMatch[2].trim() || undefined,
				},
			};
		}
		if (reverseAnd) {
			return {
				name: "apply_transition",
				args: {
					kind: kind || undefined,
					outgoingClipId: reverseAnd[1].trim(),
					incomingClipId: reverseAnd[2].trim(),
				},
			};
		}
		return {
			name: "apply_transition",
			args: { kind: kind || undefined, outgoingClipId: tail || undefined },
		};
	},
	marker: (rest) => {
		const { ms, rest: label } = pullTime(rest);
		return {
			name: "add_marker",
			args: { timeMs: ms ?? playheadMs(), label: label || undefined },
		};
	},

	// ── Agent-harness aliases ──────────────────────────────────────────────────
	"undo-agent": () => ({ name: "undo_agent_task", args: {} }),
	"redo-agent": () => ({ name: "redo_agent_task", args: {} }),
	usage: () => ({ name: "get_agent_usage", args: {} }),
	context: () => ({ name: "get_context", args: {} }),
	inspect: (rest) => ({
		name: "inspect_frame",
		args: { timeMs: pullTime(rest).ms ?? undefined },
	}),
	skill: () => ({ name: "list_skills", args: {} }),
	audio: (rest) => {
		const [kind, ...clipParts] = rest.split(/\s+/);
		return {
			name: "apply_audio_effect",
			args: {
				kind: kind || undefined,
				clipId: clipParts.join(" ") || undefined,
			},
		};
	},
	duck: () => ({ name: "duck_audio_under_clips", args: {} }),
	mask: (rest) => {
		// The remainder used to be dropped, so "/mask rect on V1" lost the target.
		const [shape, ...restParts] = rest.split(/\s+/);
		const s = (shape || "ellipse").toLowerCase();
		const shapeOut = s === "rect" || s === "rectangle" ? "rect" : "ellipse";
		return {
			name: "add_mask",
			args: { shape: shapeOut, clipId: restParts.join(" ") || undefined },
		};
	},
	blend: (rest) => {
		// `mode` is a lowercase z.enum, so "/blend Multiply" failed validation.
		const [mode, ...clipParts] = rest.split(/\s+/);
		return {
			name: "set_blend_mode",
			args: {
				mode: matchEnum(mode, BLEND_MODES) ?? (mode || undefined),
				clipId: clipParts.join(" ") || undefined,
			},
		};
	},
	fade: (rest) => {
		const { times } = pullAllTimes(rest);
		const restLower = rest.toLowerCase();
		const out = restLower.includes("out") || restLower.startsWith("out ");
		// A bare `/fade` used to write fadeInMs:0 — a no-op reported as done.
		if (!times.length) return { name: "set_audio_fades", args: {} };
		if (out) return { name: "set_audio_fades", args: { fadeOutMs: times[0] } };
		return {
			name: "set_audio_fades",
			args: {
				fadeInMs: times[0],
				...(times[1] != null ? { fadeOutMs: times[1] } : {}),
			},
		};
	},
	ramp: (rest) => {
		const { times } = pullAllTimes(rest);
		if (times.length < 2) return { name: "set_speed_ramp", args: {} };
		// `times` are all time values, so the old `times[2] ?? 50` rate was always
		// the hardcoded 50%. Accept an explicit percentage instead.
		const pct = rest.match(/(\d{1,3})\s*%/);
		const rate = pct ? Number(pct[1]) : 50;
		return {
			name: "set_speed_ramp",
			args: {
				segments: [
					{ fromMs: 0, toMs: times[0], ratePercent: rate },
					{ fromMs: times[0], toMs: times[1], ratePercent: 100 },
				],
			},
		};
	},
	animate: (rest) => {
		// `animation` is a z.enum of camelCase keys, so "/animate slideup" failed.
		const [animation, ...clipParts] = rest.split(/\s+/);
		return {
			name: "apply_text_animation",
			args: {
				animation: matchEnum(animation, ANIM_KEYS) ?? (animation || undefined),
				clipId: clipParts.join(" ") || undefined,
			},
		};
	},
	grade: (rest) => ({
		name: "apply_color_grading",
		args: {
			clipId: rest || undefined,
			params: rest
				? { basicCorrection: { contrast: 12, saturation: 108 } }
				: undefined,
		},
	}),
	find: (rest) => ({ name: "web_search", args: { query: rest } }),
	search: (rest) => ({ name: "web_search", args: { query: rest } }),
	// GATE 11: stock discovery keeps its own aliases (browser-first media).
	footage: (rest) => ({ name: "search_media", args: { query: rest } }),
	image: (rest) => ({ name: "search_media", args: { query: rest, mediaType: "image" } }),
	// GATE 11: deep-web entry points into the same capability system NL uses.
	open: (rest) => ({ name: "browser_navigate", args: { url: rest.trim() } }),
	extract: (rest) => ({ name: "research_extract", args: { url: rest.trim() } }),

	// ── New aliases wired to capability-map tools (P1–P9) ──────────────────────
	play: () => ({ name: "play", args: {} }),
	pause: () => ({ name: "pause", args: {} }),
	stop: () => ({ name: "stop", args: {} }),
	go: (rest) => ({
		name: "set_playhead",
		args: { timeMs: pullTime(rest).ms ?? playheadMs() },
	}),
	zoom: (rest) => {
		const lvl = rest.trim().toLowerCase();
		if (lvl === "fit") return { name: "set_zoom", args: { fit: true } };
		// `Number("")` is 0, so a bare "/zoom" produced an invalid zoom.
		if (!lvl) return { name: "set_zoom", args: {} };
		const n = Number(lvl);
		return {
			name: "set_zoom",
			args: { zoom: Number.isNaN(n) ? undefined : n },
		};
	},
	loop: (rest) => {
		// "/loop" with no args clears the work area; "/loop 5s 10s" sets it.
		const trimmed = rest.trim();
		if (!trimmed) {
			return { name: "loop", args: { markInMs: null, markOutMs: null } };
		}
		const { times } = pullAllTimes(trimmed);
		return {
			name: "loop",
			args: {
				markInMs: times[0] ?? null,
				markOutMs: times[1] ?? null,
			},
		};
	},
	step: (rest) => {
		// "/step", "/step 3", "/step -2", "/step back", "/step back 3" — the old
		// code only understood a leading "-", so "back" stepped FORWARD.
		const trimmed = rest.trim().toLowerCase();
		const back =
			trimmed.startsWith("-") || /^(back|b|prev|previous)\b/.test(trimmed);
		const framesMatch = trimmed.replace(/^[-\s]+/, "").match(/(\d+)/);
		const frames = framesMatch ? Number(framesMatch[0]) : 1;
		return { name: "step_frame", args: { direction: back ? -1 : 1, frames } };
	},
	ripple: (rest) => ({
		name: "ripple_delete",
		args: { clipId: rest || undefined },
	}),
	merge: (rest) => {
		// "/merge A and B" | "/merge A" (merges A with its next neighbor) | "/merge" (two selected).
		const parts = rest
			.split(/\s+and\s+/i)
			.map((p) => p.trim())
			.filter(Boolean);
		if (parts.length >= 2)
			return { name: "merge_clips", args: { clipIds: parts.slice(0, 2) } };
		if (parts.length === 1)
			return { name: "merge_clips", args: { clipId: parts[0] } };
		return { name: "merge_clips", args: {} };
	},
	unmerge: (rest) => ({
		name: "unmerge_clip",
		args: { clipId: rest || undefined },
	}),
	rename: (rest) => {
		// "/rename <name>" (selected clip) or "/rename <clip> to <name>" — the old
		// code sent the WHOLE line as the name, so "/rename last clip to Intro"
		// literally renamed the clip to "last clip to Intro".
		const m = rest.match(/^(.*?)\s+(?:to|as)\s+(.+)$/i);
		if (m) {
			return {
				name: "rename_clip",
				args: { clipId: m[1].trim() || undefined, name: m[2].trim() },
			};
		}
		return { name: "rename_clip", args: { name: rest.trim() || undefined } };
	},
	label: (rest) => {
		const color = rest.trim();
		return { name: "set_clip_label", args: { color } };
	},
	enable: (rest) => {
		const v = rest.trim().toLowerCase();
		const on = !(v === "off" || v === "false" || v === "no");
		return { name: "toggle_clip_enabled", args: { enabled: on } };
	},
	export: () => ({ name: "export_video", args: {} }),
	"select-all": () => ({ name: "select_all", args: {} }),
	track: (rest) => {
		const m = rest.match(/(video|audio|subtitle|caption|text|overlay)/i);
		const raw = m?.[1]?.toLowerCase();
		// Map user words to the add_track tool's `type` enum exactly.
		const kind =
			raw === "subtitle"
				? "caption"
				: ((raw as
						| "video"
						| "audio"
						| "caption"
						| "text"
						| "overlay"
						| undefined) ?? "video");
		return { name: "add_track", args: { type: kind } };
	},
};

const ENGINE: Record<string, "undo" | "redo"> = {
	undo: "undo",
	redo: "redo",
};

const SETTINGS: Record<string, "model" | "provider"> = {
	model: "model",
	models: "model",
	provider: "provider",
};

export function parseSlashCommand(input: string): SlashCommand | null {
	if (!input.startsWith("/")) return null;
	const body = input.slice(1).trim();
	if (!body) return { kind: "help" };
	const sp = body.indexOf(" ");
	const name = (sp === -1 ? body : body.slice(0, sp)).toLowerCase();
	const rest = sp === -1 ? "" : body.slice(sp + 1).trim();

	if (name === "help" || name === "?") return { kind: "help" };
	if (name in ENGINE) return { kind: "engine", op: ENGINE[name] };
	if (name in SETTINGS)
		return { kind: "settings", action: SETTINGS[name], value: rest };
	if (name in TOOLS) {
		const { name: toolName, args } = TOOLS[name](rest);
		return { kind: "tool", name: toolName, args };
	}
	// A typo used to silently print the whole help list, which reads as "slash is
	// broken". Report the unknown alias and suggest the closest match.
	const near = SLASH_COMMAND_NAMES.filter(
		(alias) =>
			alias.startsWith(name[0] ?? "") || name.startsWith(alias[0] ?? ""),
	).slice(0, 5);
	return {
		kind: "help",
		reason: `Unknown command "/${name}".`,
		...(near.length ? { suggestion: `Did you mean: ${near.join(", ")}?` } : {}),
	};
}

export const SLASH_COMMAND_NAMES = [
	...Object.keys(TOOLS),
	...Object.keys(ENGINE),
	...Object.keys(SETTINGS),
	"help",
];

/**
 * Aliases that are COMPLETE on their own — they take no arguments, so Enter
 * should run them immediately instead of only completing them to "/alias ".
 * Without this, `/import` + Enter appeared to do nothing (the first Enter
 * completed the alias, the second ran it).
 */
export const NO_ARG_SLASH_COMMANDS = new Set<string>([
	"import",
	"export",
	"play",
	"pause",
	"stop",
	"select-all",
	"usage",
	"context",
	"skill",
	"duck",
	"undo",
	"redo",
	"undo-agent",
	"redo-agent",
	"help",
	"?",
]);

/** True when `alias` is a complete command needing no further input. */
export function isNoArgSlashCommand(alias: string): boolean {
	return NO_ARG_SLASH_COMMANDS.has(alias.toLowerCase());
}

/** Command palette entries for the AI input dropdown (P5): alias → tool id + label. */
export interface SlashPaletteEntry {
	alias: string;
	toolId: string;
	description?: string;
}

export const SLASH_PALETTE: SlashPaletteEntry[] = [
	...Object.keys(TOOLS).map((alias) => {
		const { name } = TOOLS[alias]("");
		return {
			alias,
			toolId: name,
			description: CAPABILITIES.find((c) => c.id === name)?.label,
		};
	}),
	...Object.keys(ENGINE).map((alias) => ({
		alias,
		toolId: `engine:${alias}`,
		description: alias,
	})),
	...Object.keys(SETTINGS).map((alias) => ({
		alias,
		toolId: `settings:${alias}`,
		description: alias,
	})),
	{ alias: "help", toolId: "help", description: "Show available commands" },
];
