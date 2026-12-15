import React, { createContext, useContext, useState, type ReactNode } from "react";
import { useShortcut } from "../hooks/use-shortcuts";

export interface FullscreenCtx {
	fullscreenPanel: string | null;
	setFullscreenPanel: (p: string | null) => void;
}

export const FullscreenContext = createContext<FullscreenCtx>({
	fullscreenPanel: null,
	setFullscreenPanel: () => {},
});

export const useFullscreen = () => useContext(FullscreenContext);

export interface PanelSelectionCtx {
	selectedPanel: string | null;
	setSelectedPanel: (p: string | null) => void;
}

export const PanelSelectionContext = createContext<PanelSelectionCtx>({
	selectedPanel: null,
	setSelectedPanel: () => {},
});

export const usePanelSelection = () => useContext(PanelSelectionContext);

export function FullscreenProvider({ children }: { children: ReactNode }) {
	const [fullscreenPanel, setFullscreenPanel] = useState<string | null>(null);
	const [selectedPanel, setSelectedPanel] = useState<string | null>(null);

	useShortcut("Escape", () => setFullscreenPanel(null), {
		description: "Exit fullscreen panel",
	});

	return (
		<FullscreenContext.Provider value={{ fullscreenPanel, setFullscreenPanel }}>
			<PanelSelectionContext.Provider
				value={{ selectedPanel, setSelectedPanel }}
			>
				{children}
			</PanelSelectionContext.Provider>
		</FullscreenContext.Provider>
	);
}

export const FLOATING_PANEL_IDS: ReadonlySet<string> = new Set([
	"audiometers",
	"sidepanel",
	"timeline",
	"scene",
	"project",
]);

export function getPanelExpansionLayer(): HTMLElement | null {
	if (typeof document === "undefined") return null;
	let el = document.getElementById("panel-expansion-layer") as HTMLElement | null;
	if (el) return el;
	el = document.createElement("div");
	el.id = "panel-expansion-layer";
	document.body.appendChild(el);
	return el;
}

export type SidePanelPhase = "idle" | "expanding" | "expanded" | "collapsing";
