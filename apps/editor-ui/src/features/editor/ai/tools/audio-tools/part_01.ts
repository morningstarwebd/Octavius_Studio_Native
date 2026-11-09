// Part 1 of the split module (mechanical; logic unchanged).
import {
	AUDIO_EFFECTS,
	defaultAudioParams,
	getAudioEffectDef,
	isAudioEffectChainable,
} from "@/features/editor/data/audio-effects";


export function controlOptionValues(control: { options?: unknown }):
	| string[]
	| undefined {
	if (!Array.isArray(control.options)) return undefined;
	return control.options.map((o) =>
		typeof o === "string" ? o : (o as { value: string }).value,
	);
}

export function describeAudioDef(def: ReturnType<typeof getAudioEffectDef>) {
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

export function validateAudioParams(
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

export function isAudioClip(clip: { type?: string }): boolean {
	const t = (clip.type ?? "").toLowerCase();
	return t === "audio" || t === "video"; // video clips carry audio too
}
