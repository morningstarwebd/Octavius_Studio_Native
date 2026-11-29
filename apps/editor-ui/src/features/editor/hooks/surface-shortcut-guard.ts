"use client";

/**
 * Shared arbitration for editor transport shortcuts.
 *
 * Space / arrows / I / O / M used to be handled by three independent global
 * `window.keydown` listeners (Source Monitor, Timeline header, marker store).
 * With the Source panel selected a single Space press therefore drove the
 * source media element AND the native Program clock, sequence marks and
 * sequence markers. `preventDefault()` cannot stop another listener on the
 * same window target, so every listener must consult this guard instead.
 *
 * This is deliberately a pure function: the rules are testable without a DOM
 * and every surface uses the same definition of "this key is mine".
 */

export type ShortcutSurface = "source" | "program";

function asElement(target: EventTarget | null): HTMLElement | null {
	if (typeof HTMLElement === "undefined") return null;
	return target instanceof HTMLElement ? target : null;
}

function isTextTarget(target: EventTarget | null): boolean {
	const element = asElement(target);
	if (!element) return false;
	if (element.isContentEditable) return true;
	const tag = element.tagName;
	return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT";
}

function isOverlayTarget(target: EventTarget | null): boolean {
	const element = asElement(target);
	return !!element?.closest('[role="menu"],[role="dialog"],[role="listbox"],[contenteditable="true"]');
}

/**
 * True when `surface` owns this key event.
 *
 * - Modified events are never transport shortcuts (Ctrl+Shift+I is DevTools,
 *   Ctrl+I is browser italics, Alt+Space is the window menu).
 * - Text/overlay targets keep their native keyboard behaviour.
 * - Key repeat only steps frames; toggles and markers must not flood.
 * - Source owns the keys while the Source panel is selected; Program owns them
 *   otherwise. The two sets are mutually exclusive on purpose.
 */
export function canHandleSurfaceShortcut(
	event: KeyboardEvent,
	surface: ShortcutSurface,
	selectedPanel: string | null,
	allowRepeat = false,
): boolean {
	if (event.defaultPrevented) return false;
	if (event.altKey || event.ctrlKey || event.metaKey) return false;
	if (!allowRepeat && event.repeat) return false;
	if (isTextTarget(event.target) || isOverlayTarget(event.target)) return false;
	return surface === "source" ? selectedPanel === "source" : selectedPanel !== "source";
}
