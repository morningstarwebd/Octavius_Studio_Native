/**
 * timeline-header-toolbar.tsx
 *
 * Renders the timeline's single top toolbar: one continuous surface hosting
 * the edit actions, transport, timecode and zoom (Header), with the snap
 * toggle and marker action folded into that same row. The previous second
 * 24px strip (snap/marker alone, its own background and border) is gone —
 * toolbar and track area now read as one workspace, not stacked components.
 */

import React from "react";
import Header from "./header";

interface TimelineHeaderToolbarProps {
  snapEnabled: boolean;
  setSnapEnabled: (v: boolean | ((prev: boolean) => boolean)) => void;
  onAddMarker: () => void;
}

export const TimelineHeaderToolbar: React.FC<TimelineHeaderToolbarProps> = ({
  snapEnabled,
  setSnapEnabled,
  onAddMarker,
}) => {
  return (
    <div
      data-timeline-chrome
      className="shrink-0 border-b border-[rgba(255,255,255,0.05)] bg-[#101114]"
      style={{ minWidth: 0, overflow: "hidden", width: "100%" }}
    >
      <Header
        snapEnabled={snapEnabled}
        onToggleSnap={() => setSnapEnabled((prev) => !prev)}
        onAddMarker={onAddMarker}
      />
    </div>
  );
};
