import React, { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { cn } from "@/lib/utils";
import { useFullscreen, usePanelSelection, FLOATING_PANEL_IDS, getPanelExpansionLayer } from "./editor-context";
import { usePanelFullscreenAnimation } from "./use-panel-fullscreen-animation";
import { computeExpandedRect } from "../panels/panel-expand-animation";
import { usePanelVisibility, type PanelVisibility } from "../panel-visibility-context";
import { SimpleMenu } from "../menu-adoption/panel-menu";

export interface ResizablePanelWrapperProps {
	id: string;
	children: ReactNode;
	className?: string;
	rounded?: boolean;
}

export function ResizablePanelWrapper({
	id,
	children,
	className,
	rounded,
}: ResizablePanelWrapperProps) {
	const { fullscreenPanel, setFullscreenPanel } = useFullscreen();
	const { setSelectedPanel } = usePanelSelection();
	const { setPanelVisible } = usePanelVisibility();
	const [panelMenu, setPanelMenu] = useState<{ x: number; y: number } | null>(null);
	const panelKey: keyof PanelVisibility | null = ({
		source: "sourceMonitor", project: "projectPanel", scene: "preview",
		sidepanel: "effectControls", timeline: "timeline", aiChat: "aiChat",
	} as Record<string, keyof PanelVisibility>)[id] ?? null;
	const {
		isFullscreen,
		isAnyFullscreen,
		isSelected,
		isFloating,
		isMonitor,
		phase,
		contentHidden,
		scrimVisible,
		wrapperRef,
		placeholderRef,
		flightOriginRef,
		compactRectRef,
		handleClick,
		toggle,
	} = usePanelFullscreenAnimation(id);

	const monitorLayerRef = useRef<HTMLDivElement>(null);
	const isMonitorExpanded = isMonitor && isFullscreen;
	useLayoutEffect(() => {
		const layer = monitorLayerRef.current;
		if (!isMonitorExpanded || !layer?.showPopover) return;
		layer.showPopover();
		return () => {
			if (layer.matches(":popover-open")) layer.hidePopover();
		};
	}, [isMonitorExpanded]);

	if (isAnyFullscreen && !isFullscreen && !FLOATING_PANEL_IDS.has(fullscreenPanel!)) return null;

	const isFloatingActive = isFloating && phase !== "idle";
	const floatingInline: React.CSSProperties | undefined = (() => {
		if (!isFloating) return undefined;
		if (phase === "expanding") {
			const r = flightOriginRef.current ?? compactRectRef.current;
			if (r) return { left: r.left, top: r.top, width: r.width, height: r.height } as React.CSSProperties;
			return undefined;
		}
		if (phase === "expanded" || phase === "collapsing") {
			const r = computeExpandedRect(id);
			return { left: r.left, top: r.top, width: r.width, height: r.height } as React.CSSProperties;
		}
		return undefined;
	})();

	const radiusCls = rounded && phase === "idle" && !isFullscreen ? "rounded-lg" : isFloatingActive ? "rounded-lg" : "";
	const fullscreenCls = isFloatingActive
		? "fixed z-[9999] bg-[#18181D] border border-white/10 shadow-[0_0_0_1px_rgba(255,255,255,0.03),0_24px_64px_rgba(0,0,0,0.55),0_12px_28px_rgba(0,0,0,0.35),inset_0_1px_0_rgba(255,255,255,0.04)] overflow-hidden"
		: isMonitorExpanded
			? "z-[9999] w-full max-w-[800px] max-h-[700px] rounded-lg border border-white/10 shadow-2xl"
			: isFullscreen
			? "fixed inset-0 z-[9999] bg-card"
			: "";
	const showChrome = isFloating && !isMonitor ? (phase === "expanded" || phase === "expanding") : isFullscreen;
	const scrimMounted = isFloatingActive;

	const shell = (
		<>
			{scrimMounted && (
				<div
					aria-hidden="true"
					className="fixed inset-0 z-[9998] bg-black/40 backdrop-blur-[6px] transition-[background-color,backdrop-filter] duration-[480ms] ease-[cubic-bezier(0.16,1,0.3,1)]"
					style={{ opacity: scrimVisible ? 1 : 0 }}
					onClick={() => {
						if (phase === "expanded") setFullscreenPanel(null);
					}}
					onDoubleClick={(e) => e.stopPropagation()}
				/>
			)}
			<div
				ref={wrapperRef}
				data-expand-flight={isFloatingActive ? "active" : undefined}
				className={cn(
					"relative group h-full min-h-0 overflow-hidden",
					fullscreenCls,
					"studio-panel",
					radiusCls,
					className,
					contentHidden && isFloatingActive && "panel-content-hidden"
				)}
				style={phase === "expanding" || phase === "expanded" ? floatingInline : undefined}
				onDoubleClick={toggle}
				onClick={handleClick}
				onContextMenu={(e) => { e.preventDefault(); setPanelMenu({ x: e.clientX, y: e.clientY }); }}
			>
				{isFloating && !isMonitor && id !== "sidepanel" ? (
					<div className="panel-expand-group h-full w-full min-h-0 flex flex-col" style={{ ["--peg-delay" as string]: "0ms" }}>
						{children}
					</div>
				) : (
					children
				)}
				{isSelected && (
					<div
						className={cn(
							"absolute inset-0 pointer-events-none ring-1 ring-[rgba(167,139,250,0.4)] ring-inset z-50 transition-opacity duration-300 ease-[cubic-bezier(0.16,1,0.3,1)]",
							radiusCls,
							isFloating && (phase === "expanding" || phase === "expanded") ? "opacity-0" : "opacity-100"
						)}
					/>
				)}
				{showChrome && (
					<div className="absolute top-2 right-2 z-[10000]">
						<button
							onClick={(e) => {
								e.stopPropagation();
								setFullscreenPanel(null);
							}}
							onDoubleClick={(e) => e.stopPropagation()}
							aria-label="Close expanded panel"
							className="bg-[rgba(0,0,0,0.5)] hover:bg-[rgba(167,139,250,0.4)] text-white p-1 rounded-md border border-[rgba(255,255,255,0.1)] transition-colors"
						>
							<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
								<path d="M18 6L6 18M6 6l12 12" />
							</svg>
						</button>
					</div>
				)}
			</div>
			{panelMenu && (
				<SimpleMenu
					x={panelMenu.x}
					y={panelMenu.y}
					onClose={() => setPanelMenu(null)}
					items={[
						{ label: "Focus panel", onClick: () => setSelectedPanel(id) },
						{ label: isFullscreen ? "Restore panel" : "Maximize panel", onClick: toggle },
						{ label: panelKey ? "Hide panel" : "No visibility control", disabled: !panelKey, onClick: () => { if (panelKey) setPanelVisible(panelKey, false); } },
					]}
				/>
			)}
		</>
	);

	if (isMonitor) {
		// Top-layer placement keeps the same canvas/video mounted. The monitor
		// also resizes once, without running backdrop filters over moving video.
		return (
			<div
				ref={monitorLayerRef}
				popover={isMonitorExpanded ? "manual" : undefined}
				className={isMonitorExpanded
					? "fixed inset-0 z-[9998] m-0 grid h-full max-h-none w-full max-w-none place-items-center overflow-hidden border-0 bg-transparent px-7 pb-12 pt-[60px]"
					: "h-full min-h-0"}
			>
				{isMonitorExpanded && (
					<div aria-hidden="true" className="absolute inset-0 bg-black/40" onClick={() => setFullscreenPanel(null)} />
				)}
				{shell}
			</div>
		);
	}

	return (
		<>
			{isFloatingActive && (
				<div ref={placeholderRef} aria-hidden="true" className={cn("h-full min-h-0 w-full min-w-0 studio-panel", rounded ? "rounded-lg" : "")} />
			)}
			{isFloating && isFloatingActive ? (getPanelExpansionLayer() ? createPortal(shell, getPanelExpansionLayer()!) : shell) : shell}
		</>
	);
}

export default ResizablePanelWrapper;
