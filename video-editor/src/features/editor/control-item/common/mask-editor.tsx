"use client";

import React, { useState, useCallback, useRef, useEffect } from "react";
import { Checkbox } from "@/components/ui/checkbox";
import { Slider } from "@/components/ui/slider";
import {
  ChevronDown,
  ChevronRight,
  RotateCcw,
  SkipBack,
  Play,
  SkipForward,
  Pen,
  KeyRound,
  Circle,
  Square,
  Layers,
  X,
  Settings,
  MoreHorizontal,
  Scissors,
  Clipboard,
  Trash2,
} from "lucide-react";
import type { Mask, MaskType, ClipMasks } from "../../engine/engine-core";
import { nanoid } from "../../engine/engine-core";
import { BLEND_MODE_GROUPS } from "../../panels/color-workspace/blend-modes";

interface MaskEditorProps {
  masks: ClipMasks | null;
  blendMode: string;
  canvasWidth: number;
  canvasHeight: number;
  onMaskChange: (masks: ClipMasks) => void;
  onBlendModeChange: (mode: string) => void;
  onEnterDrawingMode?: () => void;
  hideHeader?: boolean;
}

interface MaskPropertyRowProps {
  label: string;
  value: number;
  min: number;
  max: number;
  unit?: string;
  defaultValue: number;
  onChange: (value: number) => void;
}

const MaskPropertyRow: React.FC<MaskPropertyRowProps> = ({
  label,
  value,
  min,
  max,
  unit = "",
  defaultValue,
  onChange,
}) => {
  const [localValue, setLocalValue] = useState(value);
  const [expanded, setExpanded] = useState(false);

  React.useEffect(() => {
    setLocalValue(value);
  }, [value]);

  const handleReset = useCallback(() => {
    setLocalValue(defaultValue);
    onChange(defaultValue);
  }, [defaultValue, onChange]);

  return (
    <div className="my-0.5">
      <div className="flex items-center gap-1.5">
        <button
          onClick={() => setExpanded(!expanded)}
          className="w-3 h-3 flex items-center justify-center shrink-0"
        >
          {expanded ? (
            <ChevronDown className="w-2 h-2" />
          ) : (
            <ChevronRight className="w-2 h-2" />
          )}
        </button>
        <KeyRound className="w-2.5 h-2.5 text-muted-foreground shrink-0" />
        <span className="text-[9px] flex-1 min-w-0">{label}</span>
        <input
          type="number"
          value={localValue}
          onChange={(e) => {
            const v = Number(e.target.value);
            if (!isNaN(v)) {
              setLocalValue(v);
              onChange(v);
            }
          }}
          onWheel={(e) => {
            const delta = e.deltaY > 0 ? -1 : 1;
            const newVal = Math.max(min, Math.min(max, localValue + delta));
            setLocalValue(newVal);
            onChange(newVal);
          }}
          min={min}
          max={max}
          className="w-10 h-4 text-[8px] text-center bg-black border border-border/50 rounded shrink-0"
        />
        {unit && <span className="text-[7px] text-muted-foreground w-3 shrink-0">{unit}</span>}
        <button
          onClick={handleReset}
          className="p-0.5 hover:bg-muted/30 rounded shrink-0"
          title={`Reset to ${defaultValue}`}
        >
          <RotateCcw className="w-2 h-2" />
        </button>
      </div>
      
      {expanded && (
        <div className="pl-6 mt-2 mb-2">
          <Slider
            value={[localValue]}
            onValueChange={([v]) => {
              setLocalValue(v);
              onChange(v);
            }}
            min={min}
            max={max}
            step={1}
            className="w-full h-[2px]"
          />
        </div>
      )}
    </div>
  );
};

interface ContextMenuProps {
  x: number;
  y: number;
  onClose: () => void;
  onRename: () => void;
  onCut: () => void;
  onCopy: () => void;
  onPaste: () => void;
  onClear: () => void;
}

const ContextMenu: React.FC<ContextMenuProps> = ({
  x,
  y,
  onClose,
  onRename,
  onCut,
  onCopy,
  onPaste,
  onClear,
}) => {
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, [onClose]);

  return (
    <div
      ref={menuRef}
      className="fixed z-50 bg-black border border-border/50 rounded-md py-1 min-w-[120px]"
      style={{ left: x, top: y }}
    >
      <button
        onClick={() => { onRename(); onClose(); }}
        className="w-full text-left px-3 py-1.5 text-[9px] hover:bg-muted/30"
      >
        Rename
      </button>
      <button
        onClick={() => { onCut(); onClose(); }}
        className="w-full text-left px-3 py-1.5 text-[9px] hover:bg-muted/30 flex items-center gap-2"
      >
        <Scissors className="w-3 h-3" /> Cut
      </button>
      <button
        onClick={() => { onCopy(); onClose(); }}
        className="w-full text-left px-3 py-1.5 text-[9px] hover:bg-muted/30 flex items-center gap-2"
      >
        <Clipboard className="w-3 h-3" /> Copy
      </button>
      <button
        onClick={() => { onPaste(); onClose(); }}
        className="w-full text-left px-3 py-1.5 text-[9px] hover:bg-muted/30 flex items-center gap-2"
      >
        <Clipboard className="w-3 h-3" /> Paste
      </button>
      <div className="border-t border-border/30 my-1" />
      <button
        onClick={() => { onClear(); onClose(); }}
        className="w-full text-left px-3 py-1.5 text-[9px] hover:bg-red-500/20 text-red-400"
      >
        Clear
      </button>
    </div>
  );
};

