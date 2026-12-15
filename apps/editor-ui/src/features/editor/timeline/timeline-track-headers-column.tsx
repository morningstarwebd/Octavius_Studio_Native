/**
 * timeline-track-headers-column.tsx
 *
 * Renders the fixed left column containing timecode and track header labels.
 */

import React, { useRef } from "react";
import TrackHeaders from "./track-headers";
import { TimecodeDisplay } from "./timeline-ruler-overlay";
import { TRACK_LABEL_WIDTH } from "./timeline-drop-helpers";
import { PREVIEW_TRACK_ID } from "./new-track-drop-resolver";
import { applySegmentResize } from "./track-headers/segment-resize";

interface TimelineTrackHeadersColumnProps {
  showRulers: boolean;
  /** Audio mode: the transport strip already owns the timecode — don't repeat it. */
  hideTimecode?: boolean;
  /** Audio mode: track lanes never go below 64px. */
  minSegmentHeight?: number;
  trackHeadersRef: React.RefObject<HTMLDivElement | null>;
  displayTracks: any[];
  segmentHeights: Record<string, number>;
  setSegmentHeights: React.Dispatch<React.SetStateAction<Record<string, number>>>;
  timelineInnerHeight: number;
  previewState: any;
}

export const TimelineTrackHeadersColumn: React.FC<TimelineTrackHeadersColumnProps> = ({
  showRulers,
  hideTimecode = false,
  minSegmentHeight = 24,
  trackHeadersRef,
  displayTracks,
  segmentHeights,
  setSegmentHeights,
  timelineInnerHeight,
  previewState,
}) => {
  // D7: the resize handle reports a CUMULATIVE delta from pointer-down, so
  // the base heights must be captured once at drag start. Adding the delta
  // to the live height compounded it on every flush.
  const resizeBaseRef = useRef<Record<string, number> | null>(null);
  const fallbackHeight = minSegmentHeight === 64 ? 64 : 36;
  return (
    <div
      className="shrink-0 flex flex-col bg-[#101114] border-r border-[rgba(255,255,255,0.05)]"
      style={{ width: TRACK_LABEL_WIDTH }}
    >
      {showRulers && !hideTimecode && <TimecodeDisplay />}
      <div ref={trackHeadersRef} className="flex-1 min-h-0 overflow-hidden">
        <TrackHeaders
          tracks={displayTracks}
          segmentHeights={segmentHeights}
          defaultLaneHeight={minSegmentHeight === 64 ? 64 : 36}
          onSegmentResize={(g, d) =>
            setSegmentHeights((prev) =>
              applySegmentResize(prev, resizeBaseRef.current ?? prev, g, d, minSegmentHeight, 120, fallbackHeight),
            )
          }
          onSegmentResizeStart={() => {
            resizeBaseRef.current = { ...segmentHeights };
          }}
          contentMinHeight={timelineInnerHeight}
          previewTrackId={PREVIEW_TRACK_ID}
          previewCollapsing={previewState.collapsing}
          previewActive={previewState.active}
        />
      </div>
    </div>
  );
};
