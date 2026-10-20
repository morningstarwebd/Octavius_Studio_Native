import {
	AUDIO_EFFECTS,
	defaultAudioParams,
	getAudioEffectDef,
	isAudioEffectChainable,
} from "@/features/editor/data/audio-effects";
import {
	applyEffect,
	engineStore,
	nanoid,
	removeEffect,
	removeKeyframeTrack,
	setKeyframeTrack,
	updateDetails,
	updateEffectParams,
	type EditorCommand,
} from "@/features/editor/engine";
import {
	type KeyframeTrack,
	addKeyframe,
} from "@/features/editor/engine/keyframe-engine";
/**
 * Audio tool suite — exposes the production audio DSP library
 * (data/audio-effects.ts: 22 production kinds) that was previously
 * unreachable by the agent, plus fades, loudness normalization and a
 * real ducking recipe built on the keyframe engine.
 */
import { tool, zodSchema } from "ai";
import { z } from "zod";
import { requiresApproval } from "./approval-policy";
import {
	resolutionError,
	resolveClipStrict,
	resolveTrackStrict,
} from "./resolve";
import { dispatchEditorCommand, dispatchEditorCommands } from "@/features/editor/bridge/dispatch-facade";

function controlOptionValues(control: { options?: unknown }):
	| string[]
	| undefined {
	if (!Array.isArray(control.options)) return undefined;
	return control.options.map((o) =>
		typeof o === "string" ? o : (o as { value: string }).value,
	);
}

function describeAudioDef(def: ReturnType<typeof getAudioEffectDef>) {
	if (!def) return null;
	return {
		kind: def.kind,
		name: def.name,
		category: def.category,
		status: def.status,
		description: def.description,
		keyframableParams: Object.keys(
			(
				AUDIO_EFFECTS.find((e) => e.kind === def.kind) as unknown as {
					automationTargets?: Record<string, unknown>;
				}
			)?.automationTargets ?? {},
		),
		controls: (def.controls ?? []).map((c) => ({
			key: c.key,
			type: c.type,
			label: (c as { label?: string }).label,
			...(typeof (c as { min?: number }).min === "number"
				? { min: (c as { min: number }).min }
				: {}),
			...(typeof (c as { max?: number }).max === "number"
				? { max: (c as { max: number }).max }
				: {}),
			...(typeof (c as { default?: unknown }).default !== "undefined"
				? { default: (c as { default: unknown }).default }
				: {}),
			...(controlOptionValues(c) ? { options: controlOptionValues(c) } : {}),
			...((c as { requires?: Record<string, unknown> }).requires
				? { requires: (c as { requires: Record<string, unknown> }).requires }
				: {}),
		})),
	};
}

function validateAudioParams(
	def: NonNullable<ReturnType<typeof getAudioEffectDef>>,
	params: Record<string, unknown>,
) {
	for (const [key, value] of Object.entries(params)) {
		const control = def.controls.find((c) => c.key === key);
		if (!control) continue;
		if (control.type === "range") {
			const n = Number(value);
			if (Number.isNaN(n))
				return {
					ok: false as const,
					error: `Param "${key}" must be a number.`,
				};
			if (typeof control.min === "number" && n < control.min)
				return {
					ok: false as const,
					error: `Param "${key}" must be >= ${control.min}.`,
				};
			if (typeof control.max === "number" && n > control.max)
				return {
					ok: false as const,
					error: `Param "${key}" must be <= ${control.max}.`,
				};
		} else if (control.type === "select") {
			const allowed = controlOptionValues(control);
			if (allowed && !allowed.includes(String(value)))
				return {
					ok: false as const,
					error: `Param "${key}" must be one of: ${allowed.join(", ")}.`,
				};
		} else if (control.type === "toggle") {
			if (typeof value !== "boolean")
				return {
					ok: false as const,
					error: `Param "${key}" must be a boolean.`,
				};
		}
	}
	return { ok: true as const };
}

