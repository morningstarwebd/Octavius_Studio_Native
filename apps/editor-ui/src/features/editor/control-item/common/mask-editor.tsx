"use client";

import React, { useCallback, useEffect, useState } from "react";
import { Circle, Layers, ObjectSelectionIcon, Pen, Square, X } from "@/components/shared/premium-lucide";
import type { ClipMasks, Mask, MaskPoint, MaskType } from "../../engine/engine-core";
import { engineStore, nanoid } from "../../engine/engine-core";
import { BLEND_MODE_GROUPS } from "../../panels/color-workspace/blend-modes";
import { SingleMaskEditor } from "./single-mask-editor";
import { removeMaskTracks } from "./mask-tracking-actions";
import { useMaskDrawing } from "../../panels/mask-drawing-context";

export interface MaskEditorProps {
  masks: ClipMasks | null;
  blendMode: string;
  canvasWidth: number;
  canvasHeight: number;
  /** Owning clip — enables mask-path tracking (native tracker). */
  clipId?: string;
  onMaskChange: (masks: ClipMasks) => void;
  onBlendModeChange: (mode: string) => void;
  onEnterDrawingMode?: () => void;
  hideHeader?: boolean;
}

function blankMask(type: MaskType | "object-selection", width: number, height: number, count: number): Mask {
  const cx = width / 2;
  const cy = height / 2;
  const rx = width * 0.3;
  const ry = height * 0.3;

  if (type === "object-selection") {
    const rxObj = width * 0.25;
    const ryObj = height * 0.25;
    return {
      id: nanoid(),
      name: `Object Selection (${String(count + 1).padStart(2, "0")})`,
      enabled: true,
      type: "custom",
      shape: "polygon",
      centerX: cx,
      centerY: cy,
      radiusX: rxObj,
      radiusY: ryObj,
      x: cx - rxObj,
      y: cy - ryObj,
      width: width * 0.5,
      height: height * 0.5,
      cornerRadius: 0,
      points: [
        { id: `pt_${nanoid()}`, x: cx - rxObj, y: cy - ryObj },
        { id: `pt_${nanoid()}`, x: cx + rxObj, y: cy - ryObj },
        { id: `pt_${nanoid()}`, x: cx + rxObj, y: cy + ryObj },
        { id: `pt_${nanoid()}`, x: cx - rxObj, y: cy + ryObj },
      ],
      closed: true,
      feather: 0,
      opacity: 100,
      expansion: 0,
      inverted: false,
    };
  }

  // A pen mask needs a closed path to be visible/editable; the diamond is the
  // neutral starting shape when no on-canvas drawing entry point is available.
  const points: MaskPoint[] =
    type === "custom"
      ? [
          { x: cx, y: cy - ry },
          { x: cx + rx, y: cy },
          { x: cx, y: cy + ry },
          { x: cx - rx, y: cy },
        ]
      : [];
  return {
    id: nanoid(),
    name: `${type === "oval" ? "Oval" : type === "rectangle" ? "Rectangle" : "Pen"} (${String(
      count + 1,
    ).padStart(2, "0")})`,
    enabled: true,
    type,
    shape: type === "oval" ? "ellipse" : type === "rectangle" ? "rect" : "polygon",
    centerX: cx,
    centerY: cy,
    radiusX: rx,
    radiusY: ry,
    x: type === "custom" ? cx - rx : width * 0.2,
    y: type === "custom" ? cy - ry : height * 0.2,
    width: width * 0.6,
    height: height * 0.6,
    cornerRadius: 0,
    points,
    closed: type !== "oval",
    feather: 0,
    opacity: 100,
    expansion: 0,
    inverted: false,
  };
}

