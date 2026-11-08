import React, { useRef, useEffect } from "react";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";
import { Tabs, TabsList, TabsTrigger, TabsContent } from "@/components/ui/tabs";
import { usePanelVisibility } from "../panel-visibility-context";
import { useEngineSelector, useEngineDispatch } from "../engine/engine-provider";
import { selectSelection, selectFps, selectRotoscopePanelOpen } from "../engine/selectors";
import { engineStore } from "../engine/engine-core";
import { setShowVideoScopes, setRotoscopePanelOpen } from "../engine/commands";
import { readNativePlayheadMs } from "../player/native-playhead-anchor";
import { useAudioMeterFeed } from "../player/lib/use-audio-meter-feed";
import { audioDataManager } from "../player/lib/audio-data";
import { getRMS, toDecibel } from "../player/items/audio-bars/audio-utils";
import { usePanelSelection } from "./editor-context";
import { GeniePanel } from "./genie-panel";
import { ResizablePanelWrapper } from "./resizable-panel-wrapper";
import SourceControlPanel from "../panels/source-control-panel";
import ProjectPanel from "../panels/project-panel";
import EffectControlsPanel from "../panels/effect-controls-panel";
import TextPropertiesPanel from "../panels/text-properties-panel";
import SubtitlePanel from "../panels/subtitle-panel";
import { ScreenRecordingPanel } from "../recordly/ui/screen-recording-panel";
import TransitionPanel from "../panels/transition-panel";
import Timeline from "../timeline";
import AnalysisDrawer from "../panels/components/analysis-drawer";
import EditingToolbar from "../editing-toolbar";
import VideoScopesPanel from "../panels/video-scopes-panel";
import RotoscopePanel from "../panels/rotoscope/rotoscope-panel";

export const LeftSidebar = () => {
	const { panelVisibility } = usePanelVisibility();
	if (!panelVisibility.sourceMonitor && !panelVisibility.projectPanel) return null;
	return (
		<div className="w-full flex flex-none h-[calc(100vh-60px)]">
			<ResizablePanelGroup direction="vertical" className="w-full min-h-0" onLayout={() => window.dispatchEvent(new Event("editor-panel-layout"))}>
				{panelVisibility.sourceMonitor && (
					<ResizablePanel id="sourceMonitor" order={1} defaultSize={59} minSize={5} className="min-h-0">
						<GeniePanel panel="sourceMonitor" className="h-full min-h-0">
							<ResizablePanelWrapper id="source" rounded>
								<SourceControlPanel />
							</ResizablePanelWrapper>
						</GeniePanel>
					</ResizablePanel>
				)}
				{panelVisibility.sourceMonitor && panelVisibility.projectPanel && <ResizableHandle className="h-2" />}
				{panelVisibility.projectPanel && (
					<ResizablePanel id="projectPanel" order={2} defaultSize={41} minSize={5} className="min-h-0">
						<GeniePanel panel="projectPanel" className="h-full min-h-0">
							<ResizablePanelWrapper id="project" rounded>
								<ProjectPanel />
							</ResizablePanelWrapper>
						</GeniePanel>
					</ResizablePanel>
				)}
			</ResizablePanelGroup>
		</div>
	);
};

export function EffectControlsEmptyState() {
	return (
		<div className="flex h-full min-h-0 w-full flex-col items-center justify-center px-6 text-center">
			<svg width="34" height="34" viewBox="0 0 48 48" fill="none" aria-hidden="true" className="shrink-0 text-primary">
				<line x1="8" y1="12" x2="25.5" y2="12" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
				<line x1="34.5" y1="12" x2="40" y2="12" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
				<circle cx="30" cy="12" r="4" stroke="currentColor" strokeWidth="2" />
				<line x1="8" y1="24" x2="12.5" y2="24" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
				<line x1="21.5" y1="24" x2="40" y2="24" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
				<circle cx="17" cy="24" r="4" stroke="currentColor" strokeWidth="2" />
				<line x1="8" y1="36" x2="28.5" y2="36" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
				<line x1="37.5" y1="36" x2="40" y2="36" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
				<circle cx="33" cy="36" r="4" stroke="currentColor" strokeWidth="2" />
			</svg>
			<h3 className="mt-5 text-[17px] font-semibold leading-[1.2] tracking-[-0.01em] text-foreground">
				Effect Controls Panel
			</h3>
			<p className="mt-2 max-w-[300px] text-[13px] leading-[1.5] text-muted-foreground">
				Here you can edit or control the effects.
			</p>
		</div>
	);
}

