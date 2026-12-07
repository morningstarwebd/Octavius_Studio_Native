import { ScrollArea } from "@/components/ui/scroll-area";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { dispatch } from "../../utils/events";
import { ADD_ITEMS, EDIT_OBJECT, LAYER_DELETE } from "../../store/use-store";
import { CircleOff, XIcon } from "lucide-react";
import useLayoutStore from "../../store/use-layout-store";
import { useEffect, useRef, useState, useMemo } from "react";
import useClickOutside from "../../hooks/useClickOutside";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectActiveClip, selectCanvasSize } from "../../engine/selectors";
import { updateDetails } from "../../engine/commands";
import { dispatchEditorCommands } from "../../bridge/dispatch-facade";
import { planPresetApplication } from "./caption-preset-plan";
import useStore from "../../store/use-store";
import { groupBy } from "lodash";
import { loadFonts } from "../../utils/fonts";
import { transformCaptions } from "../common/caption-words";
import { generateId } from "../../store/use-store";

import { PresetPicker } from "../common/preset-picker";
import type { ITrackItem, ITrackItemsMap } from "../../types";
interface IBoxShadow {
	color: string;
	x: number;
	y: number;
	blur: number;
}
export interface ICaptionsControlProps {
	type?: "word" | "lines";
	appearedColor: string;
	activeColor: string;
	activeFillColor: string;
	color: string;
	isKeywordColor?: string;
	backgroundColor: string;
	borderColor: string;
	borderWidth: number;
	boxShadow?: IBoxShadow;
	animation?: string;
	fontFamily?: string;
	fontUrl?: string;
	textTransform?: string;
	previewUrlDynamic?: string;
	previewUrlStatic?: string;
	textAlign?: string;
	preservedColorKeyWord?: boolean;
}

export const NONE_PRESET: ICaptionsControlProps = {
	appearedColor: "#000000",
	activeColor: "#000000",
	activeFillColor: "transparent",
	color: "#000000",
	backgroundColor: "transparent",
	borderColor: "transparent",
	borderWidth: 0,
	boxShadow: { color: "#000000", x: 15, y: 15, blur: 60 },
};
export const STYLE_CAPTION_PRESETS: ICaptionsControlProps[] = [];