const MaskEditor: React.FC<MaskEditorProps> = ({
  masks,
  blendMode: initialBlendMode,
  canvasWidth,
  canvasHeight,
  clipId,
  onMaskChange,
  onBlendModeChange,
  onEnterDrawingMode,
  hideHeader = false,
}) => {
  const [expandedMaskId, setExpandedMaskId] = useState<string | null>(null);
  const [blendMode, setBlendMode] = useState(initialBlendMode || "normal");
  const { enterObjectSelectionMode } = useMaskDrawing();

  useEffect(() => setBlendMode(initialBlendMode || "normal"), [initialBlendMode]);

  const currentMasks = masks?.masks ?? [];
  const activeMaskId = masks?.activeMaskId ?? null;

  /** Selecting a mask in the list also makes it the on-canvas target. */
  const selectMask = useCallback(
    (maskId: string | null) => {
      setExpandedMaskId(maskId);
      if (maskId === activeMaskId) return;
      onMaskChange({ masks: currentMasks, activeMaskId: maskId });
    },
    [activeMaskId, currentMasks, onMaskChange],
  );

  const addMask = useCallback(
    (type: MaskType | "object-selection") => {
      if (type === "custom" && onEnterDrawingMode) {
        onEnterDrawingMode();
        return;
      }
      // Object Selection: activate the AI prompt overlay — do NOT create a mask yet.
      if (type === "object-selection") {
        if (clipId) {
          enterObjectSelectionMode(clipId);
        }
        return;
      }
      const mask = blankMask(type, canvasWidth, canvasHeight, currentMasks.length);
      onMaskChange({ masks: [...currentMasks, mask], activeMaskId: mask.id });
      setExpandedMaskId(mask.id);
    },
    [canvasWidth, canvasHeight, clipId, currentMasks, enterObjectSelectionMode, onEnterDrawingMode, onMaskChange],
  );

  const updateMask = useCallback(
    (updated: Mask) => {
      onMaskChange({
        masks: currentMasks.map((m) => (m.id === updated.id ? updated : m)),
        activeMaskId: updated.id,
      });
    },
    [currentMasks, onMaskChange],
  );

  const deleteMask = useCallback(
    (maskId: string) => {
      // One undo entry covers the mask removal and its now-orphaned tracks.
      engineStore.beginBatch();
      try {
        if (clipId) removeMaskTracks(clipId, maskId);
        onMaskChange({
          masks: currentMasks.filter((m) => m.id !== maskId),
          activeMaskId: activeMaskId === maskId ? null : activeMaskId,
        });
      } finally {
        engineStore.endBatch("Delete mask");
      }
      setExpandedMaskId((open) => (open === maskId ? null : open));
    },
    [clipId, activeMaskId, currentMasks, onMaskChange],
  );

  const clearAll = useCallback(() => {
    onMaskChange({ masks: [], activeMaskId: null });
    setExpandedMaskId(null);
  }, [onMaskChange]);

  const changeBlend = useCallback(
    (mode: string) => {
      setBlendMode(mode);
      onBlendModeChange(mode);
    },
    [onBlendModeChange],
  );

  return (
    <div className="space-y-2 bg-card/30 p-1.5 rounded-md">
      {!hideHeader && (
        <>
          <div className="flex items-center gap-2">
            <div className="flex items-center gap-1.5 flex-1">
              <div className="w-4 h-4 flex items-center justify-center bg-primary/20 rounded text-[8px] font-bold">
                fx
              </div>
              <span className="text-[10px] font-medium">Mask</span>
            </div>
          </div>

          <div className="flex items-center gap-2 py-1">
            <span className="text-[9px] text-muted-foreground w-16 shrink-0">
              Blend Mode
            </span>
            <select
              value={blendMode}
              onChange={(e) => changeBlend(e.target.value)}
              className="flex-1 text-[9px] bg-black border border-border/50 rounded px-2 py-1 text-white cursor-pointer"
              title="Blend mode — 27 Premiere modes (same as Layer Stack)"
            >
              {BLEND_MODE_GROUPS.map((group) => (
                <optgroup key={group.group} label={group.group}>
                  {group.modes.map((mode) => (
                    <option key={mode.value} value={mode.value}>
                      {mode.label}
                    </option>
                  ))}
                </optgroup>
              ))}
            </select>
          </div>

          <div className="border-t border-border/30" />
        </>
      )}

      <div className="space-y-2 px-1">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-1.5">
            <Layers className="w-3 h-3 text-muted-foreground" />
            <span className="text-[10px] font-medium">Masks ({currentMasks.length})</span>
          </div>
          <div className="flex items-center gap-0.5">
            <button
              onClick={() => addMask("oval")}
              className="p-1 hover:bg-muted/30 rounded"
              title="Add oval mask"
            >
              <Circle className="w-3 h-3" />
            </button>
            <button
              onClick={() => addMask("rectangle")}
              className="p-1 hover:bg-muted/30 rounded"
              title="Add rectangle mask"
            >
              <Square className="w-3 h-3" />
            </button>
            <button
              onClick={() => addMask("custom")}
              className="p-1 hover:bg-muted/30 rounded"
              title="Draw a custom Bézier curve mask with Pen tool"
            >
              <Pen className="w-3 h-3" />
            </button>
            <button
              onClick={() => addMask("object-selection")}
              className="p-1 hover:bg-muted/30 rounded text-primary/80 hover:text-primary"
              title="Add Object Selection mask (AI Prompt Segmentation)"
            >
              <ObjectSelectionIcon className="w-3 h-3" />
            </button>
            {currentMasks.length > 0 && (
              <button
                onClick={clearAll}
                className="p-1 hover:bg-red-500/20 hover:text-red-400 rounded"
                title="Clear all masks"
              >
                <X className="w-3 h-3" />
              </button>
            )}
          </div>
        </div>

        <div className="space-y-1.5">
          {currentMasks.length === 0 ? (
            <div className="text-[9px] text-muted-foreground text-center py-4">
              No masks. Use the buttons above, or draw one on the preview.
            </div>
          ) : (
            currentMasks.map((mask, index) => (
              <SingleMaskEditor
                key={mask.id}
                mask={mask}
                index={index}
                isExpanded={expandedMaskId === mask.id}
                clipId={clipId}
                canvasWidth={canvasWidth}
                canvasHeight={canvasHeight}
                onToggleExpand={() =>
                  selectMask(expandedMaskId === mask.id ? null : mask.id)
                }
                onUpdate={updateMask}
                onDelete={() => deleteMask(mask.id)}
              />
            ))
          )}
        </div>
      </div>
    </div>
  );
};

export default MaskEditor;
