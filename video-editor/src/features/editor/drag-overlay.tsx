/**
 * drag-overlay.tsx — Custom drag preview that follows the cursor.
 *
 * Hides when the cursor enters the timeline area (timeline has its own drop ghost).
 * Shows file name + type icon everywhere else.
 */

import React, { useState, useEffect, useCallback } from "react";
import { Video, Image, FileAudio, Layers, Palette, Film } from "lucide-react";
import { getDragData } from "@/components/shared/drag-data";

const TYPE_ICONS: Record<string, React.ReactNode> = {
  video: <Video className="w-3.5 h-3.5 text-blue-400" />,
  image: <Image className="w-3.5 h-3.5 text-green-400" />,
  audio: <FileAudio className="w-3.5 h-3.5 text-purple-400" />,
  transition: <Film className="w-3.5 h-3.5 text-orange-400" />,
  adjustment: <Layers className="w-3.5 h-3.5 text-gray-400" />,
  colormatte: <Palette className="w-3.5 h-3.5" />,
};

const DragOverlay: React.FC = () => {
  const [visible, setVisible] = useState(false);
  const [x, setX] = useState(0);
  const [y, setY] = useState(0);
  const [name, setName] = useState("");
  const [type, setType] = useState("");
  const [overTimeline, setOverTimeline] = useState(false);

  useEffect(() => {
    const handleDragStart = (e: DragEvent) => {
      // Small delay so drag data is set
      setTimeout(() => {
        const data = getDragData();
        if (!data) return;
        setName(data.name || data.fileName || data.type || "Clip");
        setType(data.type || "video");
        setVisible(true);
        setOverTimeline(false);
      }, 0);
    };

    const handleDragEnd = () => {
      setVisible(false);
      setOverTimeline(false);
    };

    document.addEventListener("dragstart", handleDragStart);
    document.addEventListener("dragend", handleDragEnd);

    return () => {
      document.removeEventListener("dragstart", handleDragStart);
      document.removeEventListener("dragend", handleDragEnd);
    };
  }, []);

  useEffect(() => {
    if (!visible) return;

    const handleDragOver = (e: DragEvent) => {
      setX(e.clientX + 12);
      setY(e.clientY + 12);

      // Check if cursor is over the timeline area
      const el = document.elementFromPoint(e.clientX, e.clientY);
      const timeline = el?.closest("[data-timeline]");
      setOverTimeline(!!timeline);
    };

    document.addEventListener("dragover", handleDragOver);
    return () => document.removeEventListener("dragover", handleDragOver);
  }, [visible]);

  if (!visible || overTimeline) return null;

  return (
    <div
      className="fixed z-[9999] pointer-events-none flex items-center gap-1.5 px-2 py-1 rounded bg-card/90 border border-border shadow-lg text-[11px] text-foreground max-w-[200px]"
      style={{ left: x, top: y }}
    >
      {TYPE_ICONS[type] || <Film className="w-3.5 h-3.5" />}
      <span className="truncate">{name}</span>
    </div>
  );
};

export default DragOverlay;
