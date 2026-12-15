"use client";

import React, { useMemo } from "react";
import { Clock } from "lucide-react";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
	useEngineSelector,
	useEngineActiveId,
} from "../engine/engine-provider";
import { selectActiveClip, selectSelection } from "../engine/selectors";
import SubtitleEditPanel from "./subtitle-edit-panel";
import {
	resolveCaptionTargets,
	captionScopeLabel,
} from "./utils/caption-targets";
import PresetGalleryPanel from "./preset-gallery-panel";
import AnimationGalleryPanel from "./animation-gallery-panel";

const SubtitlePanel: React.FC = () => {
	const clip = useEngineSelector(selectActiveClip);
	const clipId = useEngineActiveId();
	const selection = useEngineSelector(selectSelection);
	const allClips = useEngineSelector((p: any) => p.clips || {});

	// TXT-001: explicit selection, else the single active caption, else no
	// target. Never fall back to every caption in the project.
	const captionClipIds = useMemo(
		() =>
			resolveCaptionTargets({
				selection,
				activeClipId: clipId,
				isCaption: (id) => allClips[id]?.type === "caption",
			}).clipIds,
		[selection, clipId, allClips],
	);
	const scopeLabel = captionScopeLabel(captionClipIds);

	if (captionClipIds.length === 0) {
		return (
			<div className="flex flex-col items-center justify-center h-full text-muted-foreground text-[9px] gap-1 px-2 text-center">
				<Clock className="w-4 h-4 opacity-40" />
				<p>Select a caption clip to edit subtitles</p>
			</div>
		);
	}

	const firstClipId = captionClipIds[0];
	const firstClip = allClips[firstClipId] as any;
	const clipDetails = firstClip?.details || {};

	return (
		<div className="flex flex-col h-full min-h-0 overflow-hidden">
			<Tabs defaultValue="edit" className="flex flex-col h-full">
				<TabsList className="studio-tabbar flex-none px-3 justify-start gap-0 h-auto border-b border-[rgba(255,255,255,0.05)] rounded-none bg-transparent shrink-0">
					<TabsTrigger
						value="edit"
						className="text-[11px] h-9 px-4 rounded-none font-medium"
					>
						Edit
					</TabsTrigger>
					<TabsTrigger
						value="animations"
						className="text-[11px] h-9 px-4 rounded-none font-medium"
					>
						Animations
					</TabsTrigger>
					<TabsTrigger
						value="presets"
						className="text-[11px] h-9 px-4 rounded-none font-medium"
					>
						Presets
					</TabsTrigger>
				</TabsList>
				<TabsContent value="edit" className="flex-1 overflow-hidden mt-0">
					<div
						className="flex flex-col h-full overflow-hidden"
						style={{
							color: "#d2c4b3",
							fontSize: "10px",
							gap: "0px",
							letterSpacing: "0",
							lineHeight: "12px",
							padding: "0px 0px",
						}}
					>
						{/* Header */}
						<div className="flex items-center justify-between px-3 py-1.5 border-b border-[rgba(255,255,255,0.04)] shrink-0">
							<span
								className="text-[10px] font-medium truncate max-w-[80px]"
								title={
									captionClipIds.length > 1
										? `${captionClipIds.length} captions`
										: (clip?.name ?? "Subtitle")
								}
							>
								{captionClipIds.length > 1
									? `${captionClipIds.length} captions`
									: (clip?.name ?? "Subtitle")}
							</span>
							<span className="text-[8px] text-muted-foreground shrink-0">
								SUBTITLE
							</span>
						</div>
						{scopeLabel && (
							<div className="px-3 py-1 border-b border-[rgba(255,255,255,0.04)] text-[8px] text-amber-200/80 shrink-0">
								{scopeLabel} — displayed values are from the first selected caption.
							</div>
						)}

					{/* Edit Panel */}
					<div className="flex-1 min-h-0 overflow-hidden flex flex-col">
						<SubtitleEditPanel clipIds={captionClipIds} details={clipDetails} />
					</div>
					</div>
				</TabsContent>
				<TabsContent value="animations" className="flex-1 overflow-hidden mt-0">
					<AnimationGalleryPanel />
				</TabsContent>
				<TabsContent value="presets" className="flex-1 overflow-hidden mt-0">
					<PresetGalleryPanel />
				</TabsContent>
			</Tabs>
		</div>
	);
};

export default SubtitlePanel;
