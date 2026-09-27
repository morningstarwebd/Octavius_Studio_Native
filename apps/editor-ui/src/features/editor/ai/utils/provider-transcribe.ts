/**
 * Agent-provider caption routing.
 *
 * When the user says "generate captions", the AI work should flow through the
 * provider THEY configured in the agent (ai-store connection) — not a key
 * buried in the caption backend's .env. This module tries the user's
 * provider's OpenAI-compatible /audio/transcriptions endpoint first
 * (whisper-style word-level timestamps).
 *
 * If the provider can't transcribe (most chat-only gateways 404 the audio
 * endpoint), the caller falls back to the caption backend's own AI pipeline —
 * the power-word backend keeps its Groq key as the safety net.
 */

import {
	AI_PROXY_PATH,
	providerRequestUrl,
	transportFor,
} from "../model-client";
import type { AIConnectionConfig } from "../types";

export interface ProviderWord {
	word: string;
	start: number;
	end: number;
	confidence?: number;
	is_power?: boolean;
	is_keyword?: boolean;
}

export interface ProviderTranscribeResult {
	ok: boolean;
	words?: ProviderWord[];
	model?: string;
	/** Why the provider path was skipped/failed — surfaced in the fallback message. */
	reason?: string;
}

/** Minimal built-in power-word list for the agent path (backend has its own richer one). */
const POWER_WORDS = new Set([
	"free",
	"now",
	"today",
	"secret",
	"exclusive",
	"instantly",
	"immediately",
	"proven",
	"guaranteed",
	"limited",
	"new",
	"best",
	"hack",
	"never",
	"stop",
	"money",
	"rich",
	"success",
	"win",
	"fast",
	"easy",
	"finally",
	"reveal",
	"warning",
	"mistake",
	"stop",
	"insane",
	"crazy",
	"unbelievable",
]);

function markPowerWords(
	words: ProviderWord[],
	intensity: "light" | "medium" | "aggressive",
): ProviderWord[] {
	if (intensity === "light") return words;
	// aggressive marks every number and every power word; medium marks
	// numbers + strong power words only (matches the backend's spirit).
	return words.map((w) => {
		const bare = w.word.toLowerCase().replace(/[^a-z0-9]/g, "");
		const isNumber = /\d/.test(bare);
		const isPower =
			POWER_WORDS.has(bare) ||
			(intensity === "aggressive" && bare.length > 3 && isNumber);
		return isPower || isNumber ? { ...w, is_power: true, is_keyword: true } : w;
	});
}

/**
 * Transcribe via the user's configured AI provider.
 * Requires an OpenAI-compatible /audio/transcriptions endpoint (OpenAI works;
 * chat-only gateways fail fast and the caller falls back to the backend).
 */
export async function transcribeViaProvider(
	cfg: AIConnectionConfig,
	file: File,
	opts: {
		language?: string;
		intensity?: "light" | "medium" | "aggressive";
	} = {},
): Promise<ProviderTranscribeResult> {
	if (!cfg?.baseUrl) {
		return {
			ok: false,
			reason: "No AI provider configured in the agent settings.",
		};
	}
	// Phase 4: the LLM credential lives in the Rust vault and is never readable
	// from JS, so the browser can no longer authenticate this endpoint. Audio
	// transcription falls through to the caption backend's own AI pipeline.
	if (!cfg.apiKey) {
		return {
			ok: false,
			reason:
				"Agent-provider transcription needs the vault credential, which cannot leave Rust — using the caption backend pipeline instead.",
		};
	}
	const path = "audio/transcriptions";
	const url = providerRequestUrl(cfg, path);
	const headers: Record<string, string> = { ...(cfg.headers ?? {}) };
	if (cfg.apiKey) headers.Authorization = `Bearer ${cfg.apiKey}`;
	headers.Accept = "application/json";

	const buildForm = (granularity: boolean) => {
		const form = new FormData();
		form.append("file", file, file.name || "audio.wav");
		form.append("model", "whisper-1");
		form.append("response_format", "verbose_json");
		if (opts.language && opts.language !== "hinglish")
			form.append("language", opts.language);
		if (granularity) form.append("timestamp_granularities[]", "word");
		return form;
	};

	const send = async (form: FormData): Promise<Response> => {
		if (transportFor(cfg) === "relay") {
			return fetch(AI_PROXY_PATH, {
				method: "POST",
				headers,
				body: form,
			});
		}
		return fetch(url, { method: "POST", headers, body: form });
	};

	try {
		// Attempt 1: word-level timestamps (whisper-1 supports this).
		let res = await send(buildForm(true));
		if (
			!res.ok &&
			(res.status === 400 || res.status === 404 || res.status === 422)
		) {
			// Attempt 2: plain verbose_json (segments only) — some gateways reject
			// the granularity param. Words are then derived from segments.
			res = await send(buildForm(false));
		}
		if (!res.ok) {
			const body = await res.text().catch(() => "");
			const hint =
				res.status === 404
					? "this provider has no audio transcription endpoint"
					: res.status === 401 || res.status === 403
						? "the provider rejected the API key for audio transcription"
						: `provider responded HTTP ${res.status}`;
			return {
				ok: false,
				reason: `Agent-provider transcription unavailable (${hint}). ${body.slice(0, 140)}`,
			};
		}

		const data = (await res.json()) as {
			words?: { word: string; start: number; end: number }[];
			segments?: {
				text: string;
				start: number;
				end: number;
				words?: { word: string; start: number; end: number }[];
				no_speech_prob?: number;
				avg_logprob?: number;
			}[];
			text?: string;
		};

		let words: ProviderWord[] = [];
		if (data.words?.length) {
			words = data.words.map((w) => ({
				word: w.word,
				start: w.start,
				end: w.end,
				confidence: 1,
			}));
		} else if (data.segments?.length) {
			// Derive word timings proportionally from segment text — good enough
			// for caption grouping when the gateway doesn't return word granules.
			for (const seg of data.segments) {
				const tokens = (seg.text ?? "").trim().split(/\s+/).filter(Boolean);
				const span = Math.max(0.001, (seg.end ?? 0) - (seg.start ?? 0));
				const weights = tokens.map((t) => Math.max(1, t.length));
				const totalWeight = weights.reduce((a, b) => a + b, 0);
				let cursor = seg.start ?? 0;
				tokens.forEach((tok, i) => {
					const dur = span * (weights[i] / totalWeight);
					const conf =
						seg.no_speech_prob != null ? 1 - seg.no_speech_prob : 0.9;
					words.push({
						word: tok,
						start: cursor,
						end: cursor + dur,
						confidence: conf,
					});
					cursor += dur;
				});
			}
		}
		if (!words.length) {
			return { ok: false, reason: "Provider returned no transcribable words." };
		}
		return {
			ok: true,
			model: "whisper-1",
			words: markPowerWords(words, opts.intensity ?? "medium"),
		};
	} catch (err) {
		return {
			ok: false,
			reason: `Agent-provider transcription failed: ${err instanceof Error ? err.message : String(err)}`,
		};
	}
}
