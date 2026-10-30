/**
 * Remembered "look" presets.
 *
 * Presets are app-level, like the capture preferences: they survive closing
 * the panel and opening another project, and they never travel inside a clip.
 * The library is repaired rather than rejected on read — a corrupt or
 * hand-edited entry is dropped (or its fields fall back to the default look)
 * so a bad snapshot can never poison an apply.
 */

import { capturePresetSnapshot, type RecordlyPreset } from "../presets";
import { createDefaultRecordlyData } from "../commands";

export const PRESET_STORAGE_KEY = "octavius-recordly-presets";
export const PRESET_STORAGE_VERSION = 1;
export const MAX_PRESETS = 50;

/** The slice of `localStorage` this module needs. */
export interface PresetStorage {
	getItem(key: string): string | null;
	setItem(key: string, value: string): void;
}

function browserStorage(): PresetStorage | null {
	try {
		return typeof window === "undefined" ? null : window.localStorage;
	} catch {
		return null;
	}
}

/** The shape every stored snapshot is repaired against. */
const SNAPSHOT_TEMPLATE = capturePresetSnapshot(createDefaultRecordlyData());

function repairValue(template: unknown, raw: unknown): unknown {
	if (typeof template === "number") {
		return typeof raw === "number" && Number.isFinite(raw) ? raw : template;
	}
	if (typeof template === "string") {
		return typeof raw === "string" ? raw : template;
	}
	if (typeof template === "boolean") {
		return typeof raw === "boolean" ? raw : template;
	}
	if (template !== null && typeof template === "object") {
		const source =
			raw !== null && typeof raw === "object" && !Array.isArray(raw)
				? (raw as Record<string, unknown>)
				: {};
		const repaired: Record<string, unknown> = {};
		for (const [key, child] of Object.entries(
			template as Record<string, unknown>,
		)) {
			repaired[key] = repairValue(child, source[key]);
		}
		return repaired;
	}
	return template;
}

/** Repair one untrusted snapshot; `null` when it is not an object at all. */
export function repairPresetSnapshot(
	raw: unknown,
): RecordlyPreset["snapshot"] | null {
	if (raw === null || typeof raw !== "object" || Array.isArray(raw)) {
		return null;
	}
	return repairValue(
		SNAPSHOT_TEMPLATE,
		raw,
	) as RecordlyPreset["snapshot"];
}

function parsePreset(raw: unknown): RecordlyPreset | null {
	if (raw === null || typeof raw !== "object" || Array.isArray(raw)) {
		return null;
	}
	const record = raw as Record<string, unknown>;
	if (typeof record.id !== "string" || record.id.length === 0) return null;
	const snapshot = repairPresetSnapshot(record.snapshot);
	if (!snapshot) return null;
	const name =
		typeof record.name === "string" && record.name.trim().length > 0
			? record.name
			: "Preset";
	const createdAt =
		typeof record.createdAt === "string" ? record.createdAt : "";
	const updatedAt =
		typeof record.updatedAt === "string" ? record.updatedAt : createdAt;
	return { id: record.id, name, createdAt, updatedAt, snapshot };
}

/** Accepts the versioned envelope or a bare array of presets. */
export function parsePresetLibrary(value: unknown): RecordlyPreset[] {
	const list = Array.isArray(value)
		? value
		: value !== null && typeof value === "object"
			? (value as { presets?: unknown }).presets
			: null;
	if (!Array.isArray(list)) return [];
	const seen = new Set<string>();
	const presets: RecordlyPreset[] = [];
	for (const entry of list) {
		const preset = parsePreset(entry);
		if (!preset || seen.has(preset.id)) continue;
		seen.add(preset.id);
		presets.push(preset);
		if (presets.length >= MAX_PRESETS) break;
	}
	return presets;
}

export function readPresetLibrary(
	storage: PresetStorage | null = browserStorage(),
): RecordlyPreset[] {
	if (!storage) return [];
	try {
		const raw = storage.getItem(PRESET_STORAGE_KEY);
		return raw ? parsePresetLibrary(JSON.parse(raw)) : [];
	} catch {
		return [];
	}
}

export function writePresetLibrary(
	presets: RecordlyPreset[],
	storage: PresetStorage | null = browserStorage(),
): void {
	if (!storage) return;
	try {
		storage.setItem(
			PRESET_STORAGE_KEY,
			JSON.stringify({
				version: PRESET_STORAGE_VERSION,
				presets: presets.slice(0, MAX_PRESETS),
			}),
		);
	} catch {
		// A full or blocked storage must not break the inspector.
	}
}

/** Newest first, one entry per id, capped. */
export function upsertPreset(
	presets: RecordlyPreset[],
	preset: RecordlyPreset,
): RecordlyPreset[] {
	return [preset, ...presets.filter((entry) => entry.id !== preset.id)].slice(
		0,
		MAX_PRESETS,
	);
}
