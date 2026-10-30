"use client";

/**
 * Persisted shortcut overrides plus the combo helpers the registry and the
 * rebind dialog share.
 *
 * The registry (`use-shortcuts.ts`) stays the only authority over live
 * bindings; this module only decides what survives a reload.
 */

export type ShortcutOverrides = Record<string, string>;

const STORAGE_KEY = "octavius.shortcuts.v1";

export interface KeyStorage {
	getItem(key: string): string | null;
	setItem(key: string, value: string): void;
}

function defaultStorage(): KeyStorage | null {
	try {
		return typeof localStorage === "undefined" ? null : localStorage;
	} catch {
		return null;
	}
}

const KEY_ALIASES: Record<string, string> = {
	spacebar: "space",
	esc: "escape",
	del: "delete",
	return: "enter",
	cmd: "mod",
	meta: "mod",
	ctrl: "mod",
	control: "mod",
	option: "alt",
};

/** Canonical modifier order: mod, shift, alt, then one key. */
export function normalizeCombo(keys: string): string {
	const parts = keys
		.trim()
		.split(/[+\s]+/)
		.filter(Boolean)
		.map((raw) => {
			const lower = raw.toLowerCase();
			return KEY_ALIASES[lower] ?? lower;
		});
	if (parts.length === 0) return "";
	const key = parts[parts.length - 1];
	const mods = parts.slice(0, -1).sort().join("+");
	return mods ? `${mods}+${key}` : key;
}

const MODIFIER_KEYS = new Set(["control", "shift", "alt", "meta", "os"]);

export interface KeyEventLike {
	key: string;
	ctrlKey: boolean;
	metaKey: boolean;
	shiftKey: boolean;
	altKey: boolean;
}

/** Returns "" while only a modifier is held, so capture waits for a real key. */
export function comboFromKeyEvent(e: KeyEventLike): string {
	if (MODIFIER_KEYS.has(e.key.toLowerCase())) return "";
	const mods: string[] = [];
	if (e.ctrlKey || e.metaKey) mods.push("mod");
	if (e.shiftKey) mods.push("shift");
	if (e.altKey) mods.push("alt");
	const key = e.key === " " ? "space" : e.key.toLowerCase();
	return normalizeCombo([...mods, key].join("+"));
}

const KEY_LABELS: Record<string, string> = {
	mod: "Ctrl",
	shift: "Shift",
	alt: "Alt",
	space: "Space",
	escape: "Esc",
	delete: "Del",
	backspace: "⌫",
	enter: "Enter",
	tab: "Tab",
	arrowup: "↑",
	arrowdown: "↓",
	arrowleft: "←",
	arrowright: "→",
};

export function formatCombo(combo: string): string {
	return combo
		.split("+")
		.map((token) => KEY_LABELS[token] ?? token.toUpperCase())
		.join("+");
}

export function readShortcutOverrides(
	storage: KeyStorage | null = defaultStorage(),
): ShortcutOverrides {
	if (!storage) return {};
	try {
		const raw = storage.getItem(STORAGE_KEY);
		if (!raw) return {};
		const parsed: unknown = JSON.parse(raw);
		if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
			return {};
		}
		const overrides: ShortcutOverrides = {};
		for (const [id, value] of Object.entries(parsed as Record<string, unknown>)) {
			if (typeof value !== "string") continue;
			const combo = normalizeCombo(value);
			if (combo) overrides[id] = combo;
		}
		return overrides;
	} catch {
		return {};
	}
}

export function writeShortcutOverrides(
	overrides: ShortcutOverrides,
	storage: KeyStorage | null = defaultStorage(),
): void {
	if (!storage) return;
	try {
		storage.setItem(STORAGE_KEY, JSON.stringify(overrides));
	} catch {
		// Storage quota or privacy mode: the in-memory binding still applies.
	}
}
