import { Button } from "@/components/ui/button";
import { ChevronDown } from "lucide-react";
import { useEffect, useState, useMemo } from "react";
import { Label } from "@/components/ui/label";
import useLayoutStore from "../../store/use-layout-store";
import { useIsLargeScreen } from "@/hooks/use-media-query";
import {
  applyPreset,
  groupCaptionItems
} from "../floating-controls/caption-preset-picker";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectActiveClip, selectSelection } from "../../engine/selectors";
import { PresetPicker } from "./preset-picker";
import { resolveCaptionTemplateId, templates } from "../../data/caption-templates";

interface PresetTextProps {
  trackItem: any;
  properties: any;
}

export const PresetCaption = ({ properties, trackItem }: PresetTextProps) => {
  return (
    <div className="flex flex-col gap-2">
      <Label className="font-sans text-[10px] font-semibold">Caption</Label>
      <PresetCaptionContent trackItem={trackItem} />
    </div>
  );
};

const PresetCaptionContent = ({
  trackItem
}: {
  trackItem: any;
}) => {
  const { setFloatingControl } = useLayoutStore();
  const [captionItemIds, setCaptionItemIds] = useState<string[]>([]);
  const [captionsData, setCaptionsData] = useState<any[]>([]);
  const activeClip = useEngineSelector(selectActiveClip);
  const selection = useEngineSelector(selectSelection);
  const allClips = useEngineSelector((p: any) => p.clips || {});
  const isLargeScreen = useIsLargeScreen();

  useEffect(() => {
    // Use all selected caption clips if multiple are selected
    const selectedCaptions = selection
      .map((id: string) => allClips[id])
      .filter((c: any) => c?.type === "caption");

    if (selectedCaptions.length > 1) {
      // Multiple captions selected - group by sourceUrl and apply to all
      const trackItemsMap = selectedCaptions.reduce((acc: any, c: any) => {
        acc[c.id] = c;
        return acc;
      }, {});
      const groupedCaptions = groupCaptionItems(trackItemsMap);
      const sourceUrl = trackItem?.metadata?.sourceUrl;

      if (!sourceUrl) {
        setCaptionItemIds(selectedCaptions.map((c: any) => c.id));
        setCaptionsData(selectedCaptions);
        return;
      }

      const currentGroupItems = groupedCaptions[sourceUrl];
      if (currentGroupItems && currentGroupItems.length > 0) {
        setCaptionItemIds(currentGroupItems.map((item: any) => item.id));
        setCaptionsData(currentGroupItems);
      } else {
        setCaptionItemIds(selectedCaptions.map((c: any) => c.id));
        setCaptionsData(selectedCaptions);
      }
      return;
    }

    // Single clip or no selection - use ALL caption clips to find the full group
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
    setCaptionItemIds((currentGroupItems ?? []).map((item: any) => item.id));
    setCaptionsData(currentGroupItems ?? []);
  }, [activeClip, selection, allClips, trackItem]);

  const handlePresetClick = (
    preset: any,
    captionItemIds: string[],
    captionsData: any[]
  ) => {
    applyPreset(preset, captionItemIds, captionsData);
  };

  // The trigger used to say "None" forever, even after a template was applied.
  // Read the persisted marker instead of guessing from the style.
  const appliedTemplateId = trackItem?.details?.appliedTemplateId as
    | string
    | undefined;
  const appliedTemplateName = appliedTemplateId
    ? (templates.find((t) => t.id === resolveCaptionTemplateId(appliedTemplateId))?.name ?? appliedTemplateId)
    : "None";

  return (
    <div className="flex gap-2 py-0 flex-col lg:flex-row">
      <div className="flex flex-1 items-center text-sm text-muted-foreground">
        Preset
      </div>
      {isLargeScreen ? (
        <div className="relative w-32">
          <Button
            className="flex h-8 w-full items-center justify-between text-sm"
            variant="secondary"
            onClick={() => setFloatingControl("caption-preset-picker")}
          >
            <div className="w-full text-left">
              <p className="truncate">{appliedTemplateName}</p>
            </div>
            <ChevronDown className="text-muted-foreground" size={14} />
          </Button>
        </div>
      ) : (
        <PresetPicker
          captionItemIds={captionItemIds}
          captionsData={captionsData}
          onPresetClick={handlePresetClick}
        />
      )}
    </div>
  );
};
