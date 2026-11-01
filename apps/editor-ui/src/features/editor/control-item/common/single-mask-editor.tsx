"use client";

import React, { useCallback, useEffect, useMemo, useState } from "react";
import { ChevronDown, ChevronRight, KeyRound } from "lucide-react";
import { Checkbox } from "@/components/ui/checkbox";
import type { Mask, MaskCombineMode } from "../../engine/engine-core";
import { MASK_COMBINE_OPTIONS } from "../../engine/engine-core";
import { useKeyframeStore } from "../../store/use-keyframe-store";
import { hasMaskTrack, maskTrackSeedTimeMs } from "./mask-tracking-actions";
import { MaskPropertyRow } from "./mask-property-row";
import { MaskContextMenu } from "./mask-context-menu";
import { MaskTrackControls } from "./mask-track-controls";
import { MaskIntelligentControls } from "./mask-intelligent-controls";

export interface SingleMaskEditorProps {
  mask: Mask;
  index: number;
  isExpanded: boolean;
  clipId?: string;
  canvasWidth: number;
  canvasHeight: number;
  onToggleExpand: () => void;
  onUpdate: (mask: Mask) => void;
  onDelete: () => void;
}

/**
 * One mask's inspector: path tracking, geometry (numeric — the same values the
 * on-canvas handles write) and matte refinement.
 */