export const getTextShadow = (boxShadow?: IBoxShadow): string | undefined => {
	if (!boxShadow) return undefined;
	return `${boxShadow.x / 8}px ${boxShadow.y / 8}px ${boxShadow.blur / 8}px ${
		boxShadow.color
	}`;
};
export const applyPreset = async (
	presetInput: any,
	captionItemIds: string[],
	captionsDataInput: any[],
) => {
	// Never mutate the preset object: STYLE_CAPTION_PRESETS entries are shared
	// module constants, so writing defaults into them leaked state between
	// clicks and across pickers.
	const preset = { ...presetInput };
	const captionsData = captionsDataInput ?? [];
	if (preset.boxShadow === undefined) {
		preset.boxShadow = { color: "transparent", x: 0, y: 0, blur: 0 };
	}
	if (preset.animation === undefined) {
		preset.animation = "";
	}
	if (preset.fontFamily === undefined) {
		preset.fontFamily = "Bangers-Regular";
	}
	if (preset.fontUrl === undefined) {
		preset.fontUrl =
			"https://fonts.gstatic.com/s/bangers/v13/FeVQS0BTqb0h60ACL5la2bxii28.ttf";
	}
	if (preset.textTransform === undefined) {
		preset.textTransform = "none";
	}
	if (preset.textAlign === undefined) {
		preset.textAlign = "center";
	}
	if (preset.isKeywordColor === undefined) {
		preset.isKeywordColor = "transparent";
	}

	if (preset.preservedColorKeyWord === undefined) {
		preset.preservedColorKeyWord = false;
	}

	let newData = transformCaptions(
		captionsData,
		preset.type === "word" ? "singleWord" : "time",
	);

	if (preset.fontUrl) {
		await loadFonts([
			{
				family: preset.fontFamily,
				url: preset.fontUrl,
			},
		]);
	}

	const { previewUrlDynamic, previewUrlStatic, type, ...sanitizedPreset } =
		preset;

	// Canonical mapping (mirrors text-preset-picker.tsx applyPreset): legacy
	// background/border/boxShadow fields become the box* model + effects
	// layers that the panel controls and the export pipeline actually read.
	// Spreading the raw legacy shape meant presets never updated the panels
	// and exported differently from Preview.
	const sp = sanitizedPreset as Record<string, any>;
	const bg = sp.backgroundColor;
	if (bg !== undefined) {
		const hasBg = !!bg && bg !== "transparent";
		sp.boxBackgroundEnabled = hasBg;
		sp.boxColor = hasBg ? bg : "transparent";
		sp.boxOpacity = 1;
		sp.boxStyle = "solid";
		const radius = typeof sp.borderRadius === "number" ? sp.borderRadius : 8;
		sp.boxRadiusLinked = true;
		sp.boxRadius = radius;
		sp.boxRadiusTL = radius;
		sp.boxRadiusTR = radius;
		sp.boxRadiusBL = radius;
		sp.boxRadiusBR = radius;
	}
	const bw = sp.borderWidth;
	if (typeof bw === "number") {
		sp.effects = {
			...(sp.effects ?? {}),
			stroke:
				bw > 0
					? {
							enabled: true,
							layers: [
								{
									color: sp.borderColor ?? "#000000",
									width: bw,
									opacity: 1,
								},
							],
						}
					: { enabled: false, layers: [] },
		};
	}
	if (sp.boxShadow !== undefined) {
		const bs = sp.boxShadow;
		const hasGlyphShadow =
			!!bs && bs.color !== "transparent" && (bs.x !== 0 || bs.y !== 0 || (bs.blur ?? 0) > 0);
		sp.effects = {
			...(sp.effects ?? {}),
			shadow: hasGlyphShadow
				? {
						enabled: true,
						layers: [
							{
								x: bs.x / 8,
								y: bs.y / 8,
								blur: (bs.blur ?? 0) / 8,
								color: bs.color,
								opacity: 1,
							},
						],
					}
				: { enabled: false, layers: [] },
		};
	}
	sp.backgroundColor = "transparent";
	sp.borderWidth = 0;
	sp.borderColor = "transparent";
	sp.boxShadow = undefined;

	const plan = planPresetApplication(
		captionsData,
		newData ?? [],
		sanitizedPreset as Record<string, any>,
	);
	if (plan.kind === "in-place") {
		void dispatchEditorCommands(
			plan.patches.map((patch) => updateDetails(patch.id, patch.details)),
		);
		return;
	}

	dispatch(LAYER_DELETE, {
		payload: {
			trackItemIds: captionsData.map((item) => item.id),
		},
	});

	dispatch(ADD_ITEMS, {
		payload: {
			trackItems: newData.map((item) => ({
				...item,
				details: {
					...item.details,
					...sanitizedPreset,
				},
			})),
			tracks: [
				{
					id: generateId(),
					items: newData.map((item) => item.id),
					type: "caption",
				},
			],
		},
	});
};

export const groupCaptionItems = (trackItemsMap: ITrackItemsMap) => {
	const captionTrackItems = Object.values(trackItemsMap).filter(
		({ type }: ITrackItem) => type === "caption",
	);
	return groupBy(captionTrackItems, "metadata.sourceUrl");
};
export default function CaptionPresetPicker({
	trackItem,
}: {
	trackItem: ITrackItem & any;
}) {
	const activeClip = useEngineSelector(selectActiveClip);
	const allClips = useEngineSelector((p: any) => p.clips || {});
	const [captionItemIds, setCaptionItemIds] = useState<string[]>([]);
	const [captionsData, setCaptionsData] = useState<any[]>([]);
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
			setCaptionsData([trackItem]);
			return;
		}

		const currentGroupItems = groupedCaptions[sourceUrl];
		setCaptionItemIds((currentGroupItems ?? []).map((item) => item.id));
		setCaptionsData(currentGroupItems ?? []);
	}, [allClips, trackItem]);

	const handlePresetClick = (
		preset: any,
		captionItemIds: string[],
		captionsData: any[],
	) => {
		applyPreset(preset, captionItemIds, captionsData);
	};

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

			<PresetPicker
				captionItemIds={captionItemIds}
				captionsData={captionsData}
				onPresetClick={handlePresetClick}
			/>
		</div>
	);
}
