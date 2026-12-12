"use client";

/**
 * hooks/use-shortcuts.ts — central keyboard shortcut registry.
 *
 * One place that knows every global shortcut, so:
 *  - handlers never conflict silently (registering the same keys twice logs
 *    a warning in dev),
 *  - the Help → Keyboard Shortcuts menu can list what exists
 *    (getRegisteredShortcuts),
 *  - new shortcuts migrate incrementally without touching existing ones.
 *
 * Shortcuts registered with a stable `id` are also rebindable: the chosen
 * combo is persisted through `shortcut-bindings.ts` and re-applied on the next
 * registration, so the key map never lives in two places.
 *
 * Usage:
 *   useShortcut("mod+z", () => engineStore.undo(), { description: "Undo" });
 *   useShortcut("mod+k", addMarker, { id: "timeline.addMarker", bindable: true, description: "Add marker at playhead" });
 *
 * Key syntax: "mod" = Ctrl (Win/Linux) or Cmd (macOS); combos are
 * space-separated modifiers + a single key, e.g. "mod+shift+z", "mod+alt+k".
 */

import { useEffect, useRef } from "react";
import {
	comboFromKeyEvent,
	normalizeCombo,
	readShortcutOverrides,
	writeShortcutOverrides,
	type ShortcutOverrides,
} from "./shortcut-bindings";

export interface ShortcutDef {
	id: string;
	/** Effective combo, e.g. "mod+z", "mod+shift+z", "space". */
	keys: string;
	/** Authored combo; reset restores this. */
	defaultKeys: string;
	description: string;
	/** A stable id means the user may rebind it and the change persists. */
	bindable: boolean;
	handler: (e: KeyboardEvent) => void;
}

const registry = new Map<string, ShortcutDef>();
/** Effective combo -> shortcut id. */
const comboIndex = new Map<string, string>();
const overrides: ShortcutOverrides = readShortcutOverrides();
const listeners = new Set<() => void>();

let suspended = false;

function emit(): void {
	for (const listen of listeners) listen();
}

export function subscribeShortcuts(listener: () => void): () => void {
	listeners.add(listener);
	return () => listeners.delete(listener);
}

/** While a dialog captures keys, registered shortcuts must not fire. */
export function suspendShortcuts(value: boolean): void {
	suspended = value;
}

export function getShortcutOverrides(): ShortcutOverrides {
	return { ...overrides };
}

export interface RegisterShortcutInput {
	id: string;
	keys: string;
	description: string;
	bindable?: boolean;
	handler: (e: KeyboardEvent) => void;
}

function dropIndex(combo: string, id: string): void {
	if (comboIndex.get(combo) === id) comboIndex.delete(combo);
}

export function registerShortcut(input: RegisterShortcutInput): () => void {
	const defaultKeys = normalizeCombo(input.keys);
	const combo = overrides[input.id] ?? defaultKeys;
	const previous = registry.get(input.id);
	if (previous) dropIndex(previous.keys, input.id);
	const existing = comboIndex.get(combo);
	if (existing && existing !== input.id) {
		console.warn(
			`[shortcuts] combo "${combo}" already bound to "${existing}" — overriding with "${input.id}". ` +
				`Migrate the older handler or pick different keys.`,
		);
	}
	registry.set(input.id, {
		id: input.id,
		keys: combo,
		defaultKeys,
		description: input.description,
		bindable: input.bindable ?? false,
		handler: input.handler,
	});
	comboIndex.set(combo, input.id);
	return () => {
		registry.delete(input.id);
		dropIndex(combo, input.id);
	};
}

export function getRegisteredShortcuts(): ShortcutDef[] {
	return [...registry.values()].sort((a, b) => a.keys.localeCompare(b.keys));
}

export function findShortcutConflict(
	combo: string,
	exceptId?: string,
): ShortcutDef | null {
	const id = comboIndex.get(normalizeCombo(combo));
	if (!id || id === exceptId) return null;
	return registry.get(id) ?? null;
}

