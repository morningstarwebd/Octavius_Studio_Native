"use client";

import { useEffect, useState } from "react";

/**
 * Portals for Radix menus must share the stacking context of the panel that
 * opened them. An expanded monitor uses the browser's native `popover` top
 * layer, which beats every z-index in the document — so a menu portaled to
 * `document.body` is invisible behind it no matter how large its z-index.
 *
 * The panel wrapper registers a dedicated top-layer popover here while it is
 * expanded; dropdown/popover/select content portals into it. For ordinary
 * floating panels the body-level expansion layer is used instead.
 */

export const MENU_TOP_LAYER_ID = "editor-menu-top-layer";

let currentContainer: HTMLElement | null = null;
let currentOwner: symbol | null = null;
let currentPriority = -1;
const subscribers = new Set<() => void>();

/**
 * `priority` 1 belongs to an expanded monitor's top-layer popover, 0 to a
 * normal floating panel. Without ownership tokens, the last effect to run
 * could clear or overwrite the container of the panel that actually owns the
 * keyboard/menus, leaving dropdowns invisible behind the top layer.
 */
export function setMenuPortalContainer(
	element: HTMLElement | null,
	owner: symbol,
	priority: number,
): void {
	if (element === null) {
		if (currentOwner !== owner) return;
		currentOwner = null;
		currentPriority = -1;
	} else {
		if (priority < currentPriority) return;
		currentOwner = owner;
		currentPriority = priority;
	}
	if (element === currentContainer) return;
	currentContainer = element;
	subscribers.forEach((notify) => notify());
}

export function useMenuPortalContainer(): HTMLElement | undefined {
	const [container, setContainer] = useState<HTMLElement | null>(currentContainer);
	useEffect(() => {
		const notify = () => setContainer(currentContainer);
		subscribers.add(notify);
		notify();
		return () => { subscribers.delete(notify); };
	}, []);
	return container ?? undefined;
}