interface SingleMaskEditorProps {
  mask: Mask;
  index: number;
  isExpanded: boolean;
  onToggleExpand: () => void;
  onUpdate: (mask: Mask) => void;
  onDelete: () => void;
}

const SingleMaskEditor: React.FC<SingleMaskEditorProps> = ({
  mask,
  index,
  isExpanded,
  onToggleExpand,
  onUpdate,
  onDelete,
}) => {
  const [contextMenu, setContextMenu] = useState<{ x: number; y: number } | null>(null);
  const [renaming, setRenaming] = useState(false);
  const [name, setName] = useState(mask.name);

  const handleContextMenu = useCallback((e: React.MouseEvent) => {
    e.preventDefault();
    setContextMenu({ x: e.clientX, y: e.clientY });
  }, []);

  const handleRename = useCallback(() => {
    setRenaming(true);
  }, []);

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
      if (pastedMask && typeof pastedMask === 'object') {
        onUpdate({ ...mask, ...pastedMask, name: mask.name });
      }
    } catch (e) {
      console.error('Failed to paste mask:', e);
    }
  }, [mask, onUpdate]);

  const handleClear = useCallback(() => {
    onDelete();
  }, [onDelete]);

  const handleParamChange = useCallback(
    (key: keyof Mask, value: number | boolean) => {
      onUpdate({ ...mask, [key]: value });
    },
    [mask, onUpdate]
  );

  return (
    <div className="border border-border/30 rounded-md overflow-hidden">
      <div
        role="button"
        tabIndex={0}
        onClick={onToggleExpand}
        onContextMenu={handleContextMenu}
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
          <span className="text-[10px] font-medium flex-1">
            {mask.name}
          </span>
        )}
      </div>

      {contextMenu && (
        <ContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          onClose={() => setContextMenu(null)}
          onRename={handleRename}
          onCut={handleCut}
          onCopy={handleCopy}
          onPaste={handlePaste}
          onClear={handleClear}
        />
      )}

      {isExpanded && (
        <div className="px-2 py-2 space-y-1 border-t border-border/20">
          <div className="flex items-center gap-1 py-1">
            <KeyRound className="w-2.5 h-2.5 text-muted-foreground" />
            <span className="text-[9px] flex-1">Mask Path</span>
            <button className="p-1 hover:bg-muted/30 rounded" title="Previous">
              <SkipBack className="w-2.5 h-2.5" />
            </button>
            <button className="p-1 hover:bg-muted/30 rounded" title="Play">
              <Play className="w-2.5 h-2.5" />
            </button>
            <button className="p-1 hover:bg-muted/30 rounded" title="Next">
              <SkipForward className="w-2.5 h-2.5" />
            </button>
            <button className="p-1 hover:bg-muted/30 rounded" title="Settings">
              <Settings className="w-2.5 h-2.5" />
            </button>
          </div>

          <MaskPropertyRow
            label="Mask Feather"
            value={mask.feather}
            min={0}
            max={300}
            defaultValue={0}
            onChange={(v) => handleParamChange("feather", v)}
          />

          <MaskPropertyRow
            label="Mask Opacity"
            value={mask.opacity}
            min={0}
            max={100}
            unit="%"
            defaultValue={100}
            onChange={(v) => handleParamChange("opacity", v)}
          />

          <MaskPropertyRow
            label="Mask Expansion"
            value={mask.expansion}
            min={-300}
            max={300}
            defaultValue={0}
            onChange={(v) => handleParamChange("expansion", v)}
          />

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

const MaskEditor: React.FC<MaskEditorProps> = ({
  masks,
  blendMode: initialBlendMode,
  canvasWidth,
  canvasHeight,
  onMaskChange,
  onBlendModeChange,
  onEnterDrawingMode,
  hideHeader = false,
}) => {
  const [expandedMaskId, setExpandedMaskId] = useState<string | null>(null);
  const [blendMode, setBlendMode] = useState(initialBlendMode || "normal");

  const currentMasks = masks?.masks || [];

  const createNewMask = useCallback(
    (type: MaskType = "oval"): Mask => {
      const id = nanoid();
      return {
        id,
        name: `Mask (${String(currentMasks.length + 1).padStart(2, "0")})`,
        enabled: true,
        type,
        shape: type === "oval" ? "ellipse" : type === "rectangle" ? "rect" : "polygon",
        centerX: canvasWidth / 2,
        centerY: canvasHeight / 2,
        radiusX: canvasWidth * 0.3,
        radiusY: canvasHeight * 0.3,
        x: canvasWidth * 0.2,
        y: canvasHeight * 0.2,
        width: canvasWidth * 0.6,
        height: canvasHeight * 0.6,
        cornerRadius: 0,
        points: [],
        closed: false,
        feather: 0,
        opacity: 100,
        expansion: 0,
        inverted: false,
      };
    },
    [currentMasks.length, canvasWidth, canvasHeight]
  );

  const handleAddMask = useCallback(
    (type: MaskType = "oval") => {
      const newMask = createNewMask(type);
      const clipMasks: ClipMasks = {
        masks: [...currentMasks, newMask],
        activeMaskId: newMask.id,
      };
      onMaskChange(clipMasks);
      setExpandedMaskId(newMask.id);
    },
    [createNewMask, currentMasks, onMaskChange]
  );

  const handleUpdateMask = useCallback(
    (updatedMask: Mask) => {
      const newMasks = currentMasks.map((m) =>
        m.id === updatedMask.id ? updatedMask : m
      );
      onMaskChange({
        ...masks,
        masks: newMasks,
        activeMaskId: masks?.activeMaskId ?? null,
      });
    },
    [currentMasks, masks, onMaskChange]
  );

  const handleMaskSelect = useCallback(
    (maskId: string) => {
      setExpandedMaskId(maskId);
      onMaskChange({
        ...masks,
        masks: currentMasks,
        activeMaskId: maskId,
      });
    },
    [masks, currentMasks, onMaskChange]
  );

  const handleDeleteMask = useCallback(
    (maskId: string) => {
      const newMasks = currentMasks.filter((m) => m.id !== maskId);
      onMaskChange({
        masks: newMasks,
        activeMaskId: masks?.activeMaskId === maskId ? null : masks?.activeMaskId ?? null,
      });
      if (expandedMaskId === maskId) {
        setExpandedMaskId(null);
      }
    },
    [currentMasks, masks, onMaskChange, expandedMaskId]
  );

  const handleClearAll = useCallback(() => {
    onMaskChange({ masks: [], activeMaskId: null });
    setExpandedMaskId(null);
  }, [onMaskChange]);

  const handleBlendChange = useCallback(
    (mode: string) => {
      setBlendMode(mode);
      onBlendModeChange(mode);
    },
    [onBlendModeChange]
  );

  const toggleMaskExpand = useCallback(
    (maskId: string) => {
      const newActiveId = expandedMaskId === maskId ? null : maskId;
      setExpandedMaskId(newActiveId);
      if (newActiveId) {
        onMaskChange({
          ...masks,
          masks: currentMasks,
          activeMaskId: newActiveId,
        });
      }
    },
    [expandedMaskId, masks, currentMasks, onMaskChange]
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
            <span className="text-[9px] text-muted-foreground w-16 shrink-0">Blend Mode</span>
            <select
              value={blendMode}
              onChange={(e) => handleBlendChange(e.target.value)}
              className="flex-1 text-[9px] bg-black border border-border/50 rounded px-2 py-1 text-white cursor-pointer"
              title="Blend mode — 27 Premiere modes (same as Layer Stack)"
            >
              {BLEND_MODE_GROUPS.map((g) => (
                <optgroup key={g.group} label={g.group}>
                  {g.modes.map((m) => (
                    <option key={m.value} value={m.value}>{m.label}</option>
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
            <span className="text-[10px] font-medium">
              Masks ({currentMasks.length})
            </span>
          </div>
          <div className="flex items-center gap-0.5">
            <button
              onClick={() => handleAddMask("oval")}
              className="p-1 hover:bg-muted/30 rounded"
              title="Add oval mask"
            >
              <Circle className="w-3 h-3" />
            </button>
            <button
              onClick={() => handleAddMask("rectangle")}
              className="p-1 hover:bg-muted/30 rounded"
              title="Add rectangle mask"
            >
              <Square className="w-3 h-3" />
            </button>
            <button
              onClick={() => onEnterDrawingMode ? onEnterDrawingMode() : handleAddMask("custom")}
              className="p-1 hover:bg-muted/30 rounded"
              title="Draw custom mask"
            >
              <Pen className="w-3 h-3" />
            </button>
            {currentMasks.length > 0 && (
              <button
                onClick={handleClearAll}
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
              No masks. Click + to add a mask.
            </div>
          ) : (
            currentMasks.map((mask, index) => (
              <SingleMaskEditor
                key={mask.id}
                mask={mask}
                index={index}
                isExpanded={expandedMaskId === mask.id}
                onToggleExpand={() => toggleMaskExpand(mask.id)}
                onUpdate={handleUpdateMask}
                onDelete={() => handleDeleteMask(mask.id)}
              />
            ))
          )}
        </div>
      </div>
    </div>
  );
};

export default MaskEditor;
export type { MaskEditorProps };