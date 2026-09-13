/**
 * timeline/items/clip-item.tsx
 * 
 * React-based timeline clip rendering.
 * Replaces CanvasTimeline item rendering.
 */

import { useCallback, useState, memo } from "react";
import { useEngineDispatch, useEngineSelector } from "../../engine/engine-provider";
import { setSelection } from "../../engine/commands";
import { LABEL_COLORS } from "../clip-context-menu";

interface ClipItemProps {
  clipId: string;
  pixelsPerMs: number;
  trackHeight: number;
  offsetLeft: number;
}

const ClipItem = memo(function ClipItem({ 
  clipId, 
  pixelsPerMs, 
  trackHeight,
  offsetLeft 
}: ClipItemProps) {
  console.count("Clip render");
  const dispatch = useEngineDispatch();
  const clip = useEngineSelector((s) => s.clips[clipId]);
  const selection = useEngineSelector((s) => s.ui.selection);
  
  const [isDragging, setIsDragging] = useState(false);

  if (!clip) return null;

  const isSelected = selection.includes(clipId);
  // Round to 2 decimal places to prevent sub-pixel misalignment at extreme zoom levels
  const left = Math.round(clip.display.from * pixelsPerMs * 100) / 100 + offsetLeft;
  const width = Math.round((clip.display.to - clip.display.from) * pixelsPerMs * 100) / 100;
  const top = 0;

  const handleMouseDown = useCallback((e: React.MouseEvent) => {
    e.stopPropagation();
    dispatch(setSelection([clipId]));
  }, [dispatch, clipId]);

  const getTypeColor = () => {
    // Use merged color if clip is merged
    if (clip.isMerged) {
      return "bg-[#FF6B9D]/50";
    }
    switch (clip.type) {
      case "video": return "bg-blue-500/50";
      case "audio": return "bg-green-500/50";
      case "text": return "bg-purple-500/50";
      case "caption": return "bg-gray-500/50";
      case "image": return "bg-orange-500/50";
      default: return "bg-gray-500/50";
    }
  };

  return (
    <div
      className={`absolute cursor-move select-none ${getTypeColor()} ${
        isDragging ? "opacity-80" : ""
      }`}
      style={{
        left: `${left}px`,
        width: `${Math.max(width, 10)}px`,
        height: `${trackHeight - 4}px`,
        top: `${top + 2}px`,
        borderWidth: isSelected ? "2px" : "1px",
        borderStyle: "solid",
        borderColor: isSelected ? "rgba(255,255,255,0.9)" : undefined,
        boxShadow: isSelected
          ? "0 0 10px rgba(255,255,255,0.4), inset 0 1px 0 rgba(255,255,255,0.16)"
          : undefined,
        transition: "border-color 0.15s ease, box-shadow 0.15s ease",
      }}
      onMouseDown={handleMouseDown}
    >
      {/* Clip label */}
      <div className="px-1 text-[10px] text-white truncate flex items-center gap-1">
        {clip.isMerged && (
          <span className="text-[8px] bg-white/20 px-1 rounded">M</span>
        )}
        {clip.name || clip.type}
      </div>
    </div>
  );
});

export default ClipItem;