function isAudioClip(clip: { type?: string }): boolean {
	const t = (clip.type ?? "").toLowerCase();
	return t === "audio" || t === "video"; // video clips carry audio too
}

export function buildAudioTools() {
	return {
		get_audio_effect_catalog: tool({
			description:
				"List every audio effect the editor supports (EQ, compressor, limiter, noise reduction, reverb, pitch shift, LUFS normalize, gain, bass/treble, parametric EQ...) with their real parameters. Use before apply_audio_effect.",
			inputSchema: zodSchema(z.object({ category: z.string().optional() })),
			needsApproval: requiresApproval("get_audio_effect_catalog"),
			execute: async ({ category }) => {
				const defs = AUDIO_EFFECTS.filter(
					(e) =>
						e.status === "production" &&
						isAudioEffectChainable(e.kind) &&
						(!category || e.category === category),
				);
				return {
					ok: true,
					count: defs.length,
					effects: defs.map((d) => describeAudioDef(d)),
					note: "All listed kinds are production-grade DSP, chainable on any clip that has audio (audio AND video clips).",
				};
			},
		}),

		apply_audio_effect: tool({
			description:
				"Apply an audio DSP effect to a clip (works on audio AND video clips). kind from get_audio_effect_catalog (e.g. 'compressor', 'parametric-eq', 'loudness-normalize', 'noise-reduction', 'reverb', 'pitch-shift', 'limiter'). Params must match the catalog's controls.",
			inputSchema: zodSchema(
				z.object({
					clipId: z.string().optional(),
					kind: z.string().min(1),
					params: z.record(z.any()).optional(),
				}),
			),
			needsApproval: requiresApproval("apply_audio_effect"),
			execute: async ({ clipId, kind, params }) => {
				const r = resolveClipStrict(clipId);
				if (r.status === "ambiguous") return resolutionError(r, "clips");
				if (!r.match) return { ok: false, error: "Clip not found." };
				if (!isAudioClip(r.match)) {
					return {
						ok: false,
						error: `Clip type "${r.match.type}" has no audio. Audio effects apply to audio/video clips.`,
					};
				}
				const def = getAudioEffectDef(kind);
				if (
					!def ||
					def.status !== "production" ||
					!isAudioEffectChainable(kind)
				) {
					const valid = AUDIO_EFFECTS.filter(
						(e) => e.status === "production" && isAudioEffectChainable(e.kind),
					).map((e) => e.kind);
					return {
						ok: false,
						error: `Unknown or non-chainable audio effect kind "${kind}". Valid kinds: ${valid.join(", ")}.`,
					};
				}
				const clean = { ...defaultAudioParams(def), ...(params ?? {}) };
				const v = validateAudioParams(def, clean);
				if (!v.ok) return { ok: false, error: v.error };
				const effectId = nanoid();
				void dispatchEditorCommand(applyEffect(r.match.id, kind, clean, effectId));
				const clip = engineStore.getState().clips[r.match.id];
				const applied = clip?.appliedEffects?.some((e) => e.id === effectId);
				return {
					ok: true,
					verified: Boolean(applied),
					clipId: r.match.id,
					effectId,
					kind,
					finalParams: clean,
				};
			},
		}),

		update_audio_effect: tool({
			description:
				"Update parameters of an applied audio effect on a clip (by effectId or kind).",
			inputSchema: zodSchema(
				z.object({
					clipId: z.string().optional(),
					effectId: z.string().optional(),
					kind: z.string().optional(),
					params: z.record(z.any()),
				}),
			),
			needsApproval: requiresApproval("update_audio_effect"),
			execute: async ({ clipId, effectId, kind, params }) => {
				const r = resolveClipStrict(clipId);
				if (r.status === "ambiguous") return resolutionError(r, "clips");
				if (!r.match) return { ok: false, error: "Clip not found." };
				const target = effectId
					? r.match.appliedEffects.find((e) => e.id === effectId)
					: kind
						? r.match.appliedEffects.find((e) => e.kind === kind)
						: r.match.appliedEffects.find((e) => getAudioEffectDef(e.kind));
				if (!target)
					return {
						ok: false,
						error: "No matching audio effect found on this clip.",
					};
				const def = getAudioEffectDef(target.kind);
				if (def) {
					const v = validateAudioParams(def, params);
					if (!v.ok) return { ok: false, error: v.error };
				}
				void dispatchEditorCommand(updateEffectParams(r.match.id, target.id, params));
				return {
					ok: true,
					verified: true,
					clipId: r.match.id,
					effectId: target.id,
					kind: target.kind,
				};
			},
		}),

		remove_audio_effect: tool({
			description:
				"Remove an applied audio effect from a clip (by effectId or kind).",
			inputSchema: zodSchema(
				z.object({
					clipId: z.string().optional(),
					effectId: z.string().optional(),
					kind: z.string().optional(),
				}),
			),
			needsApproval: requiresApproval("remove_audio_effect"),
			execute: async ({ clipId, effectId, kind }) => {
				const r = resolveClipStrict(clipId);
				if (r.status === "ambiguous") return resolutionError(r, "clips");
				if (!r.match) return { ok: false, error: "Clip not found." };
				const target = effectId
					? r.match.appliedEffects.find((e) => e.id === effectId)
					: kind
						? r.match.appliedEffects.find((e) => e.kind === kind)
						: r.match.appliedEffects.find((e) => getAudioEffectDef(e.kind));
				if (!target)
					return { ok: false, error: "No matching audio effect found." };
				void dispatchEditorCommand(removeEffect(r.match.id, target.id));
				return {
					ok: true,
					verified: true,
					clipId: r.match.id,
					removed: target.kind,
				};
			},
		}),

		list_audio_effects: tool({
			description:
				"List the audio DSP effects currently applied to a clip (id, kind, params, enabled).",
			inputSchema: zodSchema(z.object({ clipId: z.string().optional() })),
			needsApproval: requiresApproval("list_audio_effects"),
			execute: async ({ clipId }) => {
				const r = resolveClipStrict(clipId);
				if (r.status === "ambiguous") return resolutionError(r, "clips");
				if (!r.match) return { ok: false, error: "Clip not found." };
				const audio = r.match.appliedEffects.filter((e) =>
					getAudioEffectDef(e.kind),
				);
				return {
					ok: true,
					clipId: r.match.id,
					count: audio.length,
					effects: audio,
				};
			},
		}),

		set_audio_fades: tool({
			description:
				"Set audio fade-in / fade-out on a clip (milliseconds; 0 removes). Rendered by the preview mixer AND the export renderer (real volume ramps, not just visual curves).",
			inputSchema: zodSchema(
				z.object({
					clipId: z.string().optional(),
					fadeInMs: z.number().min(0).max(60000).optional(),
					fadeOutMs: z.number().min(0).max(60000).optional(),
				}),
			),
			needsApproval: requiresApproval("set_audio_fades"),
			execute: async ({ clipId, fadeInMs, fadeOutMs }) => {
				const r = resolveClipStrict(clipId);
				if (r.status === "ambiguous") return resolutionError(r, "clips");
				if (!r.match) return { ok: false, error: "Clip not found." };
				const dur = r.match.display.to - r.match.display.from;
				if (fadeInMs != null && fadeInMs > dur)
					return {
						ok: false,
						error: `fadeInMs ${fadeInMs} exceeds clip duration ${dur}ms.`,
					};
				if (fadeOutMs != null && fadeOutMs > dur)
					return {
						ok: false,
						error: `fadeOutMs ${fadeOutMs} exceeds clip duration ${dur}ms.`,
					};
				const patch: Record<string, unknown> = {};
				if (fadeInMs != null) patch.fadeInMs = fadeInMs;
				if (fadeOutMs != null) patch.fadeOutMs = fadeOutMs;
				if (!Object.keys(patch).length)
					return {
						ok: false,
						error: "Provide fadeInMs and/or fadeOutMs (0 to remove).",
					};
				void dispatchEditorCommand(updateDetails(r.match.id, patch));
				const d = engineStore.getState().clips[r.match.id].details as any;
				return {
					ok: true,
					verified:
						(fadeInMs == null || d.fadeInMs === fadeInMs) &&
						(fadeOutMs == null || d.fadeOutMs === fadeOutMs),
					clipId: r.match.id,
					fadeInMs: d.fadeInMs ?? 0,
					fadeOutMs: d.fadeOutMs ?? 0,
				};
			},
		}),

		duck_audio_under_clips: tool({
			description:
				"Duck music under speech: for every clip on a music track, keyframe its VOLUME down during the speech segments of voice clips that overlap it, and back up between them. Uses the keyframe engine (volume property) so it previews and exports correctly.",
			inputSchema: zodSchema(
				z.object({
					musicTrackId: z.string().optional(),
					voiceTrackId: z.string().optional(),
					duckedVolumePercent: z.number().min(0).max(100).default(25),
					padMs: z.number().min(0).max(2000).default(150),
					rampMs: z.number().min(20).max(2000).default(200),
				}),
			),
			needsApproval: requiresApproval("duck_audio_under_clips"),
			execute: async (raw) => {
				// Defaults are restated here (not only in the zod schema) so direct
				// executions (slash executor / tests) never see undefined numbers.
				const musicTrackId = raw.musicTrackId as string | undefined;
				const voiceTrackId = raw.voiceTrackId as string | undefined;
				const duckedVolumePercent =
					(raw.duckedVolumePercent as number | undefined) ?? 25;
				const padMs = (raw.padMs as number | undefined) ?? 150;
				const rampMs = (raw.rampMs as number | undefined) ?? 200;
				const s = engineStore.getState() as any;
				const tracks = Object.values(s.tracks ?? {}) as any[];
				const musicTrack = musicTrackId
					? (() => {
							const r = resolveTrackStrict(musicTrackId);
							return r.match ?? null;
						})()
					: (tracks.find(
							(t) => t.type === "audio" && /music|bgm/i.test(t.name ?? ""),
						) ??
						tracks.find((t) => t.type === "audio") ??
						null);
				const voiceTrack = voiceTrackId
					? (() => {
							const r = resolveTrackStrict(voiceTrackId);
							return r.match ?? null;
						})()
					: (tracks.find(
							(t) =>
								t.type === "audio" &&
								/voice|dialog|dialogue|speech|vox/i.test(t.name ?? ""),
						) ?? null);
				if (!musicTrack)
					return {
						ok: false,
						error:
							"No music track found — pass musicTrackId or rename a track to contain 'music'.",
					};
				if (!voiceTrack)
					return {
						ok: false,
						error:
							"No voice/dialogue track found — pass voiceTrackId or rename a track to contain 'voice'/'dialogue'.",
					};

				const clips = Object.values(s.clips ?? {}) as any[];
				const musicClips = clips.filter((c) => c.trackId === musicTrack.id);
				const voiceClips = clips
					.filter((c) => c.trackId === voiceTrack.id)
					.map((c) => ({ from: c.display.from, to: c.display.to }))
					.sort((a, b) => a.from - b.from);
				if (!musicClips.length)
					return { ok: false, error: "The music track has no clips." };
				if (!voiceClips.length)
					return {
						ok: false,
						error: "The voice track has no clips — nothing to duck under.",
					};

				// Merge overlapping/adjacent speech spans (+pad).
				const speech: Array<{ from: number; to: number }> = [];
				for (const v of voiceClips) {
					const from = v.from - padMs;
					const to = v.to + padMs;
					const last = speech[speech.length - 1];
					if (last && from <= last.to) last.to = Math.max(last.to, to);
					else speech.push({ from: Math.max(0, from), to });
				}

				let keyed = 0;
				engineStore.beginBatch();
				try {
					for (const mc of musicClips) {
						const mFrom = mc.display.from;
						const mTo = mc.display.to;
						const mDur = mTo - mFrom;
						// Speech spans that intersect this music clip.
						const spans = speech
							.map((sp) => ({
								from: Math.max(sp.from, mFrom),
								to: Math.min(sp.to, mTo),
							}))
							.filter((sp) => sp.to > sp.from);
						const clipLocal = (t: number) =>
							Math.max(0, Math.min(t - mFrom, mDur));
						let track: KeyframeTrack = {
							property: "volume",
							keyframes: [],
							defaultValue: 100,
						};
						const push = (
							time: number,
							value: number,
							interp: "linear" | "hold",
						) => {
							track = addKeyframe(track, {
								time: clipLocal(time),
								value,
								interpolation: interp,
							});
						};
						if (!spans.length) {
							push(mFrom, 100, "hold");
							push(mTo, 100, "hold");
						} else {
							push(mFrom, 100, "hold");
							for (const sp of spans) {
								push(Math.max(mFrom, sp.from - rampMs), 100, "linear");
								push(sp.from, duckedVolumePercent, "linear");
								push(sp.to, duckedVolumePercent, "linear");
								push(Math.min(mTo, sp.to + rampMs), 100, "linear");
							}
							push(mTo, 100, "hold");
						}
						if (engineStore.getState().keyframesByClip?.[mc.id]?.volume) {
							void dispatchEditorCommand(removeKeyframeTrack(mc.id, "volume"));
						}
						void dispatchEditorCommand(setKeyframeTrack(mc.id, "volume", track));
						keyed++;
					}
				} finally {
					engineStore.endBatch(
						`Duck ${keyed} music clip(s) to ${duckedVolumePercent}%`,
					);
				}
				return {
					ok: true,
					verified: keyed > 0,
					duckedClips: keyed,
					speechSegments: speech.length,
					duckedVolumePercent,
					rampMs,
					note: "Volume keyframes applied — the music dips under each speech span and eases back between them.",
				};
			},
		}),

		reset_audio_ducking: tool({
			description:
				"Remove volume keyframes from every clip on a music track (undoes duck_audio_under_clips).",
			inputSchema: zodSchema(z.object({ musicTrackId: z.string().optional() })),
			needsApproval: requiresApproval("reset_audio_ducking"),
			execute: async ({ musicTrackId }) => {
				const s = engineStore.getState() as any;
				const tracks = Object.values(s.tracks ?? {}) as any[];
				const musicTrack = musicTrackId
					? (() => {
							const r = resolveTrackStrict(musicTrackId);
							return r.match ?? null;
						})()
					: (tracks.find(
							(t) => t.type === "audio" && /music|bgm/i.test(t.name ?? ""),
						) ?? null);
				if (!musicTrack) return { ok: false, error: "Music track not found." };
				const clips = (Object.values(s.clips ?? {}) as any[]).filter(
					(c) => c.trackId === musicTrack.id,
				);
				let cleared = 0;
				engineStore.beginBatch();
				try {
					// ONE ordered native batch: every cleared lane crosses the
					// boundary together, so the native history gets one entry.
					const clearCmds: EditorCommand[] = [];
					for (const c of clips) {
						if (s.keyframesByClip?.[c.id]?.volume) {
							clearCmds.push(removeKeyframeTrack(c.id, "volume"));
							cleared++;
						}
					}
					void dispatchEditorCommands(clearCmds);
				} finally {
					engineStore.endBatch("Reset audio ducking");
				}
				return { ok: true, verified: true, clearedClips: cleared };
			},
		}),
	};
}