export type SetShortcutResult =
	| { ok: true }
	| { ok: false; conflict?: ShortcutDef };

/** `combo = null` restores the authored binding. */
export function setShortcutBinding(
	id: string,
	combo: string | null,
): SetShortcutResult {
	const def = registry.get(id);
	if (!def || !def.bindable) return { ok: false };
	const next = combo === null ? def.defaultKeys : normalizeCombo(combo);
	if (!next) return { ok: false };
	const conflict = findShortcutConflict(next, id);
	if (conflict) return { ok: false, conflict };
	if (next === def.defaultKeys) delete overrides[id];
	else overrides[id] = next;
	writeShortcutOverrides(overrides);
	dropIndex(def.keys, id);
	registry.set(id, { ...def, keys: next });
	comboIndex.set(next, id);
	emit();
	return { ok: true };
}

function isTextTarget(e: KeyboardEvent): boolean {
	return (
		e.target instanceof HTMLInputElement ||
		e.target instanceof HTMLTextAreaElement ||
		(e.target instanceof HTMLElement && e.target.isContentEditable)
	);
}

function wantsDefaultPrevented(combo: string): boolean {
	return combo.includes("+") || combo === "space";
}

let globalListenerAttached = false;

function attachGlobalListener(): void {
	if (globalListenerAttached || typeof window === "undefined") return;
	globalListenerAttached = true;
	window.addEventListener(
		"keydown",
		(e) => {
			if (suspended) return;
			const combo = comboFromKeyEvent(e);
			const def = registry.get(comboIndex.get(combo) ?? "");
			if (!def) return;
			// Text-field guard: combos WITH a modifier keep working in inputs
			// (e.g. Ctrl+Z in an input is the browser's undo — we still want the
			// editor's undo for canvas-level edits only when NOT in a field);
			// bare-key shortcuts (Escape etc.) also stay active.
			if (isTextTarget(e) && !combo.includes("+")) {
				// bare key inside a text field — let it type
				return;
			}
			def.handler(e);
		},
		{ capture: true },
	);
}

export interface UseShortcutOptions {
	description: string;
	/** Stable id required to make the shortcut rebindable and persistent. */
	id?: string;
	/** Marks the shortcut as user-rebindable in the shortcuts dialog. */
	bindable?: boolean;
	/** Skip inside text inputs/textareas (default true for bare keys only). */
	disabled?: boolean;
}

export function useShortcut(
	keys: string,
	handler: (e: KeyboardEvent) => void,
	options: UseShortcutOptions,
): void {
	const idRef = useRef(
		options.id ?? `${keys}#${Math.random().toString(36).slice(2, 8)}`,
	);
	const id = idRef.current;
	const handlerRef = useRef(handler);
	handlerRef.current = handler;
	const disabledRef = useRef(options.disabled ?? false);
	disabledRef.current = options.disabled ?? false;

	useEffect(() => {
		if (disabledRef.current) return;
		attachGlobalListener();
		const unregister = registerShortcut({
			id,
			keys,
			description: options.description,
			bindable: options.bindable,
			handler: (e) => {
				if (isTextTarget(e)) return;
				// Modifier combos (and Space) are editor-level commands — stop the
				// browser's own handling. Bare letter keys pass through untouched.
				const effective = registry.get(id)?.keys ?? normalizeCombo(keys);
				if (wantsDefaultPrevented(effective)) e.preventDefault();
				handlerRef.current(e);
			},
		});
		return unregister;
		// `keys`/description are part of the identity; handlers read from the ref.
		// D30: `disabled` MUST be a dependency - it gates registration inside this
		// effect, so without it a shortcut mounted disabled never registers when
		// it becomes enabled, and one enabled at mount keeps firing after it is
		// disabled.
	}, [id, keys, options.description, options.bindable, options.disabled]);
}
