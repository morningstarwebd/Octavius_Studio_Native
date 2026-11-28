"use client";

/**
 * Screen Recording inspector — a compact, screen-recording-only tool set.
 * Webcam and captions are deliberately absent: this panel edits the camera,
 * cursor and annotations of a screen recording. Generated motion lives in the
 * keyframe system, not here; this panel only points at it.
 */

import { ScrollArea } from "@/components/ui/scroll-area";
import { Switch } from "@/components/ui/switch";
import { cn } from "@/lib/utils";
import { Frame, MotionSectionIcon, MousePointer2, PenLine } from "@/components/shared/premium-lucide";
import React, { useState } from "react";
import { AnnotationSection } from "./annotation-section";
import { AppearanceSection } from "./appearance-section";
import { CameraSection } from "./camera-section";
import { ActionButton, AdvancedProvider } from "./controls";
import { CursorSection } from "./cursor-section";
import type { RecordlyClipBridge } from "./use-recordly-clip";

type SectionId = "scene" | "motion" | "cursor" | "annotations";

const SECTIONS: Array<{
	id: SectionId;
	label: string;
	icon: React.ComponentType<{ className?: string; strokeWidth?: number }>;
}> = [
	{ id: "scene", label: "Scene", icon: Frame },
	{ id: "motion", label: "Motion", icon: MotionSectionIcon },
	{ id: "cursor", label: "Cursor", icon: MousePointer2 },
	{ id: "annotations", label: "Annotations", icon: PenLine },
];

const AdoptionView: React.FC<{ bridge: RecordlyClipBridge }> = ({ bridge }) => (
	<div className="flex flex-col gap-3">
		<p className="text-xs leading-relaxed text-muted-foreground">
			Add recording overlays to this clip for a replayed cursor, framed
			padding and click-driven zoom.
		</p>
		<ActionButton onClick={() => bridge.enable()}>Add recording overlays</ActionButton>
	</div>
);

const EmptyState: React.FC<{ children: React.ReactNode }> = ({ children }) => (
	<div className="flex flex-col items-center justify-center gap-2 py-16 text-center">
		<p className="max-w-[240px] text-xs leading-relaxed text-muted-foreground">{children}</p>
	</div>
);

export const RecordlyInspector: React.FC<{ bridge: RecordlyClipBridge }> = ({ bridge }) => {
	const [active, setActive] = useState<SectionId>("scene");
	const [advanced, setAdvanced] = useState(false);
	const clip = bridge.clip;
	const activeLabel = SECTIONS.find((section) => section.id === active)?.label ?? "Scene";
	const unsupported = clip != null && (clip.type === "audio" || clip.type === "text");
	const keyframed = bridge.data?.camera.keyframesDriven === true;

	const content = () => {
		if (!clip) return <EmptyState>Select a single clip to edit its recording overlays.</EmptyState>;
		if (unsupported) return <EmptyState>{clip.type} clips do not carry recording overlays.</EmptyState>;
		if (!bridge.data) return <AdoptionView bridge={bridge} />;

		switch (active) {
			case "motion":
				return (
					<div className="flex flex-col gap-4">
						{keyframed ? (
							<div className="rounded-lg border border-primary/30 bg-primary/5 px-3 py-2.5 text-xs leading-relaxed text-muted-foreground">
								This recording already has zoom and pan keyframes generated from
								your clicks. Fine-tune them in the Keyframe panel; the zoom
								regions below are only used for new manual zooms.
							</div>
						) : null}
						<CameraSection bridge={bridge} />
					</div>
				);
			case "cursor":
				return <CursorSection bridge={bridge} />;
			case "annotations":
				return <AnnotationSection bridge={bridge} />;
			default:
				return <AppearanceSection bridge={bridge} />;
		}
	};

	return (
		<div className="flex h-full min-h-0">
			<nav
				aria-label="Screen recording tools"
				className="flex w-16 shrink-0 flex-col items-center gap-3 border-r border-border/40 py-2.5"
			>
				{SECTIONS.map((section) => {
					const Icon = section.icon;
					const selected = active === section.id;
					return (
						<button
							key={section.id}
							type="button"
							title={section.label}
							aria-label={section.label}
							aria-pressed={selected}
							onClick={() => setActive(section.id)}
							className={cn(
								"flex size-10 items-center justify-center rounded-lg transition-colors",
								selected
									? "bg-foreground/10 text-foreground"
									: "text-muted-foreground hover:bg-foreground/[0.06] hover:text-foreground",
							)}
						>
							<Icon className="size-5" strokeWidth={1.75} />
						</button>
					);
				})}
			</nav>
			<div className="flex min-w-0 flex-1 flex-col">
				<header className="flex min-h-14 shrink-0 items-center justify-between gap-3 border-b border-border/40 px-5 py-3">
					<span className="truncate text-[14px] font-medium text-foreground">{activeLabel}</span>
					{active === "cursor" && bridge.data ? (
						<div className="flex items-center gap-1.5 text-xs text-muted-foreground">
							Advanced
							<Switch
								checked={advanced}
								onCheckedChange={setAdvanced}
								aria-label="Advanced settings"
								className="scale-75"
							/>
						</div>
					) : null}
				</header>
				<ScrollArea className="min-h-0 flex-1">
					<div className="flex flex-col gap-5 px-5 pt-2 pb-6">
						<AdvancedProvider value={advanced}>{content()}</AdvancedProvider>
					</div>
				</ScrollArea>
			</div>
		</div>
	);
};

export default RecordlyInspector;