export const RightSidebar = () => {
	const { selectedPanel, setSelectedPanel } = usePanelSelection();
	const selection = useEngineSelector(selectSelection);
	const hasClipSelected = selection.length > 0;
	const { panelVisibility } = usePanelVisibility();

	if (!panelVisibility.effectControls) return null;

	return (
		<GeniePanel panel="effectControls">
			<div className="studio-panel flex flex-col h-[calc(100vh-60px)] w-full min-w-0 overflow-hidden rounded-2xl">
				<div className="flex flex-col h-full min-h-0 relative">
					{selectedPanel === "effects" && (
						<div className="absolute inset-0 pointer-events-none ring-1 ring-[rgba(197,174,255,0.45)] ring-inset z-50 rounded-2xl" />
					)}
					<Tabs defaultValue="effects" className="flex flex-col h-full" onClick={(e) => e.stopPropagation()}>
						<TabsList className="studio-tabbar flex-none h-9 px-2 border-b rounded-none overflow-x-auto whitespace-nowrap w-full justify-evenly [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
							<TabsTrigger value="effects" className="text-[11px] h-full px-4 rounded-none gap-1.5 font-medium flex-none" onClick={() => setSelectedPanel("effects")}>
								Effect Controls
							</TabsTrigger>
							<TabsTrigger value="text" className="text-[11px] h-full px-4 rounded-none gap-1.5 font-medium flex-none" onClick={() => setSelectedPanel("text")}>
								Text
							</TabsTrigger>
							<TabsTrigger value="subtitle" className="text-[11px] h-full px-4 rounded-none gap-1.5 font-medium flex-none" onClick={() => setSelectedPanel("subtitle")}>
								Subtitle
							</TabsTrigger>
							<TabsTrigger value="recording" className="text-[11px] h-full px-4 rounded-none gap-1.5 font-medium flex-none" onClick={() => setSelectedPanel("recording")}>
								Screen Recording
							</TabsTrigger>
							<TabsTrigger value="audio" className="text-[11px] h-full px-4 rounded-none gap-1.5 font-medium flex-none">
								Audio
							</TabsTrigger>
						</TabsList>
						<TabsContent value="effects" className="flex-1 overflow-hidden mt-0">
							{hasClipSelected ? <EffectControlsPanel /> : <EffectControlsEmptyState />}
						</TabsContent>
						<TabsContent value="text" className="flex-1 overflow-hidden mt-0">
							<TextPropertiesPanel />
						</TabsContent>
						<TabsContent value="subtitle" className="flex-1 overflow-hidden mt-0">
							<SubtitlePanel />
						</TabsContent>
						<TabsContent value="recording" className="flex-1 overflow-hidden mt-0">
							<ScreenRecordingPanel />
						</TabsContent>
						<TabsContent value="audio" className="flex-1 overflow-hidden mt-0">
							<AnalysisDrawer />
						</TabsContent>
					</Tabs>
				</div>
			</div>
		</GeniePanel>
	);
};

export const SidePanel = () => (
	<div className="studio-panel flex flex-col w-full h-full min-h-0 overflow-hidden">
		<TransitionPanel />
	</div>
);

export const TimelineContainer = () => (
	<div className="w-full h-full flex">
		<EditingToolbar className="flex-none" />
		<div className="flex-1 min-h-0 border-r border-border/40">
			<Timeline />
		</div>
	</div>
);

export const VideoScopesPanelWrapper = () => {
	const dispatch = useEngineDispatch();
	const { panelVisibility } = usePanelVisibility();
	const engineShow = useEngineSelector((s: any) => s.ui?.showVideoScopes ?? false);
	const shouldShow = panelVisibility.videoScopes;
	useEffect(() => {
		if (shouldShow !== engineShow) {
			dispatch(setShowVideoScopes(shouldShow));
		}
	}, [shouldShow, engineShow, dispatch]);
	if (!shouldShow) return null;
	return (
		<GeniePanel panel="videoScopes">
			<VideoScopesPanel />
		</GeniePanel>
	);
};

