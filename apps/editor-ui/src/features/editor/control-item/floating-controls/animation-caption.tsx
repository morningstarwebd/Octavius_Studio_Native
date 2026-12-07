import { ScrollArea } from "@/components/ui/scroll-area";
import { dispatch } from "../../utils/events";
import { EDIT_OBJECT } from "../../store/use-store";
import { X } from "lucide-react";
import React, { useEffect, useRef, useState } from "react";
import { Animation, presets } from "../../player/animated";
import useLayoutStore from "../../store/use-layout-store";
import useClickOutside from "../../hooks/useClickOutside";
import { PresetName } from "../../player/animated/presets";
import { groupCaptionItems } from "./caption-preset-picker";
import { dispatchEditorCommands } from "../../bridge/dispatch-facade";
import { useEngineDispatch } from "../../engine/engine-provider";
import { updateDetails, updateTransform } from "../../engine/commands";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectCanvasSize, selectClipsMap } from "../../engine/selectors";
import useStore from "../../store/use-store";

const AnimationCaption = () => {
  const { setFloatingControl, trackItem } = useLayoutStore();
  const allClips = useEngineSelector(selectClipsMap);
  // Group over EVERY caption clip, not only the active one: the previous map
  // held just the active clip, so the active-animation check could never see
  // its siblings and always reported "not active".
  const captionItemsMap = React.useMemo(() => {
    const map: Record<string, any> = {};
    for (const [id, clip] of Object.entries(allClips ?? {})) {
      if ((clip as any)?.type === "caption") map[id] = clip;
    }
    return map;
  }, [allClips]);
  const [captionItemIds, setCaptionItemIds] = useState<string[]>([]);

  useEffect(() => {
    const groupedCaptions = groupCaptionItems(captionItemsMap);

    const currentGroupItems = groupedCaptions[trackItem?.metadata?.sourceUrl];
    // A caption whose sourceUrl has no group yet must leave an empty list,
    // never `undefined` (the animation check below calls `.some`).
    setCaptionItemIds((currentGroupItems ?? []).map((item) => item.id));
  }, [captionItemsMap, trackItem]);

  const isAnimationActive = (presetName: PresetName, type: "in" | "out") => {
    return captionItemIds.some((id) => {
      const item = captionItemsMap[id];
      // Animations are persisted under `details.animations`, not on the clip
      // root: reading the root made every preset look inactive.
      return item?.details?.animations?.[type]?.name === presetName;
    });
  };

  const applyAnimation = (presetName: PresetName, type: "in" | "out") => {
    if (!trackItem?.id) {
      console.warn("No active ID to apply the animation to.");
      return;
    }
    const presetAnimation = presets[presetName];

    const composition: Animation[] = [
      {
        ...presetAnimation,
        durationInFrames: 3
      }
    ];

    // Each clip carries the animation under `details`; send the group as one
    // ordered native batch so Rust and the optimistic UI stay in sync.
    // `animations` is merged per clip: the details bag is shallow-merged, so
    // writing `{ [type]: … }` alone erased the other direction (in vs out).
    void dispatchEditorCommands(captionItemIds.map((id) => {
      const existing =
        (captionItemsMap[id]?.details?.animations as Record<string, unknown>) ?? {};
      return updateDetails(id, {
        animations: { ...existing, [type]: { name: presetName, composition } },
      });
    }));
  };

  const createPresetButtons = (
    filter: (key: string) => boolean,
    type: "in" | "out"
  ) =>
    Object.keys(presets)
      .filter(filter)
      .map((presetKey) => {
        const preset = presets[presetKey as "scaleIn"];
        const isActive = isAnimationActive(presetKey as PresetName, type);
        // Plain object: this runs inside `.map`, so a hook here violates the
        // rules of hooks (the render crashed once the list length changed).
        const style = {
          backgroundImage: `url(${preset.previewUrl})`,
          backgroundSize: "cover",
          width: "50px",
          height: "50px",
          borderRadius: "8px",
          border: isActive ? "2px solid #3b82f6" : "2px solid transparent"
        };
        if (
          preset.property?.toLowerCase().includes("text") ||
          preset.property?.toLowerCase().includes("shake")
        )
          return;

        return (
          <div
            key={presetKey}
            className="flex cursor-pointer flex-col items-center justify-center gap-2 text-center text-xs text-muted-foreground"
            onClick={() => applyAnimation(presetKey as PresetName, type)}
          >
            <div style={style} draggable={false} />
            <div>{preset.name}</div>
          </div>
        );
      });

  const presetInButtons = createPresetButtons(
    (key) => key.includes("In"),
    "in"
  );
  const floatingRef = useRef<HTMLDivElement>(null);

  useClickOutside(floatingRef as React.RefObject<HTMLElement>, () =>
    setFloatingControl("")
  );
  return (
    <div
      className="absolute left-full top-2 z-200 ml-2 w-56 bg-card p-0 border"
      ref={floatingRef}
    >
      <div className="flex h-full flex-col gap-2 p-4">
        <div className="handle flex cursor-grab justify-between">
          <p>Animations</p>
          <div className="h-4 w-4" onClick={() => setFloatingControl("")}>
            <X className="h-3 w-3 cursor-pointer font-extrabold text-muted-foreground" />
          </div>
        </div>
        <div className="h-full overflow-hidden">
          <ScrollArea className="h-full">
            <div className="grid grid-cols-3 gap-2 py-4">{presetInButtons}</div>
          </ScrollArea>
        </div>
      </div>
    </div>
  );
};

export default AnimationCaption;
