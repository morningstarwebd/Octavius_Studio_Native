/**
 * caption-preset-picker.tsx — TXT-004 rewrite.
 *
 * This floating picker previously rendered `STYLE_CAPTION_PRESETS = []`:
 * an empty array, so users saw only the "None" tile even though 31 real
 * caption templates existed in data/caption-templates.ts (the same source
 * the Subtitle tab's preset gallery uses). It now renders that single
 * template source directly and applies presets through the canonical
 * `applyCaptionTemplate` path (buildTemplateDetailsPatch → facade), so
 * the floating picker, the gallery and the exported result can no longer
 * diverge. The legacy ICaptionsControlProps/applyPreset surface (and the
 * shared PresetPicker grid that filtered the empty array) is deleted.
 *
 * `groupCaptionItems` is retained: animation-caption and caption-words
 * group a caption track by shared sourceUrl through it.
 */
import { ScrollArea } from "@/components/ui/scroll-area";
import { XIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import useClickOutside from "../../hooks/useClickOutside";
import useLayoutStore from "../../store/use-layout-store";
import { useEngineSelector } from "../../engine/engine-provider";
import { templates } from "../../data/caption-templates";
import type { CaptionTemplate } from "../../data/caption-template-types";
import { applyCaptionTemplate } from "../../data/caption-template-apply";
import type { ITrackItem, ITrackItemsMap } from "../../types";
import { groupBy } from "lodash";

export const groupCaptionItems = (trackItemsMap: ITrackItemsMap) => {
	const captionTrackItems = Object.values(trackItemsMap).filter(
		({ type }: ITrackItem) => type === "caption",
	);
	return groupBy(captionTrackItems, "metadata.sourceUrl");
};

/** Best-effort tile preview from the template's own fields. */
function templateTileStyle(template: CaptionTemplate): React.CSSProperties {
	const glow = template.effects?.glow;
	const shadow = template.effects?.shadow;
	const stroke = template.effects?.stroke;
	const shadows: string[] = [];
	if (glow) {
		const l = glow.layers?.[0];
		shadows.push(
			`0 0 ${l ? (l.blur ?? l.radius ?? 18) : glow.radius}px ${l?.color ?? glow.color}`,
		);
	}
	if (shadow) {
		const l = shadow.layers?.[0];
		shadows.push(
			l
				? `${l.x}px ${l.y}px ${l.blur ?? 0}px ${l.color}`
				: `${shadow.x}px ${shadow.y}px ${shadow.blur ?? 0}px ${shadow.color}`,
		);
	}
	const strokeLayer = stroke?.layers?.[0];
	const bg = template.colors.background;
	return {
		fontFamily: template.typography.fontFamily,
		fontWeight: template.typography.fontWeight ?? 700,
		color: template.colors.text ?? "#ffffff",
		backgroundColor: bg && bg !== "transparent" ? bg : undefined,
		textTransform: template.typography.textTransform ?? "none",
		letterSpacing:
			template.typography.letterSpacing !== undefined
				? `${template.typography.letterSpacing}px`
				: undefined,
		textShadow: shadows.length > 0 ? shadows.join(", ") : undefined,
		WebkitTextStroke: stroke
			? `${Math.max(1, strokeLayer?.width ?? stroke.width)}px ${strokeLayer?.color ?? stroke.color}`
			: undefined,
		paintOrder: "stroke fill",
	};
}

/**
 * Template grid shared by the floating picker (large screens) and the
 * horizontal-bar PresetCaption control (small screens). Applies the
 * chosen template to every id in `captionItemIds` — callers own target
 * resolution and pass `scopeLabel` to state the scope honestly.
 */
export function CaptionTemplatePicker({
	captionItemIds,
	scopeLabel,
}: {
	captionItemIds: string[];
	scopeLabel?: string | null;
}) {
	const [fontsLoaded, setFontsLoaded] = useState(false);

	useEffect(() => {
		const families = [...new Set(templates.map((t) => t.typography.fontFamily))];
		Promise.allSettled(
			families.map((f) => document.fonts.load(`400 24px "${f}"`)),
		).then(() => setFontsLoaded(true));
	}, []);

	return (
		<div className="flex flex-col">
			{scopeLabel && (
				<div className="px-3 py-1 text-[9px] text-amber-200/80">
					{scopeLabel}
				</div>
			)}
			<ScrollArea className="h-[400px] w-full">
				<div className="grid gap-2 p-2">
					{templates.map((template) => (
						<button
							key={template.id}
							type="button"
							onClick={() => applyCaptionTemplate(template, captionItemIds)}
							className="flex h-[52px] cursor-pointer flex-col items-stretch justify-between rounded-md border border-white/[0.06] bg-white/[0.03] transition-colors p-2 text-left hover:border-white/[0.12] hover:bg-white/[0.05]"
						>
							<span className="text-[9px] text-muted-foreground truncate">
								{template.name}
							</span>
							<span className="flex min-h-0 flex-1 items-center justify-center overflow-hidden">
								<span
									style={templateTileStyle(template)}
									className="max-w-full truncate px-2 py-0.5 text-[13px] leading-none"
								>
									The quick brown fox
								</span>
							</span>
						</button>
					))}
					{!fontsLoaded && (
						<span className="text-[9px] text-muted-foreground">Loading fonts…</span>
					)}
				</div>
			</ScrollArea>
		</div>
	);
}

export default function CaptionPresetPicker({
	trackItem,
}: {
	trackItem: ITrackItem & any;
}) {
	const allClips = useEngineSelector((p: any) => p.clips || {});
	const [captionItemIds, setCaptionItemIds] = useState<string[]>([]);
	const { setFloatingControl } = useLayoutStore();
	const floatingRef = useRef<HTMLDivElement>(null);
	useClickOutside(floatingRef as React.RefObject<HTMLElement>, () =>
		setFloatingControl(""),
	);
	useEffect(() => {
		// Use ALL caption clips to build the group
		const allCaptionMap: Record<string, any> = {};
		for (const [id, clip] of Object.entries(allClips)) {
			if ((clip as any)?.type === "caption") {
				allCaptionMap[id] = clip;
			}
		}
		const groupedCaptions = groupCaptionItems(allCaptionMap);
		const sourceUrl = trackItem?.metadata?.sourceUrl;

		if (!sourceUrl) {
			setCaptionItemIds([trackItem?.id].filter(Boolean));
			return;
		}

		const currentGroupItems = groupedCaptions[sourceUrl];
		setCaptionItemIds((currentGroupItems ?? []).map((item) => item.id));
	}, [allClips, trackItem]);

	return (
		<div
			ref={floatingRef}
			className="absolute left-full top-2 z-200 ml-2 w-56 bg-card p-0 border"
		>
			<div className="handle flex cursor-grab items-center justify-between px-4 py-3">
				<p className="text-sm font-bold">Presets</p>
				<div className="h-4 w-4" onClick={() => setFloatingControl("")}>
					<XIcon className="h-3 w-3 cursor-pointer font-extrabold text-muted-foreground" />
				</div>
			</div>

			<CaptionTemplatePicker
				captionItemIds={captionItemIds}
				scopeLabel={
					captionItemIds.length > 1
						? `Applies to all ${captionItemIds.length} captions from this source.`
						: null
				}
			/>
		</div>
	);
}
