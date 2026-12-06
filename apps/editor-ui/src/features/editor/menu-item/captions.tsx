import { Button } from "@/components/ui/button";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue
} from "@/components/ui/select";
import { useEffect, useState } from "react";
import { generateCaptions } from "../utils/captions";
import { DEFAULT_CAPTION_SCALE } from "../constants/constants";
import { loadFonts } from "../utils/fonts";
import { ITrackItem, ITrackItemsMap } from "../types";
import { millisecondsToHHMMSS } from "../utils/format";
import { useEngineSelector } from "../engine/engine-provider";
import { selectAllClips } from "../engine/selectors";
import { engineStore, createTrack, nanoid, type Clip, type EditorCommand } from "../engine/engine-core";
import { dispatchEditorCommand, dispatchEditorCommands } from "../bridge/dispatch-facade";
import { speedFactorFromDetails } from "../captions/caption-timeline";
import { isNativeShell } from "../bridge/native-event-bridge";
import { addTrack, addClip, setSelection, setPlayhead } from "../engine/commands";
import { selectTracksByGroup } from "../engine/selectors";
import { driveNativeTransport } from "../player/native-transport-driver";
import { driveNativeAudio } from "../player/native-audio-driver";
import { groupBy } from "lodash";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Loader2 } from "lucide-react";

const generateId = () => {
  return Math.random().toString(36).substring(2, 15) + Math.random().toString(36).substring(2, 15);
};

