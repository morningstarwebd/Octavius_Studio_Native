"use client";

/**
 * Screen Recording inspector, laid out like the reference editor panel: a
 * narrow icon rail, a title header with one Advanced switch, and the active
 * category's controls underneath. It reuses the existing section components and
 * the clip bridge — it owns only which category is visible.
 */

import { ScrollArea } from "@/components/ui/scroll-area";
import { Switch } from "@/components/ui/switch";
import { cn } from "@/lib/utils";
import {
	Camera,
	Captions,
	Frame,
	MousePointer2,
	Settings2,
} from "lucide-react";
import React, { useState } from "react";
import { hasActiveRecordlyContent } from "../normalize";
import { AnnotationSection } from "./annotation-section";
import { AppearanceSection } from "./appearance-section";
import { CameraSection } from "./camera-section";
import { CaptionSection } from "./caption-section";
import { ActionButton, AdvancedProvider } from "./controls";
import { CursorSection } from "./cursor-section";
import { PresetSection } from "./preset-section";
import { RegionSection } from "./region-section";
import type { RecordlyClipBridge } from "./use-recordly-clip";
import { WebcamSection } from "./webcam-section";

type SectionId = "scene" | "cursor" | "webcam" | "captions" | "settings";

const SECTIONS: Array<{
	id: SectionId;
	label: string;
	icon: React.ComponentType<{ className?: string; strokeWidth?: number }>;
}> = [
	{ id: "scene", label: "Scene", icon: Frame },
	{ id: "cursor", label: "Cursor", icon: MousePointer2 },
	{ id: "webcam", label: "Webcam", icon: Camera },
	{ id: "captions", label: "Captions", icon: Captions },
	{ id: "settings", label: "Settings", icon: Settings2 },
];

const ADVANCED_SECTIONS: ReadonlySet<SectionId> = new Set(["scene", "cursor"]);

const AdoptionView: React.FC<{ bridge: RecordlyClipBridge }> = ({ bridge }) => (
	<div className="flex flex-col gap-3">
		<p className="text-xs leading-relaxed text-muted-foreground">
			Add recording overlays to this clip to get automatic zooms on clicks, a
			replayed cursor, framed padding and captions that stay in sync with the
			timeline.
		</p>
		<ActionButton onClick={() => bridge.enable()}>
			Add recording overlays
		</ActionButton>
	</div>
);

const EmptyState: React.FC<{ children: React.ReactNode }> = ({ children }) => (
	<div className="flex flex-col items-center justify-center gap-2 py-16 text-center">
		<p className="max-w-[240px] text-xs leading-relaxed text-muted-foreground">
			{children}
		</p>
	</div>
);

export const RecordlyInspector: React.FC<{ bridge: RecordlyClipBridge }> = ({
	bridge,
}) => {
	const [active, setActive] = useState<SectionId>("scene");
	const [advancedBySection, setAdvancedBySection] = useState<
		Record<string, boolean>
	>({});
	const advanced = advancedBySection[active] ?? false;
	const activeLabel =
		SECTIONS.find((section) => section.id === active)?.label ?? "Scene";
	const clip = bridge.clip;
	const unsupported =
		clip != null && (clip.type === "audio" || clip.type === "text");
	const telemetryCount = bridge.data?.cursor.telemetry.length ?? 0;
	const showTelemetryNote =
		bridge.data != null &&
		!hasActiveRecordlyContent(bridge.data) &&
		telemetryCount === 0;

	const content = () => {
		if (!clip) {
			return (
				<EmptyState>
					Select a single clip to edit its recording overlays.
				</EmptyState>
			);
		}
		if (unsupported) {
			return (
				<EmptyState>
					{clip.type} clips do not carry recording overlays.
				</EmptyState>
			);
		}
		if (!bridge.data) return <AdoptionView bridge={bridge} />;

		switch (active) {
			case "cursor":
				return <CursorSection bridge={bridge} />;
			case "webcam":
				return <WebcamSection bridge={bridge} />;
			case "captions":
				return <CaptionSection bridge={bridge} />;
			case "settings":
				return (
					<>
						<PresetSection bridge={bridge} />
						<RegionSection bridge={bridge} />
					</>
				);
			default:
				return (
					<>
						<AppearanceSection bridge={bridge} />
						<CameraSection bridge={bridge} />
						<AnnotationSection bridge={bridge} />
					</>
				);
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
					<span className="truncate text-[14px] font-medium text-foreground">
						{activeLabel}
					</span>
					{ADVANCED_SECTIONS.has(active) && bridge.data ? (
						<div className="flex items-center gap-1.5 text-xs text-muted-foreground">
							Advanced
							<Switch
								checked={advanced}
								onCheckedChange={(value) =>
									setAdvancedBySection((current) => ({
										...current,
										[active]: value,
									}))
								}
								aria-label="Advanced settings"
								className="scale-75"
							/>
						</div>
					) : null}
				</header>
				<ScrollArea className="min-h-0 flex-1">
					<div className="flex flex-col gap-5 px-5 pt-2 pb-6">
						{showTelemetryNote ? (
							<p className="text-xs leading-relaxed text-muted-foreground">
								This clip has no pointer telemetry, so zooms and the cursor have
								nothing to follow. Add regions by hand, or re-import a recording
								that captured the pointer.
							</p>
						) : null}
						<AdvancedProvider value={advanced}>{content()}</AdvancedProvider>
					</div>
				</ScrollArea>
			</div>
		</div>
	);
};

export default RecordlyInspector;