export const SingleMaskEditor: React.FC<SingleMaskEditorProps> = ({
  mask,
  index,
  isExpanded,
  clipId,
  canvasWidth,
  canvasHeight,
  onToggleExpand,
  onUpdate,
  onDelete,
}) => {
  // Re-render on track changes so the "Tracked" badge and seed hint stay true
  // after a run, an undo, or a project load.
  const { keyframesByClip } = useKeyframeStore();

  const [contextMenu, setContextMenu] = useState<{ x: number; y: number } | null>(null);
  const [renaming, setRenaming] = useState(false);
  const [name, setName] = useState(mask.name);

  useEffect(() => setName(mask.name), [mask.name]);

  const tracked = useMemo(
    () => (clipId ? hasMaskTrack(clipId, mask.id) : false),
    [clipId, mask.id, keyframesByClip],
  );
  const seedTimeMs = useMemo(
    () => (clipId ? maskTrackSeedTimeMs(clipId, mask.id) : null),
    [clipId, mask.id, keyframesByClip],
  );

  const handleRenameSubmit = useCallback(() => {
    onUpdate({ ...mask, name });
    setRenaming(false);
  }, [mask, name, onUpdate]);

  const handleCopy = useCallback(() => {
    navigator.clipboard.writeText(JSON.stringify(mask));
  }, [mask]);

  const handleCut = useCallback(() => {
    navigator.clipboard.writeText(JSON.stringify(mask));
    onUpdate({ ...mask, enabled: false });
  }, [mask, onUpdate]);

  const handlePaste = useCallback(async () => {
    try {
      const text = await navigator.clipboard.readText();
      const pastedMask = JSON.parse(text);
      if (pastedMask && typeof pastedMask === "object") {
        onUpdate({ ...mask, ...pastedMask, name: mask.name });
      }
    } catch {
      // Clipboard unreadable / not a mask: keep the current mask untouched.
    }
  }, [mask, onUpdate]);

  const handleParamChange = useCallback(
    (key: keyof Mask, value: number | boolean) => {
      onUpdate({ ...mask, [key]: value });
    },
    [mask, onUpdate],
  );

  const centerX = mask.type === "oval" ? mask.centerX : mask.x + mask.width / 2;
  const centerY = mask.type === "oval" ? mask.centerY : mask.y + mask.height / 2;

  return (
    <div className="border border-border/30 rounded-md overflow-hidden">
      <div
        role="button"
        tabIndex={0}
        onClick={onToggleExpand}
        onContextMenu={(e) => {
          e.preventDefault();
          setContextMenu({ x: e.clientX, y: e.clientY });
        }}
        onKeyDown={(e) => e.key === "Enter" && onToggleExpand()}
        className="flex items-center gap-1 px-2 py-1.5 bg-muted/20 cursor-pointer"
      >
        {isExpanded ? (
          <ChevronDown className="w-3 h-3" />
        ) : (
          <ChevronRight className="w-3 h-3" />
        )}

        <button
          onClick={(e) => {
            e.stopPropagation();
            onUpdate({ ...mask, enabled: !mask.enabled });
          }}
          className="w-4 h-4 flex items-center justify-center rounded text-[8px] font-bold hover:bg-muted/30"
          title={mask.enabled ? "Disable mask (hide)" : "Enable mask"}
          style={{
            backgroundColor: mask.enabled ? "rgba(var(--primary-rgb), 0.2)" : undefined,
          }}
        >
          <span className={mask.enabled ? "text-primary" : "text-muted-foreground line-through"}>
            fx
          </span>
        </button>

        {renaming ? (
          <input
            type="text"
            value={name}
            onChange={(e) => setName(e.target.value)}
            onBlur={handleRenameSubmit}
            onKeyDown={(e) => e.key === "Enter" && handleRenameSubmit()}
            className="flex-1 bg-black border border-border/50 rounded px-1 text-[10px]"
            autoFocus
          />
        ) : (
          <span className="text-[10px] font-medium flex-1">{mask.name}</span>
        )}

        {tracked && (
          <span
            className="text-[7px] px-1 py-0.5 rounded bg-primary/20 text-primary"
            title={
              seedTimeMs !== null
                ? `Tracked path (seed at ${Math.round(seedTimeMs)} ms)`
                : "Tracked path"
            }
          >
            Tracked
          </span>
        )}
      </div>

      {contextMenu && (
        <MaskContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          onClose={() => setContextMenu(null)}
          onRename={() => setRenaming(true)}
          onCut={handleCut}
          onCopy={handleCopy}
          onPaste={handlePaste}
          onClear={onDelete}
        />
      )}

      {isExpanded && (
        <div className="px-2 py-2 space-y-1 border-t border-border/20">
          <div className="flex items-center gap-1">
            <KeyRound className="w-2.5 h-2.5 text-muted-foreground" />
            <div className="flex-1">
              {clipId ? (
                <MaskTrackControls
                  clipId={clipId}
                  maskId={mask.id}
                  mask={mask}
                  onUpdate={onUpdate}
                />
              ) : (
                <div className="text-[8px] text-muted-foreground">
                  Mask tracking needs a media clip.
                </div>
              )}
            </div>
          </div>

          <MaskIntelligentControls
            mask={mask}
            clipId={clipId}
            canvasWidth={canvasWidth}
            canvasHeight={canvasHeight}
            onUpdate={onUpdate}
          />

          {mask.type !== "custom" && (
            <>
              <MaskPropertyRow
                label="Position X"
                value={centerX}
                min={0}
                max={canvasWidth}
                defaultValue={canvasWidth / 2}
                clipId={clipId}
                propertyKey={`mask.${mask.id}.positionX`}
                onChange={(v) =>
                  mask.type === "oval"
                    ? handleParamChange("centerX", v)
                    : onUpdate({ ...mask, x: v - mask.width / 2 })
                }
              />
              <MaskPropertyRow
                label="Position Y"
                value={centerY}
                min={0}
                max={canvasHeight}
                defaultValue={canvasHeight / 2}
                clipId={clipId}
                propertyKey={`mask.${mask.id}.positionY`}
                onChange={(v) =>
                  mask.type === "oval"
                    ? handleParamChange("centerY", v)
                    : onUpdate({ ...mask, y: v - mask.height / 2 })
                }
              />
              <MaskPropertyRow
                label="Width"
                value={mask.type === "oval" ? mask.radiusX * 2 : mask.width}
                min={2}
                max={canvasWidth}
                defaultValue={canvasWidth * 0.6}
                clipId={clipId}
                propertyKey={`mask.${mask.id}.width`}
                onChange={(v) =>
                  mask.type === "oval"
                    ? handleParamChange("radiusX", Math.max(1, v / 2))
                    : handleParamChange("width", Math.max(2, v))
                }
              />
              <MaskPropertyRow
                label="Height"
                value={mask.type === "oval" ? mask.radiusY * 2 : mask.height}
                min={2}
                max={canvasHeight}
                defaultValue={canvasHeight * 0.6}
                clipId={clipId}
                propertyKey={`mask.${mask.id}.height`}
                onChange={(v) =>
                  mask.type === "oval"
                    ? handleParamChange("radiusY", Math.max(1, v / 2))
                    : handleParamChange("height", Math.max(2, v))
                }
              />
            </>
          )}

          <MaskPropertyRow
            label="Mask Feather"
            value={mask.feather}
            min={0}
            max={300}
            defaultValue={0}
            clipId={clipId}
            propertyKey={`mask.${mask.id}.feather`}
            onChange={(v) => handleParamChange("feather", v)}
          />

          <MaskPropertyRow
            label="Mask Opacity"
            value={mask.opacity}
            min={0}
            max={100}
            unit="%"
            defaultValue={100}
            clipId={clipId}
            propertyKey={`mask.${mask.id}.opacity`}
            onChange={(v) => handleParamChange("opacity", v)}
          />

          <MaskPropertyRow
            label="Mask Expansion"
            value={mask.expansion}
            min={-300}
            max={300}
            defaultValue={0}
            clipId={clipId}
            propertyKey={`mask.${mask.id}.expansion`}
            onChange={(v) => handleParamChange("expansion", v)}
          />

          <div className="flex items-center gap-2">
            <span className="text-[9px] text-muted-foreground w-16 shrink-0">
              Combine
            </span>
            <select
              value={mask.combine ?? "lighten"}
              onChange={(e) =>
                onUpdate({ ...mask, combine: e.target.value as MaskCombineMode })
              }
              className="flex-1 text-[9px] bg-black border border-border/50 rounded px-2 py-1 text-white cursor-pointer"
              title="How this mask combines with the masks above it in the list"
            >
              {MASK_COMBINE_OPTIONS.map((option) => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
          </div>

          <div className="flex items-center gap-2 pt-1">
            <Checkbox
              checked={mask.inverted}
              onCheckedChange={(checked) => handleParamChange("inverted", !!checked)}
              id={`mask-inverted-${mask.id}`}
            />
            <label
              htmlFor={`mask-inverted-${mask.id}`}
              className="text-[9px] cursor-pointer"
            >
              Inverted
            </label>
          </div>
        </div>
      )}
    </div>
  );
};

export default SingleMaskEditor;