export const Captions = () => {
  const engineClips = useEngineSelector(selectAllClips);
  const trackItemsMap: Record<string, any> = Object.fromEntries(engineClips.map(c => [c.id, c]));
  const [selectMediaItems, setSelectMediaItems] = useState<
    { label: string; value: string }[]
  >([]);
  const [selectedMedia, setSelectedMedia] = useState<string | undefined>();
  const [captionTrackItemsMap, setCaptionTrackItemsMap] = useState<
    Record<string, ITrackItem[]>
  >({});
  const [mediaTrackItems, setMediaTrackItems] = useState<ITrackItem[]>([]);
  const [isGenerating, setIsGenerating] = useState(false);
  const [generationError, setGenerationError] = useState<string | null>(null);

  useEffect(() => {
    const mediaTrackItems = fetchMediaTrackItems(trackItemsMap);
    setMediaTrackItems(mediaTrackItems);

    const selectMediaOptions = createSelectMediaOptions(mediaTrackItems);
    setSelectMediaItems(selectMediaOptions);

    const groupedCaptions = groupCaptionItems(trackItemsMap);

    for (const key of Object.keys(groupedCaptions)) {
      const captions = groupedCaptions[key];
      const orderedCaptionByDisplayFrom = captions.sort(
        (a, b) => a.display.from - b.display.from
      );
      console.log({ orderedCaptionByDisplayFrom });
      groupedCaptions[key] = orderedCaptionByDisplayFrom as ITrackItem[];
    }
    setCaptionTrackItemsMap(groupedCaptions);
  }, [trackItemsMap]);

  const handleSelectChange = (value: string) => {
    setSelectedMedia(value);
  };

  const createCaptions = async (selectedMedia: string) => {
    setIsGenerating(true);
    setGenerationError(null);
    try {
      const trackItem = mediaTrackItems.find(
        (m) => m.details.src === selectedMedia
      );

      if (!trackItem) {
        throw new Error("Track item not found");
      }

      const { url } = await transcribeMedia(selectedMedia, "ES");
      const jsonData = await fetchJsonFromUrl(url);
      const fontInfo = {
        fontFamily: "theboldfont",
        fontUrl: "https://cdn.designcombo.dev/fonts/the-bold-font.ttf",
        fontSize: 64
      };
      const options = {
        containerWidth: 800,
        linesPerCaption: 1,
        parentId: trackItem.id,
        displayFrom: trackItem.display.from,
        // CP-4: place through the parent clip's trim/speed, not just its
        // timeline position.
        sourceTrimFromMs: trackItem.trim?.from ?? 0,
        ...(trackItem.trim && trackItem.trim.to > trackItem.trim.from
          ? { sourceTrimToMs: trackItem.trim.to }
          : {}),
        sourceSpeedFactor: speedFactorFromDetails(
          (trackItem.details ?? {}) as Record<string, unknown>
        ),
        reverse: (trackItem.details as Record<string, unknown> | undefined)?.reverse === true,
      };

      await loadFonts([{ family: fontInfo.fontFamily, url: fontInfo.fontUrl }]);
      const captions = generateCaptions(
        { ...jsonData, sourceUrl: selectedMedia },
        fontInfo,
        options
      );
      if (captions.length === 0) {
        throw new Error("No captions could be built from the transcription.");
      }

      const playheadTime = engineStore.getState().ui?.playheadTime ?? 0;
      const state = engineStore.getState();
      const subtitleTracks = selectTracksByGroup("subtitle")(state);
      
      let track = subtitleTracks[0];
      const createCmds: EditorCommand[] = [];
      if (!track) {
        track = createTrack("caption", { name: "S1", order: 0 });
        createCmds.push(addTrack(track));
      }
      
      const clipIds: string[] = [];
      for (const captionItem of captions as any[]) {
        const id = captionItem.id || nanoid();
        const displayFrom = typeof captionItem.display?.from === "number" ? captionItem.display.from : playheadTime;
        const displayTo = typeof captionItem.display?.to === "number" ? captionItem.display.to : displayFrom + 2000;
        
        const clip: Clip = {
          id,
          type: "caption",
          trackId: track.id,
          name: captionItem.name || "Caption",
          display: { from: displayFrom, to: displayTo },
          trim: { from: 0, to: displayTo - displayFrom },
          transform: { x: 0, y: 0, scaleX: DEFAULT_CAPTION_SCALE, scaleY: DEFAULT_CAPTION_SCALE, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
          details: captionItem.details || {},
          appliedEffects: [],
          effectIds: [],
          keyframeIds: [],
          metadata: captionItem.metadata,
        };
        createCmds.push(addClip(clip, track.id));
        clipIds.push(id);
      }
      
      // One generated-subtitles gesture, one ordered native batch: the Rust
      // reducer declines an ADD_CLIP whose lane does not exist yet, and a
      // direct engineStore write never reached Rust at all — the native
      // preview rendered no captions while the timeline showed them.
      // CP-2: a declined batch in the shell is a visible failure, not silence.
      const applied = await dispatchEditorCommands(createCmds);
      if (applied !== true && isNativeShell()) {
        throw new Error("We couldn't finish your captions. Please try again.");
      }
      await dispatchEditorCommand(setSelection(clipIds));
    } catch (error) {
      console.error("Error generating captions:", error instanceof Error ? error.message : String(error));
      setGenerationError(error instanceof Error ? error.message : String(error));
    } finally {
      setIsGenerating(false);
    }
  };

  return (
    <div className="flex flex-1 flex-col gap-4 p-4">
      {generationError && (
        <div
          role="alert"
          className="rounded-lg border border-red-500/40 bg-red-500/10 px-3 py-2 text-xs text-red-200"
        >
          {generationError}
        </div>
      )}
      {mediaTrackItems.length === 0 ? (
        <EmptyMediaTrackItems />
      ) : (
        <MediaSection
          selectMediaItems={selectMediaItems}
          selectedMedia={selectedMedia}
          onSelectChange={handleSelectChange}
          captionTrackItemsMap={captionTrackItemsMap}
          createCaptions={createCaptions}
          isGenerating={isGenerating}
        />
      )}
    </div>
  );
};

const MediaSection = ({
  selectMediaItems,
  selectedMedia,
  onSelectChange,
  captionTrackItemsMap,
  createCaptions,
  isGenerating
}: {
  selectMediaItems: { label: string; value: string }[];
  selectedMedia: string | undefined;
  onSelectChange: (value: string) => void;
  captionTrackItemsMap: Record<string, ITrackItem[]>;
  createCaptions: (selectedMedia: string) => void;
  isGenerating: boolean;
}) => (
  <div className="flex h-[calc(100%-4.5rem)] flex-col gap-4 px-4">
    <Select value={selectedMedia} onValueChange={onSelectChange}>
      <SelectTrigger className="w-full">
        <SelectValue placeholder="Select media" />
      </SelectTrigger>
      <SelectContent className="z-[200]">
        {selectMediaItems.map((item) => (
          <SelectItem value={item.value} key={item.value}>
            {item.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>

    {selectedMedia ? (
      captionTrackItemsMap[selectedMedia] ? (
        <div className="h-[calc(100vh-29rem)]">
          <ScrollArea className="h-full">
            <MediaWithCaptions
              captionTrackItems={captionTrackItemsMap[selectedMedia]}
            />
          </ScrollArea>
        </div>
      ) : (
        <MediaWithNoCaptions
          createCaptions={() => createCaptions(selectedMedia)}
          isGenerating={isGenerating}
        />
      )
    ) : (
      <MediaNoSelected />
    )}
  </div>
);

const MediaNoSelected = () => (
  <div className="text-center text-sm text-muted-foreground">
    Select video or audio and generate captions automatically.
  </div>
);

const EmptyMediaTrackItems = () => (
  <div className="text-center text-sm text-muted-foreground">
    Add video or audio and generate captions automatically.
  </div>
);

const MediaWithNoCaptions = ({
  createCaptions,
  isGenerating
}: {
  createCaptions: () => void;
  isGenerating: boolean;
}) => (
  <div className="flex flex-col gap-2 px-4">
    <div className="text-center text-sm text-muted-foreground">
      Recognize speech in the selected video/audio and generate captions
      automatically.
    </div>
    <Button
      onClick={createCaptions}
      variant="default"
      className="w-full"
      disabled={isGenerating}
    >
      {isGenerating ? (
        <>
          <Loader2 className="mr-2 h-4 w-4 animate-spin" />
          Generating...
        </>
      ) : (
        "Generate"
      )}
    </Button>
  </div>
);

const MediaWithCaptions = ({
  captionTrackItems
}: {
  captionTrackItems: ITrackItem[];
}) => {
  // Phase 4: caption highlight follows the engine playhead (the native clock's
  // mirror) — the Remotion PlayerRef is gone.
  const playheadMs = useEngineSelector((state) => state.ui?.playheadTime ?? 0, {
    skipPlayhead: false,
  });

  return (
    <div className="flex flex-col gap-2">
      {captionTrackItems.map((item) => (
        <CaptionItem
          isActive={playheadMs >= item.display.from && playheadMs <= item.display.to}
          key={item.id}
          item={item}
        />
      ))}
    </div>
  );
};
const CaptionItem = ({
  item,
  isActive
}: {
  item: ITrackItem;
  isActive?: boolean;
}) => {
  const { display, details } = item;

  const handleSeek = (timeMs: number) => {
    engineStore.dispatch(setPlayhead(timeMs));
    void driveNativeTransport({ type: "seek", timeMs });
    driveNativeAudio({ type: "seek", timeMs });
  };
  return (
    <div
      className={`flex flex-col gap-2 rounded-lg p-2 hover:cursor-pointer hover:bg-slate-900 ${
        isActive
          ? "bg-captions-background text-captions-text"
          : "text-muted-foreground"
      }`}
      onClick={() => handleSeek(display.from)}
    >
      <div className="flex flex-col gap-1">
        <div className="text-xs">
          {millisecondsToHHMMSS(display.from)} -{" "}
          {millisecondsToHHMMSS(display.to)}
        </div>
        <div className="text-sm">{details.text as string}</div>
      </div>
    </div>
  );
};
// Helper functions
const fetchMediaTrackItems = (trackItemsMap: ITrackItemsMap) => {
  return Object.values(trackItemsMap).filter(
    ({ type }: ITrackItem) => type === "audio" || type === "video"
  );
};

const createSelectMediaOptions = (mediaTrackItems: ITrackItem[]) => {
  return mediaTrackItems.map(({ name, details }) => ({
    label: name ?? "",
    value: (details.src as string) ?? ""
  }));
};

const groupCaptionItems = (trackItemsMap: ITrackItemsMap) => {
  const captionTrackItems = Object.values(trackItemsMap).filter(
    ({ type }: ITrackItem) => type === "caption"
  );
  return groupBy(captionTrackItems, "metadata.sourceUrl");
};

async function transcribeMedia(
  _mediaUrl: string,
  _targetLanguage: string
): Promise<{ url: string }> {
  // The Python/FastAPI caption backend is retired. This legacy panel is no
  // longer routed; generation must go through the native engine from the
  // timeline header. Kept as an explicit typed error, never a network call.
  throw new Error(
    "The legacy Python caption backend is retired. Use Generate Captions on the timeline."
  );
}

async function fetchJsonFromUrl(url: string) {
  try {
    const response = await fetch(url);

    if (!response.ok) {
      throw new Error(`Error fetching JSON: ${response.statusText}`);
    }

    const data = await response.json();
    return data;
  } catch (error) {
    console.error("Failed to fetch JSON data:", error instanceof Error ? error.message : String(error));
    throw error; // Optionally rethrow to handle it in the caller
  }
}
