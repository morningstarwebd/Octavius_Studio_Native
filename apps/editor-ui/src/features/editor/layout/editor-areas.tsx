import React, { useState, useEffect, useRef, type RefObject } from "react";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";
import { usePanelVisibility } from "../panel-visibility-context";
import { GeniePanel } from "./genie-panel";
import { ResizablePanelWrapper } from "./resizable-panel-wrapper";
import CropModal from "../crop-modal/crop-modal";
import Scene from "../scene";
import type { SceneRef } from "../scene/scene.types";
import MediaToolbar from "../media-toolbar";
import EditingToolbar from "../editing-toolbar";
import Timeline from "../timeline";
import { KeyframeEditorStrip } from "../panels/keyframe-editor-strip";
import ProjectPanel from "../panels/project-panel";
import { SourceMonitor } from "../panels/source-monitor/SourceMonitor";
import { SidePanel } from "./sidebar-panels";
import { useMinSizePx } from "./genie-panel";

/**
 * Main workspace area (everything left of the right inspector):
 *   top row    — Source Monitor | Preview (Program Monitor) | Audio Meters | Transition/Keyframes/Curve
 *   bottom row — Project Media | Timeline
 * The Source Monitor sits top-left above Project Media (dual-monitor
 * layout); Transition keeps its slot at the preview's right.
 *
 * Default dimensions (user reference screenshot, all panels visible):
 *   outer (editor.tsx): main 80% | Effect Controls 20%
 *   vertical:           top row 60% | bottom row 40%
 *   top row:            Source 31% | Program 47% | Transitions 22%  (= 100%)
 *   bottom row:         Project Media 29% | Timeline 71%           (= 100%)
 * Panels stay resizable/draggable; these are the load-time defaults.
 */
