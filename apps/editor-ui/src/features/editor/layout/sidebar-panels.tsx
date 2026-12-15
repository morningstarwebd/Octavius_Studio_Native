import React, { useEffect } from "react";
import { Tabs, TabsList, TabsTrigger, TabsContent } from "@/components/ui/tabs";
import { usePanelVisibility } from "../panel-visibility-context";
import { useEngineSelector, useEngineDispatch } from "../engine/engine-provider";
import { selectSelection, selectRotoscopePanelOpen } from "../engine/selectors";
import { setShowVideoScopes, setRotoscopePanelOpen } from "../engine/commands";
import { usePanelSelection } from "./editor-context";
import { GeniePanel } from "./genie-panel";
import EffectControlsPanel from "../panels/effect-controls-panel";
import TextPropertiesPanel from "../panels/text-properties-panel";
import SubtitlePanel from "../panels/subtitle-panel";
import TransitionPanel from "../panels/transition-panel";
import Timeline from "../timeline";
import EditingToolbar from "../editing-toolbar";
import VideoScopesPanel from "../panels/video-scopes-panel";
import RotoscopePanel from "../panels/rotoscope/rotoscope-panel";


export function EffectControlsEmptyState() {
	return (
		<div className="flex h-full min-h-0 w-full flex-col items-center justify-center px-6 text-center">
			<svg width="28" height="28" viewBox="0 0 48 48" fill="none" aria-hidden="true" className="shrink-0 text-muted-foreground" strokeWidth="1.5">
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
			<h3 className="mt-4 text-[13px] font-semibold leading-[1.3] text-foreground">
				No clip selected
			</h3>
			<p className="mt-1.5 max-w-[240px] text-[11px] leading-[1.5] text-muted-foreground">
				Select a clip in the timeline to edit its properties and effects.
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
			<div className="studio-panel flex flex-col h-[calc(100vh-60px)] w-full min-w-0 overflow-hidden rounded-lg">
				<div className="flex flex-col h-full min-h-0 relative">
					{selectedPanel === "effects" && (
						<div className="absolute inset-0 pointer-events-none ring-1 ring-[rgba(139,120,214,0.4)] ring-inset z-50 rounded-lg" />
					)}
					<Tabs defaultValue="effects" className="flex flex-col h-full" onClick={(e) => e.stopPropagation()}>
						<TabsList className="studio-tabbar flex-none h-9 px-1 border-b rounded-none w-full flex overflow-x-auto no-scrollbar justify-start">
							<TabsTrigger value="effects" className="text-[10px] h-full px-2 rounded-none font-medium shrink-0 whitespace-nowrap" title="Effect Controls" onClick={() => setSelectedPanel("effects")}>
								Effect Controls
							</TabsTrigger>
							<TabsTrigger value="text" className="text-[10px] h-full px-2 rounded-none font-medium shrink-0 whitespace-nowrap" title="Text" onClick={() => setSelectedPanel("text")}>
								Text
							</TabsTrigger>
							<TabsTrigger value="subtitle" className="text-[10px] h-full px-2 rounded-none font-medium shrink-0 whitespace-nowrap" title="Subtitle" onClick={() => setSelectedPanel("subtitle")}>
								Subtitle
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
		<div className="flex-1 min-h-0">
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

