"use client";

/**
 * Shared arbitration for editor transport shortcuts (Program surface).
 *
 * Space / arrows / I / O / M are handled by independent global
 * `window.keydown` listeners (Timeline header, marker store). The Source
 * Monitor surface that used to share these keys was removed, so the Program
 * transport is now the only owner; every listener must still consult this
 * guard so modified/text-target events keep their native behaviour.
 *
 * This is deliberately a pure function: the rules are testable without a DOM
 * and every surface uses the same definition of "this key is mine".
 */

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
 * True when the Program surface owns this key event.
 *
 * - Modified events are never transport shortcuts (Ctrl+Shift+I is DevTools,
 *   Ctrl+I is browser italics, Alt+Space is the window menu).
 * - Text/overlay targets keep their native keyboard behaviour.
 * - Key repeat only steps frames; toggles and markers must not flood.
 */
export function canHandleSurfaceShortcut(
	event: KeyboardEvent,
	allowRepeat = false,
): boolean {
	if (event.defaultPrevented) return false;
	if (event.altKey || event.ctrlKey || event.metaKey) return false;
	if (!allowRepeat && event.repeat) return false;
	if (isTextTarget(event.target) || isOverlayTarget(event.target)) return false;
	return true;
}