export const RotoscopePanelWrapper = () => {
	const dispatch = useEngineDispatch();
	const { panelVisibility } = usePanelVisibility();
	const engineOpen = useEngineSelector(selectRotoscopePanelOpen);
	const shouldShow = panelVisibility.rotoscopePanel;
	useEffect(() => {
		if (shouldShow !== engineOpen) {
			dispatch(setRotoscopePanelOpen(shouldShow));
		}
	}, [shouldShow, engineOpen, dispatch]);
	if (!shouldShow) return null;
	return (
		<GeniePanel panel="rotoscopePanel">
			<RotoscopePanel />
		</GeniePanel>
	);
};

export function VerticalTimelineMeter() {
	useAudioMeterFeed();
	const fps = useEngineSelector(selectFps);
	const isPlaying = useEngineSelector((s) => s.ui?.isPlaying ?? false);
	const fillRef = useRef<HTMLDivElement>(null);
	const peakLineRef = useRef<HTMLDivElement>(null);
	const dbTextRef = useRef<HTMLDivElement>(null);
	const levelPeakRef = useRef(0);
	const peakTimerRef = useRef(0);
	const rafRef = useRef<number | null>(null);

	const isPlayingRef = useRef(isPlaying);
	isPlayingRef.current = isPlaying;
	const fpsRef = useRef(fps);
	fpsRef.current = fps;

	useEffect(() => {
		const tick = () => {
			rafRef.current = requestAnimationFrame(tick);
			if (!isPlayingRef.current) return;
			const fpsNow = fpsRef.current || 30;
			const playheadMs = readNativePlayheadMs() ?? engineStore.getState().ui?.playheadTime ?? 0;
			const currentFrame = Math.floor((playheadMs / 1000) * fpsNow);
			const fft = audioDataManager.getAudioDataForFrame(currentFrame);
			const rms = getRMS(fft);
			const db = rms > 0 ? toDecibel(rms) : -Infinity;
			const normalized = Math.max(0, Math.min(1, (db - -60) / (0 - -60)));
			if (fillRef.current) fillRef.current.style.height = `${normalized * 100}%`;
			if (dbTextRef.current) dbTextRef.current.textContent = rms > 0 ? db.toFixed(1) : "-∞";
			if (normalized >= levelPeakRef.current) {
				levelPeakRef.current = normalized;
				peakTimerRef.current = 0;
				if (peakLineRef.current) peakLineRef.current.style.bottom = `${normalized * 100}%`;
			} else {
				peakTimerRef.current++;
				if (peakTimerRef.current > 30 * (fpsNow / 30)) {
					levelPeakRef.current = normalized;
					peakTimerRef.current = 0;
					if (peakLineRef.current) peakLineRef.current.style.bottom = `${normalized * 100}%`;
				}
			}
		};
		rafRef.current = requestAnimationFrame(tick);
		return () => {
			if (rafRef.current) cancelAnimationFrame(rafRef.current);
		};
	}, []);

	return (
		<div className="flex flex-col items-center bg-[#0B0B0E] border-l border-[rgba(255,255,255,0.06)] w-8 shrink-0 select-none py-1" style={{ minHeight: 0 }}>
			<div ref={dbTextRef} className="text-[7px] font-mono text-muted-foreground tabular-nums leading-none mb-1">-∞</div>
			<div className="relative w-1.5 flex-1 rounded-full overflow-hidden bg-white/10 min-h-[40px]">
				<div
					ref={fillRef}
					className="absolute bottom-0 left-0 right-0 transition-[height] duration-[50ms] ease-linear"
					style={{
						height: "0%",
						background: "linear-gradient(to top, #22c55e 0%, #22c55e 50%, #eab308 75%, #ef4444 100%)",
					}}
				/>
				<div ref={peakLineRef} className="absolute left-0 right-0 h-[2px] bg-white/70" style={{ bottom: "0%" }} />
			</div>
			<div className="text-[6px] text-muted-foreground/30 mt-1">dB</div>
		</div>
	);
}