export const MainWorkspace = ({
	sceneRef,
}: {
	sceneRef: RefObject<SceneRef | null>;
}) => {
	const { panelVisibility } = usePanelVisibility();
	const [keyframeEditorOpen, setKeyframeEditorOpen] = useState(false);
	const projectMinSize = useMinSizePx(300);
	const topGroupRef = useRef<any>(null);
	const bottomGroupRef = useRef<any>(null);
	const syncingRef = useRef(false);
	// Keep the left column continuous: Source Monitor (top row) and Project
	// Media (bottom row) always share one right boundary. Dragging either
	// side's boundary moves both; the other panels keep their proportions.
	const syncLeftBoundary = (fromTop: boolean, sizes: number[]) => {
		if (!panelVisibility.sourceMonitor || !panelVisibility.preview || !panelVisibility.projectPanel || !panelVisibility.timeline) return;
		if (syncingRef.current) return;
		const left = sizes[0];
		if (!Number.isFinite(left) || left <= 0 || left >= 100) return;
		try {
			syncingRef.current = true;
			if (fromTop) {
				const cur = bottomGroupRef.current?.getLayout?.() as number[] | undefined;
				if (!cur || Math.abs((cur[0] ?? -1) - left) > 0.01) {
					bottomGroupRef.current?.setLayout?.([left, 100 - left]);
				}
			} else {
				const top = topGroupRef.current?.getLayout?.() as number[] | undefined;
				if (top && top.length >= 2 && Math.abs((top[0] ?? -1) - left) > 0.01) {
					const rest = top.slice(1);
					const restSum = rest.reduce((a, b) => a + b, 0);
					if (restSum > 0) {
						topGroupRef.current?.setLayout?.([left, ...rest.map((s) => (s * (100 - left)) / restSum)]);
					}
				}
			}
		} finally {
			syncingRef.current = false;
		}
	};

	useEffect(() => {
		const h = (e: CustomEvent) => setKeyframeEditorOpen(!!e.detail);
		window.addEventListener("timeline-keyframe-editor-toggle", h as EventListener);
		return () => window.removeEventListener("timeline-keyframe-editor-toggle", h as EventListener);
	}, []);

	const showTopRow = panelVisibility.preview || panelVisibility.sourceMonitor || panelVisibility.keyframePanel;
	// Reference top row (all visible): Source 31 + Program 47 + Transitions 22.
	const SOURCE_MONITOR_SIZE = 31;
	const TRANSITION_PANEL_SIZE = 22;
	const previewBaseSize = panelVisibility.keyframePanel ? 100 - TRANSITION_PANEL_SIZE : 100;
	const previewDefaultSize = panelVisibility.sourceMonitor
		? Math.max(24, previewBaseSize - SOURCE_MONITOR_SIZE)
		: previewBaseSize;
	const showBottomRow = panelVisibility.projectPanel || panelVisibility.timeline;

	return (
		<div className="flex flex-col bg-background h-full min-w-0 overflow-hidden">
			<ResizablePanelGroup
				direction="vertical"
				className="h-full min-h-0 min-w-0"
				onLayout={() => window.dispatchEvent(new Event("editor-panel-layout"))}
			>
				{showTopRow && (
					<ResizablePanel id="main-top" order={1} defaultSize={showBottomRow ? 60 : 100} minSize={10} className="min-h-0 min-w-0">
						<ResizablePanelGroup
							direction="horizontal"
							className="h-full min-h-0 min-w-0"
							ref={topGroupRef}
							onLayout={(sizes) => { window.dispatchEvent(new Event("editor-panel-layout")); syncLeftBoundary(true, sizes); }}
						>
							{panelVisibility.sourceMonitor && (
								<ResizablePanel
									id="sourceMonitor"
									order={1}
									defaultSize={SOURCE_MONITOR_SIZE}
									minSize={18}
									className="min-h-0 min-w-0"
								>
									<GeniePanel panel="sourceMonitor" className="h-full min-h-0">
										<ResizablePanelWrapper id="source" rounded>
											<div className="flex-1 relative overflow-hidden w-full h-full min-h-0 studio-panel">
												<SourceMonitor />
											</div>
										</ResizablePanelWrapper>
									</GeniePanel>
								</ResizablePanel>
							)}
							{panelVisibility.sourceMonitor && panelVisibility.preview && <ResizableHandle className="w-2" />}
							{panelVisibility.preview && (
								<ResizablePanel
									id="preview"
									order={2}
									defaultSize={previewDefaultSize}
									minSize={20}
									className="min-h-0 min-w-0"
								>
									<GeniePanel panel="preview" className="h-full min-h-0">
										<ResizablePanelWrapper id="scene" rounded>
											<div className="flex-1 relative overflow-hidden w-full h-full min-h-0 studio-panel">
												<div className="absolute left-3 top-2 z-20 text-[11px] font-medium text-foreground/90">
													Program Monitor
												</div>
												<CropModal />
												<Scene ref={sceneRef} />
											</div>
										</ResizablePanelWrapper>
									</GeniePanel>
								</ResizablePanel>
							)}
							{panelVisibility.preview && panelVisibility.keyframePanel && (
								<ResizableHandle className="w-2" />
							)}
							{panelVisibility.keyframePanel && (
								<ResizablePanel
									id="keyframePanel"
									order={4}
									defaultSize={
										panelVisibility.preview ? TRANSITION_PANEL_SIZE : 100
									}
									minSize={10}
									className="min-h-0 min-w-0"
								>
									<GeniePanel panel="keyframePanel" className="h-full min-h-0">
										<ResizablePanelWrapper id="sidepanel" rounded>
											<SidePanel />
										</ResizablePanelWrapper>
									</GeniePanel>
								</ResizablePanel>
							)}
						</ResizablePanelGroup>
					</ResizablePanel>
				)}
				{showTopRow && showBottomRow && <ResizableHandle className="h-2!" />}
				{showBottomRow && (
					<ResizablePanel
						id="main-bottom"
						order={2}
						defaultSize={showTopRow ? 40 : 100}
						minSize={10}
						className="min-h-0 min-w-0"
					>
						<ResizablePanelGroup
							direction="horizontal"
							className="h-full min-h-0 min-w-0"
							ref={bottomGroupRef}
							onLayout={(sizes) => { window.dispatchEvent(new Event("editor-panel-layout")); syncLeftBoundary(false, sizes); }}
						>
							{panelVisibility.projectPanel && (
								<ResizablePanel
									id="projectPanel"
									order={1}
									defaultSize={panelVisibility.timeline ? SOURCE_MONITOR_SIZE : 100}
									minSize={panelVisibility.timeline ? projectMinSize : 0}
									className="min-h-0 min-w-0"
								>
									<GeniePanel panel="projectPanel" className="h-full min-h-0">
										<ResizablePanelWrapper id="project" rounded>
											<ProjectPanel />
										</ResizablePanelWrapper>
									</GeniePanel>
								</ResizablePanel>
							)}
							{panelVisibility.projectPanel && panelVisibility.timeline && <ResizableHandle className="w-2" />}
							{panelVisibility.timeline && (
								<ResizablePanel
									id="timeline"
									order={2}
									defaultSize={panelVisibility.projectPanel ? 100 - SOURCE_MONITOR_SIZE : 100}
									minSize={20}
									className="min-h-0 min-w-0"
								>
									<GeniePanel panel="timeline" className="h-full min-h-0">
										<ResizablePanelWrapper id="timeline" rounded>
											<div className="w-full h-full flex flex-col overflow-hidden min-h-0 studio-panel-muted">
												<div className="flex items-stretch border-b border-[rgba(255,255,255,0.05)] bg-[#101114]">
													<EditingToolbar orientation="horizontal" className="border-r border-[rgba(255,255,255,0.05)]" />
													<div className="flex-1 min-w-0 min-h-0">
														<MediaToolbar embedded />
													</div>
												</div>
												<div className="flex-1 min-h-0 flex overflow-hidden">
													<div className="flex-1 min-h-0 relative overflow-hidden">
														<Timeline />
													</div>
												</div>
												{keyframeEditorOpen && (
													<KeyframeEditorStrip
														onClose={() => window.dispatchEvent(new CustomEvent("timeline-keyframe-editor-toggle", { detail: false }))}
													/>
												)}
											</div>
										</ResizablePanelWrapper>
									</GeniePanel>
								</ResizablePanel>
							)}
						</ResizablePanelGroup>
					</ResizablePanel>
				)}
			</ResizablePanelGroup>
		</div>
	);
};

export const SceneContainer = ({
	sceneRef,
}: {
	sceneRef: RefObject<SceneRef | null>;
}) => (
	<div className="flex flex-col bg-background h-full">
		<div className="flex-1 min-h-0">
			<ResizablePanelGroup direction="vertical" className="h-full">
				<ResizablePanel defaultSize={65} minSize={10}>
					<ResizablePanelWrapper id="scene" rounded>
						<div className="flex-1 relative overflow-hidden w-full h-full">
							<CropModal />
							<Scene ref={sceneRef} />
						</div>
					</ResizablePanelWrapper>
				</ResizablePanel>
				<ResizableHandle />
				<ResizablePanel defaultSize={35} minSize={10}>
					<ResizablePanelWrapper id="media-toolbar" rounded>
						<MediaToolbar />
					</ResizablePanelWrapper>
				</ResizablePanel>
			</ResizablePanelGroup>
		</div>
	</div>
);
