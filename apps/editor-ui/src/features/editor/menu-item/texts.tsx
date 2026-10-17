/**
 * menu-item/texts.tsx — ENGINE-FIRST
 *
 * Text/shape inserts go directly to the engine via ADD_TRACK + ADD_CLIP.
 * No event-bus dispatch. No legacy store writes.
 */

import { Button, buttonVariants } from "@/components/ui/button";
import { useIsDraggingOverTimeline } from "../hooks/is-dragging-over-timeline";
import Draggable from "@/components/shared/draggable";
import { TEXT_ADD_PAYLOAD } from "../constants/payload";
import { cn } from "@/lib/utils";
import { nanoid } from "nanoid";
import { engineStore, createTrack, type Clip, type Track } from "../engine/engine-core";
import { addTrack, addClip, selectClip, setPlayhead, insertTrackBelow } from "../engine/commands";
import { dispatchEditorCommand } from "../bridge/dispatch-facade";
import { selectTracksByGroup, selectCanvasSize, selectActiveRotoscopeSubject, selectSendTextBehindRotoscopeSubject, selectRotoscopeSourceTrack, selectTrackAboveRotoscopeSubject } from "../engine/selectors";

function insertClipToEngine(
  clipPartial: Pick<Clip, "type" | "name" | "display" | "trim" | "details"> & Partial<Clip>
): void {
  const state = engineStore.getState();
  const clipType = clipPartial.type as Clip["type"];

  const trackGroup = (clipType === "audio") ? "audio" : (clipType === "text" || clipType === "caption") ? "text" : "video";

  // Resolve the target track. For text clips, honor the
  // "Send behind rotoscoped subject" toggle: when the toggle is on
  // AND a rotoscope subject exists on the timeline, insert the new
  // text clip on a fresh track placed between the source video and
  // the rotoscope subject, so the text appears behind the character
  // in the rendered output.
  let track: Track | null = null;
  if (clipType === "text") {
    const subject = selectActiveRotoscopeSubject(state);
    const behindOn = selectSendTextBehindRotoscopeSubject(state);
    if (subject && behindOn) {
      const sourceTrack = selectRotoscopeSourceTrack(state);
      const upperText = selectTrackAboveRotoscopeSubject(state);
      if (sourceTrack) {
        // We want the new text track to sit between source video and
        // the rotoscope subject. The cleanest way: insert a fresh
        // track directly above the source.
        engineStore.dispatch({
          type: "INSERT_TRACK_ABOVE",
          payload: { sourceTrackId: sourceTrack.id },
        });
        void dispatchEditorCommand({ type: "INSERT_TRACK_ABOVE", payload: { sourceTrackId: sourceTrack.id } } as any);
        const after = engineStore.getState();
        const ordered = (after.sequences[after.rootSequenceId]?.trackIds ?? []).map((id) => after.tracks[id]).filter(Boolean) as Track[];
        const srcIdx = ordered.findIndex((t) => t.id === sourceTrack.id);
        if (srcIdx > 0) {
          const candidate = ordered[srcIdx - 1];
          if (candidate && candidate.id !== upperText?.id) {
            track = candidate;
          }
        }
      }
    }
  }
  if (!track) {
    const textTracks = selectTracksByGroup(trackGroup)(state);
    track = textTracks[0] ?? null;
    if (!track) {
      track = createTrack(clipType === "audio" ? "audio" : clipType === "text" ? "text" : "video", { order: 0 });
      engineStore.dispatch(addTrack(track));
      void dispatchEditorCommand(addTrack(track));
    }
  }

  const playheadTime = state.ui?.playheadTime ?? 0;
  const startMs = playheadTime;
  const dur = (clipPartial.display.to - clipPartial.display.from) || 5000;
  const clipId = nanoid();
  
  // Calculate center position for text/caption types
  const canvasSize = selectCanvasSize(state);
  const textWidth = (clipPartial.details as any)?.width || 600;
  const textHeight = (clipPartial.details as any)?.fontSize || 120;
  
  // Center the text on the canvas
  let posX = 0;
  let posY = 0;
  if (clipType === "text" || clipType === "caption") {
    posX = (canvasSize.width - textWidth) / 2;
    posY = (canvasSize.height - textHeight) / 2;
  }

  const clip: Clip = {
    id: clipId,
    trackId: track.id,
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
    transform: { x: posX, y: posY, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
    ...clipPartial,
    display: { from: startMs, to: startMs + dur },
  };

  engineStore.dispatch(addClip(clip, track.id));
  engineStore.dispatch(selectClip(clipId));
  void dispatchEditorCommand(addClip(clip, track.id));
  void dispatchEditorCommand(selectClip(clipId));
}

export const Texts = () => {
  const isDraggingOverTimeline = useIsDraggingOverTimeline();

  const handleAddText = () => {
    const id = nanoid();
    insertClipToEngine({
      type: "text",
      name: "Text",
      display: { from: 0, to: 5000 },
      trim: { from: 0, to: 5000 },
      details: {
        ...TEXT_ADD_PAYLOAD.details,
        text: "Heading and some body",
      },
    });
  };

  const handleAddAudio = () => {
    insertClipToEngine({
      type: "audio",
      name: "Music",
      display: { from: 0, to: 10000 },
      trim: { from: 0, to: 10000 },
      details: { src: "https://cdn.designcombo.dev/preset76.mp3", volume: 100 },
    });
  };

  const handleAddImage = () => {
    insertClipToEngine({
      type: "image",
      name: "Shape",
      display: { from: 0, to: 5000 },
      trim: { from: 0, to: 5000 },
      details: { src: "https://cdn.designcombo.dev/rect-gray.png", width: 200, height: 200 },
    });
  };

  return (
    <div className="flex flex-1 flex-col">
      <div className="flex flex-col gap-2 p-4">
        <Draggable
          data={TEXT_ADD_PAYLOAD}
          renderCustomPreview={
            <Button variant="secondary" className="w-60">Add text</Button>
          }
          shouldDisplayPreview={!isDraggingOverTimeline}
        >
          <div
            onClick={handleAddText}
            className={cn(buttonVariants({ variant: "default" }), "cursor-pointer")}
          >
            Add text
          </div>
        </Draggable>
      </div>
    </div>
  );
};
