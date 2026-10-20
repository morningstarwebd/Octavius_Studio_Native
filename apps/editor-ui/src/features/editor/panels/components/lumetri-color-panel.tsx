"use client";

import React, { useState, useCallback } from "react";
import { Checkbox } from "@/components/ui/checkbox";
import {
  ChevronDown,
  ChevronRight,
  RotateCcw,
  Pipette,
  Circle,
  Square,
  Pen,
  Plus,
  Trash2,
  MoreHorizontal,
} from "lucide-react";
import { cn } from "@/lib/utils";
import type { AppliedEffect } from "../../data/video-effects";
import { useEngineDispatch } from "../../engine/engine-provider";
import type { ClipMasks, Mask, MaskType } from "../../engine/engine-core";
import { nanoid } from "../../engine/engine-core";
import EffectMaskEditor from "./effect-mask-editor";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectCanvasSize } from "../../engine/selectors";
import { useHSLEyedropper } from "../hsl-eyedropper-context";
import { SubSection, ControlRow, ColorWheel, RangeSlider, AmountSlider } from "./color-controls";

// Import curve utilities for PCHIP-based curves
import {
  createThreePointKernel,
  insertKernel,
  validatePoints
} from "@/lib/curves/monotone-cubic";
import {
  normalizeUIPoints,
  denormalizeToUI
} from "@/lib/curves/curve-lut";

interface LumetriColorPanelProps {
  effect: AppliedEffect;
  clipId: string;
  onRemove: () => void;
}

interface CurveGraphProps {
  points: { x: number; y: number }[];
  strokeColor?: string;
  onAddPoint: (x: number, y: number) => void;
  onClear?: () => void;
  onRemovePoint?: (index: number) => void;
  onMovePoint?: (index: number, x: number, y: number) => void;
  onDragEnd?: (index: number, x: number, y: number) => void; // Deferred sync - only called on drag end for performance
  height?: number;
  xAxisLabel?: string;
  yAxisLabel?: string;
  showCenterLine?: boolean;
  isIdentityDiagonal?: boolean;
}

interface HueSatCurveGraphProps {
  points: { x: number; y: number }[];
  strokeColor?: string;
  onAddPoint: (x: number, y: number) => void;
  onClear: () => void;
  onRemovePoint: (index: number) => void;
  onMovePoint?: (index: number, x: number, y: number) => void;
  onDragEnd?: (index: number, x: number, y: number) => void;
  height?: number;
  curveType?: 'hueVsSat' | 'hueVsHue' | 'hueVsLuma' | 'lumaVsSat' | 'satVsSat';
}

const CurveGraph: React.FC<CurveGraphProps> = ({ 
  points: pointsProp, 
  strokeColor = "white",
  onAddPoint, 
  onClear,
  onRemovePoint,
  onMovePoint,
  onDragEnd,
  height = 80,
  showCenterLine = false,
  isIdentityDiagonal = false,
  xAxisLabel,
  yAxisLabel,
}) => {
  const points = Array.isArray(pointsProp) ? pointsProp : [];
  const containerRef = React.useRef<HTMLDivElement>(null);
const [dimensions, setDimensions] = React.useState({ width: 255, height: 255 });
  const [dragging, setDragging] = React.useState<number | null>(null);
  const [isDraggingPoint, setIsDraggingPoint] = React.useState(false);
  
  // Measure container dimensions
  React.useEffect(() => {
    if (containerRef.current) {
      const rect = containerRef.current.getBoundingClientRect();
      setDimensions({ width: rect.width, height: rect.height });
    }
  }, []);
   
  const getPointAtPosition = (clientX: number, clientY: number, rect: DOMRect) => {
    const x = ((clientX - rect.left) / rect.width) * 255;
    const y = 255 - ((clientY - rect.top) / rect.height) * 255;
    const hitRadius = 15;
    let best = -1;
    let bestDist = Infinity;
    for (let i = 0; i < points.length; i++) {
      const p = points[i];
      const dx = p.x - x;
      const dy = p.y - y;
      const dist = Math.sqrt(dx * dx + dy * dy);
      if (dist < hitRadius && dist < bestDist) {
        bestDist = dist;
        best = i;
      }
    }
    return best;
  };
  
  const handleMouseMove = (e: React.MouseEvent) => {
    if (dragging === null || !onMovePoint) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const x = Math.max(0, Math.min(255, Math.round(((e.clientX - rect.left) / rect.width) * 255)));
    const y = Math.max(0, Math.min(255, Math.round(255 - ((e.clientY - rect.top) / rect.height) * 255)));
    onMovePoint(dragging, x, y);
  };
  
  const handleClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (isDraggingPoint) {
      setIsDraggingPoint(false);
      return;
    }
    if (dragging !== null) {
      return;
    }
    const rect = e.currentTarget.getBoundingClientRect();
    const clickX = e.clientX - rect.left;
    const clickY = e.clientY - rect.top;
    const width = rect.width;
    const height = rect.height;
    
    let x = Math.round((clickX / width) * 255);
    let y = Math.round(255 - (clickY / height) * 255);
    
    x = Math.max(0, Math.min(255, x));
    y = Math.max(0, Math.min(255, y));
    
    if (onAddPoint) {
      onAddPoint(x, y);
    }
  };

  // Keep mapping from sorted position → original index so dragging the
  // visual point edits the correct entry in the unsorted `points` array.
  const sortedWithIndex = points
    .map((p, originalIdx) => ({ p, originalIdx }))
    .sort((a, b) => a.p.x - b.p.x);
  const sortedPoints = sortedWithIndex.map((x) => x.p);
  
  return (
    <div 
      ref={containerRef}
      className="relative bg-black border border-border/40 rounded cursor-crosshair overflow-hidden select-none"
      style={{ height }}
      onClick={handleClick}
      onMouseMove={handleMouseMove}
      onMouseUp={() => { 
        const prevDragging = dragging;
        setDragging(null); 
        setIsDraggingPoint(false);
        // Deferred sync - only update global params when drag ends for smooth performance
        if (prevDragging !== null && onDragEnd) {
          const point = points[prevDragging];
          if (point) onDragEnd(prevDragging, point.x, point.y);
        }
      }}
      onMouseLeave={() => { 
        const prevDragging = dragging;
        setDragging(null); 
        setIsDraggingPoint(false);
        // Sync on mouse leave too
        if (prevDragging !== null && onDragEnd) {
          const point = points[prevDragging];
          if (point) onDragEnd(prevDragging, point.x, point.y);
        }
      }}
    >
      <svg className="absolute inset-0 w-full h-full pointer-events-none" style={{ width: '100%', height: '100%' }} viewBox="0 0 255 255" preserveAspectRatio="none">
        {/* Graph paper grid - vertical lines */}
        {[0, 51, 102, 153, 204, 255].map(x => (
          <line key={`v${x}`} x1={x} y1="0" x2={x} y2="255" stroke="white" strokeWidth="0.3" opacity="0.08" />
        ))}
        {/* Graph paper grid - horizontal lines */}
        {[0, 51, 102, 153, 204, 255].map(y => (
          <line key={`h${y}`} x1="0" y1={y} x2="255" y2={y} stroke="white" strokeWidth="0.3" opacity="0.08" />
        ))}
        {/* Center line (dashed) */}
        {showCenterLine && <line x1="0" y1="128" x2="255" y2="128" stroke="white" strokeWidth="0.5" opacity="0.4" strokeDasharray="3 3" />}
        {/* Identity line (solid horizontal) */}
        <line x1="0" y1="128" x2="255" y2="128" stroke="white" strokeWidth="0.5" opacity="0.3" />
        <path
          d={(() => {
            // Diagonal is the identity f(x)=x: black (0,0) → white (255,255).
            // Shadows (left) → midtones → highlights (right). Anchored at the
            // corners so a point added on the diagonal does NOT collapse the
            // curve to a flat horizontal — it stays diagonal until you move it.
            const defaultPath = isIdentityDiagonal ? "M 0 255 L 255 0" : "M 0 128 L 255 128";
            if (sortedPoints.length === 0) return defaultPath;
            const startVal = isIdentityDiagonal ? 0 : 128;
            const endVal = isIdentityDiagonal ? 255 : 128;
            const anchors = [{ x: 0, y: startVal }, ...sortedPoints, { x: 255, y: endVal }] as { x: number; y: number }[];
            const filtered: { x: number; y: number }[] = [];
            for (const a of anchors) {
              if (filtered.length === 0 || a.x !== filtered[filtered.length - 1].x || a.y !== filtered[filtered.length - 1].y) {
                filtered.push(a);
              }
            }
            let d = `M 0 ${255 - filtered[0].y}`;
            for (let i = 1; i < filtered.length; i++) {
              d += ` L ${filtered[i].x} ${255 - filtered[i].y}`;
            }
            return d;
          })()}
          fill="none"
          stroke={strokeColor}
          strokeWidth="1.5"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </svg>
      {sortedWithIndex.map(({ p, originalIdx }) => {
        const clampedX = Math.max(0, Math.min(255, p.x));
        const clampedY = Math.max(0, Math.min(255, p.y));
        // Use percentage to ensure points are always visible
        const percentX = (clampedX / 255) * 100;
        const percentY = (1 - clampedY / 255) * 100;
        return (
          <div
            key={`point-${originalIdx}`}
            className="absolute w-3 h-3 bg-white rounded-full transform -translate-x-1/2 -translate-y-1/2 cursor-move hover:scale-125 z-20 border border-gray-300 shadow-sm"
            style={{ left: `${percentX}%`, top: `${percentY}%` }}
            onMouseDown={(e) => {
              e.stopPropagation();
              // Use closest-point hit test so overlapping/close points
              // select the one actually under the cursor.
              const rect = containerRef.current?.getBoundingClientRect();
              if (rect) {
                const hit = getPointAtPosition(e.clientX, e.clientY, rect);
                setDragging(hit !== -1 ? hit : originalIdx);
              } else {
                setDragging(originalIdx);
              }
              setIsDraggingPoint(true);
            }}
            onDoubleClick={(e) => {
              e.stopPropagation();
              onRemovePoint?.(originalIdx);
            }}
            onContextMenu={(e) => {
              e.preventDefault();
              e.stopPropagation();
              onRemovePoint?.(originalIdx);
            }}
          />
        );
      })}
      
</div>
  );
};

// Wrap with React.memo for performance optimization - prevents unnecessary re-renders during drag
const MemoizedCurveGraph = React.memo(CurveGraph);
export { MemoizedCurveGraph as CurveGraph };

const HueSatCurveGraph: React.FC<HueSatCurveGraphProps> = ({ 
  points: pointsProp, 
  strokeColor = "#22c55e",
  onAddPoint, 
  onClear,
  onRemovePoint,
  onMovePoint,
  onDragEnd,
  height = 180,
  curveType = 'hueVsSat'
}) => {
  const points = Array.isArray(pointsProp) ? pointsProp : [];
  const [dragging, setDragging] = React.useState<number | null>(null);
  const [isDraggingPoint, setIsDraggingPoint] = React.useState(false);
  const [hoverX, setHoverX] = React.useState<number>(128);
  const [hoverY, setHoverY] = React.useState<number>(128);
  const [isHovering, setIsHovering] = React.useState(false);

  const handleHoverMove = (e: React.MouseEvent) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const x = Math.round(((e.clientX - rect.left) / rect.width) * 255);
    const y = Math.round(255 - ((e.clientY - rect.top - 8) / (rect.height - 8)) * 255);
    const clampedX = Math.max(0, Math.min(255, x));
    const clampedY = Math.max(0, Math.min(255, y));
    setHoverX(clampedX);
    setHoverY(clampedY);
    setIsHovering(true);
  };
  
  const handleMouseLeave = () => {
    setIsHovering(false);
  };
  
  const handleClick = (e: React.MouseEvent) => {
    if (isDraggingPoint) {
      setIsDraggingPoint(false);
      return;
    }
    const rect = e.currentTarget.getBoundingClientRect();
    const clickX = e.clientX - rect.left;
    const clickY = e.clientY - rect.top;
    const width = rect.width;
    const heightVal = rect.height;
    
    const x = Math.round((clickX / width) * 255);
    const y = Math.round(255 - (clickY / heightVal) * 255);
    const clampedX = Math.max(0, Math.min(255, x));
    const clampedY = Math.max(0, Math.min(255, y));
    
    onAddPoint(clampedX, clampedY);
  };
  
  const handleMouseMove = (e: React.MouseEvent) => {
    if (dragging === null || !onMovePoint) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const x = Math.max(0, Math.min(255, Math.round(((e.clientX - rect.left) / rect.width) * 255)));
    const y = Math.max(0, Math.min(255, Math.round(255 - ((e.clientY - rect.top) / rect.height) * 255)));
    onMovePoint(dragging, x, y);
  };
  
  const sortedPoints = [...points].sort((a, b) => a.x - b.x);
  
  const centerLineY = 128;
  const colorStripHeight = 8;
  const graphHeight = height - colorStripHeight;
  
  const getAxisLabels = (type: string): { top: string; bottom: string } => {
    switch (type) {
      case 'hueVsSat': return { top: '+Sat', bottom: '-Sat' };
      case 'hueVsHue': return { top: '+Hue', bottom: '-Hue' };
      case 'hueVsLuma': return { top: '+Luma', bottom: '-Luma' };
      case 'lumaVsSat': return { top: '+Sat', bottom: '-Sat' };
      case 'satVsSat': return { top: '+Sat', bottom: '-Sat' };
      default: return { top: '+', bottom: '-' };
    }
  };

  const getHorizontalGradientId = (type: string): string => {
    switch (type) {
      case 'hueVsSat':
      case 'hueVsHue':
      case 'hueVsLuma':
        return 'rainbowGradient';
      case 'lumaVsSat':
        return 'lumaGradient';
      case 'satVsSat':
        return 'satGradient';
      default:
        return 'rainbowGradient';
    }
  };

  const getSemanticHoverColor = (x: number, y: number, type: string): string => {
    const xNorm = x / 255;
    const yNorm = y / 255;
    switch (type) {
      case 'hueVsSat': {
        const hue = xNorm * 360;
        const sat = yNorm;
        return `hsl(${hue}, ${sat * 100}%, 50%)`;
      }
      case 'hueVsHue': {
        const inputHue = xNorm * 360;
        const hueOffset = (0.5 - yNorm) * 180;
        const outputHue = (inputHue + hueOffset + 360) % 360;
        return `hsl(${outputHue}, 100%, 50%)`;
      }
      case 'hueVsLuma': {
        const hue = xNorm * 360;
        const lightness = yNorm * 0.5;
        return `hsl(${hue}, 100%, ${lightness * 100}%)`;
      }
      case 'lumaVsSat': {
        const luma = xNorm;
        const sat = yNorm;
        return `hsl(30, ${sat * 100}%, ${luma * 50 + 25}%)`;
      }
      case 'satVsSat': {
        const sat = yNorm;
        return `hsl(0, ${sat * 100}%, 50%)`;
      }
      default:
        return `hsl(${(xNorm * 360)}, 100%, 50%)`;
    }
  };

  const getSelectedHueColor = (x: number): string => {
    const hue = (x / 255) * 360;
    return `hsl(${hue}, 100%, 50%)`;
  };

  const axisLabels = getAxisLabels(curveType);
  const selectedHueColor = getSelectedHueColor(hoverX);

  return (
    <div 
      className="relative bg-muted/20 border border-border/40 rounded cursor-crosshair overflow-hidden"
      style={{ height }}
      onClick={handleClick}
      onMouseMove={(e) => { handleHoverMove(e); handleMouseMove(e); }}
      onMouseUp={() => { 
        const prevDragging = dragging;
        setDragging(null); 
        setIsDraggingPoint(false);
        if (prevDragging !== null && onDragEnd) {
          const point = points[prevDragging];
          if (point) onDragEnd(prevDragging, point.x, point.y);
        }
      }}
      onMouseLeave={() => { 
        const prevDragging = dragging;
        setDragging(null); 
        setIsDraggingPoint(false); 
        handleMouseLeave();
        if (prevDragging !== null && onDragEnd) {
          const point = points[prevDragging];
          if (point) onDragEnd(prevDragging, point.x, point.y);
        }
      }}
    >
      <svg className="absolute inset-0 w-full pointer-events-none" style={{ height: graphHeight }} viewBox="0 0 255 255" preserveAspectRatio="none">
        <defs>
          <linearGradient id="rainbowGradient" x1="0%" y1="0%" x2="100%" y2="0%">
            <stop offset="0%" stopColor="#ff0000" />
            <stop offset="16.67%" stopColor="#ffff00" />
            <stop offset="33.33%" stopColor="#00ff00" />
            <stop offset="50%" stopColor="#00ffff" />
            <stop offset="66.67%" stopColor="#0000ff" />
            <stop offset="83.33%" stopColor="#ff00ff" />
            <stop offset="100%" stopColor="#ff0000" />
          </linearGradient>
          <linearGradient id="lumaGradient" x1="0%" y1="0%" x2="100%" y2="0%">
            <stop offset="0%" stopColor="#000000" />
            <stop offset="50%" stopColor="#808080" />
            <stop offset="100%" stopColor="#ffffff" />
          </linearGradient>
          <linearGradient id="satGradient" x1="0%" y1="0%" x2="100%" y2="0%">
            <stop offset="0%" stopColor="#808080" />
            <stop offset="100%" stopColor="#ff8800" />
          </linearGradient>
        </defs>
        <rect x="0" y="0" width="255" height="255" fill="#0a0a0a" />
        <line x1="0" y1="128" x2="255" y2="128" stroke="white" strokeWidth="1" opacity="0.3" />
        
        <line x1="0" y1="0" x2="255" y2="0" stroke="#333" strokeWidth="0.5" />
        <line x1="0" y1="32" x2="255" y2="32" stroke="#222" strokeWidth="0.3" />
        <line x1="0" y1="64" x2="255" y2="64" stroke="#333" strokeWidth="0.5" />
        <line x1="0" y1="96" x2="255" y2="96" stroke="#222" strokeWidth="0.3" />
        {isHovering && (
          <line x1={hoverX} y1="0" x2={hoverX} y2="255" stroke="white" strokeWidth="1" opacity="0.6" />
        )}
        <line x1="0" y1="160" x2="255" y2="160" stroke="#222" strokeWidth="0.3" />
        <line x1="0" y1="192" x2="255" y2="192" stroke="#333" strokeWidth="0.5" />
        <line x1="0" y1="224" x2="255" y2="224" stroke="#222" strokeWidth="0.3" />
        <line x1="0" y1="255" x2="255" y2="255" stroke="#333" strokeWidth="0.5" />
        
        <line x1="0" y1="0" x2="0" y2="255" stroke="#333" strokeWidth="0.5" />
        <line x1="32" y1="0" x2="32" y2="255" stroke="#222" strokeWidth="0.3" />
        <line x1="64" y1="0" x2="64" y2="255" stroke="#333" strokeWidth="0.5" />
        <line x1="96" y1="0" x2="96" y2="255" stroke="#222" strokeWidth="0.3" />
        <line x1="128" y1="0" x2="128" y2="255" stroke="#333" strokeWidth="0.5" />
        <line x1="160" y1="0" x2="160" y2="255" stroke="#222" strokeWidth="0.3" />
        <line x1="192" y1="0" x2="192" y2="255" stroke="#333" strokeWidth="0.5" />
        <line x1="224" y1="0" x2="224" y2="255" stroke="#222" strokeWidth="0.3" />
        <line x1="255" y1="0" x2="255" y2="255" stroke="#333" strokeWidth="0.5" />
        
        <text x="2" y="10" fill="#666" fontSize="6">{axisLabels.top}</text>
        <text x="2" y="256" fill="#666" fontSize="6">{axisLabels.bottom}</text>
        
        {(() => {
          const pathColor = strokeColor || '#22c55e';
          if (sortedPoints.length === 0) {
            return <rect x="0" y={centerLineY - 1} width="255" height="2" fill="url(#rainbowGradient)" opacity="0.6" />;
          }
          let d = `M 0 ${centerLineY} `;
          for (let i = 0; i < sortedPoints.length; i++) {
            d += `L ${sortedPoints[i].x} ${255 - sortedPoints[i].y} `;
          }
          d += `L 255 ${centerLineY}`;
          return <path d={d} fill="none" stroke="url(#rainbowGradient)" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />;
        })()}
      </svg>
      
      {sortedPoints.map((p) => {
        const originalIndex = points.indexOf(p);
        return (
          <div
            key={`point-${originalIndex}`}
            className="absolute w-2 h-2 bg-white rounded-full transform -translate-x-1/2 -translate-y-1/2 cursor-move hover:scale-110 z-20"
            style={{ left: `${(p.x / 255) * 100}%`, top: `${(1 - p.y / 255) * 100}%` }}
            onMouseDown={(e) => {
              e.stopPropagation();
              setDragging(originalIndex);
              setIsDraggingPoint(true);
            }}
            onDoubleClick={(e) => {
              e.stopPropagation();
              onRemovePoint(originalIndex);
            }}
          />
        );
      })}
    </div>
  );
};

// Wrap with React.memo for performance optimization
const MemoizedHueSatCurveGraph = React.memo(HueSatCurveGraph);
export { MemoizedHueSatCurveGraph as HueSatCurveGraph };

const LumetriColorPanel: React.FC<LumetriColorPanelProps> = ({
  effect,
  clipId,
  onRemove,
}) => {
  const engineDispatch = useEngineDispatch();
  const canvasSize = useEngineSelector(selectCanvasSize);
  const hslEyedropper = useHSLEyedropper();
  const params = effect.params as Record<string, any>;
  const isMuted = !!effect.params?.__muted;
  const [refreshKey, setRefreshKey] = React.useState(0);
  const [collapsed, setCollapsed] = React.useState(false);
  const [menuOpen, setMenuOpen] = React.useState(false);
  const menuRef = React.useRef<HTMLDivElement>(null);

  // Base colors for Color Wheels – stored when user picks on the wheel,
  // scaled by the AmountSlider to produce the effective output color.
  const [shadowBase, setShadowBase] = React.useState<{r:number;g:number;b:number}>({r:0,g:0,b:0});
  const [midtoneBase, setMidtoneBase] = React.useState<{r:number;g:number;b:number}>({r:0,g:0,b:0});
  const [highlightBase, setHighlightBase] = React.useState<{r:number;g:number;b:number}>({r:0,g:0,b:0});

  React.useEffect(() => {
    if (!menuOpen) return;
    const handler = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    };
    document.addEventListener("mousedown", handler);
    return () => document.removeEventListener("mousedown", handler);
  }, [menuOpen]);
  const [activeChannel, setActiveChannel] = React.useState<string>(
    (params?.curves?.activeChannel as string) || "master"
  );
  
  const [rgbCurvePoints, setRgbCurvePoints] = React.useState<Record<string, { x: number; y: number }[]>>({
    master: [],
    red: [],
    green: [],
    blue: [],
  });

  const [hueSatCurvePoints, setHueSatCurvePoints] = React.useState<Record<string, { x: number; y: number }[]>>({
    hueVsSat: [],
    hueVsHue: [],
    hueVsLuma: [],
    lumaVsSat: [],
    satVsSat: [],
  });

  // RAF-based throttled sync for smooth dragging with live preview
  const rafRef = React.useRef<number | null>(null);
  const isDraggingRef = React.useRef(false);
  const pendingPointsRef = React.useRef<{ [key: string]: any }>({});
  const lastSyncRef = React.useRef(0);
  const latestRgbPointsRef = React.useRef<{ [key: string]: { x: number; y: number }[] }>({});
  const latestHueSatPointsRef = React.useRef<{ [key: string]: { x: number; y: number }[] }>({});

  // Persistent RAF loop - runs continuously during drag for stable ~30 FPS preview
  const rafLoop = React.useCallback((time: number) => {
    if (!isDraggingRef.current) {
      rafRef.current = null;
      return;
    }

    // Throttle to ~33ms (~30 FPS) if enough time has passed
    if (time - lastSyncRef.current > 33) {
      // Snapshot pending to avoid race condition - process then clear
      const pending = pendingPointsRef.current;
      pendingPointsRef.current = {};
      
      if (Object.keys(pending).length > 0) {
        Object.entries(pending).forEach(([key, value]) => {
          updateParamRef.current(key, value);
        });
        lastSyncRef.current = time;
      }
    }

    // Continue RAF loop while dragging
    rafRef.current = requestAnimationFrame(rafLoop);
  }, []);

  // Cleanup RAF on unmount
  React.useEffect(() => {
    return () => {
      if (rafRef.current) {
        cancelAnimationFrame(rafRef.current);
      }
    };
  }, []);

  React.useEffect(() => {
    const channel = params?.curves?.activeChannel;
    if (channel && channel !== activeChannel) {
      setActiveChannel(channel);
    }
  }, [params?.curves?.activeChannel]);

  React.useEffect(() => {
    if (params?.curves?.rgbCurves) {
      setRgbCurvePoints(prev => {
        const newPoints = { ...prev };
        ["master", "red", "green", "blue"].forEach((ch: string) => {
          const pts = params?.curves?.rgbCurves?.[ch]?.points;
          if (Array.isArray(pts) && pts.length > 0) {
            newPoints[ch] = pts.map((p: { x: number; y: number }) => ({ ...p }));
          }
        });
        return newPoints;
      });
    }
  }, [params?.curves?.rgbCurves]);

  React.useEffect(() => {
    if (params?.curves?.hueSatCurves) {
      setHueSatCurvePoints(prev => {
        const newPoints = { ...prev };
        ["hueVsSat", "hueVsHue", "hueVsLuma", "lumaVsSat", "satVsSat"].forEach((key: string) => {
          const curveData = (params?.curves?.hueSatCurves as any)?.[key];
          const pts = curveData?.points;
          if (Array.isArray(pts) && pts.length > 0) {
            newPoints[key] = pts.map((p: { x: number; y: number }) => ({ ...p }));
          }
        });
        return newPoints;
      });
    }
  }, [params?.curves?.hueSatCurves]);
  
  // One-shot: if the HSL mask preview is off when the user opens the
  // panel, auto-enable it so the isolation view is immediately visible.
  // Stored projects may have showMask=false from before the fix; this
  // migrates them transparently on first panel open.
  React.useEffect(() => {
    const corr: any = params?.hslSecondary?.correction;
    if (corr && corr.showMask === false) {
      updateParam("hslSecondary.correction.showMask", true);
    }
    if (corr && (corr.colorOrGray === undefined || corr.colorOrGray === null)) {
      updateParam("hslSecondary.correction.colorOrGray", "gray");
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  
const updateParam = useCallback((key: string, value: any) => {
    // Build nested delta from flat key path — only the changed field is dispatched.
    // The reducer's deepMerge handles merging into existing params correctly,
    // so basicCorrection / creative / etc. values are never touched.
    const buildDelta = (path: string, val: any): Record<string, any> => {
      const keys = path.split(".");
      const result: Record<string, any> = {};
      let current = result;
      for (let i = 0; i < keys.length - 1; i++) {
        current[keys[i]] = {};
        current = current[keys[i]];
      }
      current[keys[keys.length - 1]] = val;
      return result;
    };

    const delta = buildDelta(key, value);

    // Sections whose checkboxes display `true` as a fallback but only persist
    // on explicit toggle. Writing any param in those sections must also pin
    // `enabled: true` so consumers that still read strict truthiness (and the
    // export snapshot) never see the section disabled by omission.
    if (key.startsWith("vignette.") && key !== "vignette.enabled") {
      if (delta.vignette) delta.vignette.enabled = true;
    }
    if (key.startsWith("hslSecondary.") && key !== "hslSecondary.enabled") {
      if (delta.hslSecondary) delta.hslSecondary.enabled = true;
    }

    engineDispatch({
      type: "UPDATE_EFFECT",
      payload: {
        clipId,
        effectId: effect.id,
        params: delta,
      },
    });
  }, [clipId, effect.id, engineDispatch]);

  // RAF-coalesced dispatch boundary for CONTINUOUS controls (color wheels,
  // sliders, curve drags): pointermove storms produced one full UPDATE_EFFECT
  // store cascade per event; this caps it at one per frame. Discrete actions
  // (toggles, checkbox pins) keep calling updateParam directly so they land
  // in the store immediately.
  const updateParamRef = React.useRef(updateParam);
  updateParamRef.current = updateParam;
  const updateParamRaf = React.useCallback((key: string, value: any) => {
    const fn = updateParamRef.current;
    rafBatchRef.current[key] = { key, value };
    if (rafPendingRef.current) return;
    rafPendingRef.current = true;
    requestAnimationFrame(() => {
      rafPendingRef.current = false;
      const batch = rafBatchRef.current;
      rafBatchRef.current = {};
      for (const k of Object.keys(batch)) {
        fn(batch[k].key, batch[k].value);
      }
    });
  }, []);
  const rafPendingRef = React.useRef(false);
  const rafBatchRef = React.useRef<Record<string, { key: string; value: any }>>({});

  const getParam = useCallback((key: string, fallback: any) => {
    if (!params) return fallback;
    
    // First try nested path
    const keys = key.split(".");
    let value: any = params;
    for (const k of keys) {
      value = value?.[k];
      if (value === undefined) break;
    }
    if (value !== undefined) return value;
    
    // Fallback: try flat key
    return params[key] !== undefined ? params[key] : fallback;
  }, [params]);

  // --- FX toggle ---
  const handleToggleMute = useCallback(() => {
    updateParam("__muted", !isMuted);
  }, [isMuted, updateParam]);

  const resetBasicCorrection = () => {
    updateParam("basicCorrection", {
      enabled: true,
      inputLut: "none",
      whiteBalance: { temperature: 0, tint: 0, saturation: 100 },
      light: { exposure: 0, contrast: 0, highlights: 0, shadows: 0, whites: 0, blacks: 0 },
    });
    setRefreshKey(k => k + 1);
  };

  const resetCreative = () => {
    updateParam("creative", {
      enabled: true,
      look: "none",
      colorSpace: "rec709",
      intensity: 100,
      adjustments: { fadedFilm: 0, sharpen: 0, vibrance: 0, saturation: 0 },
      shadowTint: { r: 0, g: 0, b: 0 },
      highlightTint: { r: 0, g: 0, b: 0 },
      tintBalance: 0,
    });
    setRefreshKey(k => k + 1);
  };

  const resetCurves = () => {
    if (rafRef.current) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }
    pendingPointsRef.current = {};
    isDraggingRef.current = false;
    lastSyncRef.current = 0;
    setRgbCurvePoints({
      master: [],
      red: [],
      green: [],
      blue: [],
    });
    updateParam("curves", {
      enabled: true,
      rgbCurves: { 
        master: { enabled: true, points: [] },
        red: { enabled: true, points: [] },
        green: { enabled: true, points: [] },
        blue: { enabled: true, points: [] }
      },
      hueSatCurves: {
        hueVsSat: { enabled: true, points: [] },
        hueVsHue: { enabled: true, points: [] },
        hueVsLuma: { enabled: true, points: [] },
        lumaVsSat: { enabled: true, points: [] },
        satVsSat: { enabled: true, points: [] },
      },
    });
    setRefreshKey(k => k + 1);
  };

  const resetHueSatCurves = () => {
    if (rafRef.current) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }
    pendingPointsRef.current = {};
    isDraggingRef.current = false;
    lastSyncRef.current = 0;
    setHueSatCurvePoints({
      hueVsSat: [],
      hueVsHue: [],
      hueVsLuma: [],
      lumaVsSat: [],
      satVsSat: [],
    });
    updateParam("curves.hueSatCurves", {
      enabled: true,
      hueVsSat: { enabled: true, points: [] },
      hueVsHue: { enabled: true, points: [] },
      hueVsLuma: { enabled: true, points: [] },
      lumaVsSat: { enabled: true, points: [] },
      satVsSat: { enabled: true, points: [] },
    });
    setRefreshKey(k => k + 1);
  };

  const resetColorWheels = () => {
    updateParam("colorWheelsAndMatch", {
      enabled: true,
      comparisonView: false,
      faceDetection: false,
      midtones: { r: 0, g: 0, b: 0 },
      shadows: { r: 0, g: 0, b: 0 },
      highlights: { r: 0, g: 0, b: 0 },
      midtonesAmount: 0,
      shadowsAmount: 0,
      highlightsAmount: 0,
    });
    setRefreshKey(k => k + 1);
  };

  const resetHSLSecondary = () => {
    // FIXED: Use canonical nested schema matching lumetri-types.ts
    updateParam("hslSecondary", {
      enabled: true,
      key: {
        setColor: null,
        addColors: [],
        removeColors: [],
      },
      selector: {
        hueRange: { min: 0, max: 360 },
        saturationRange: { min: 0, max: 100 },
        lumaRange: { min: 0, max: 100 },
      },
      refine: { denoise: 0, blur: 0, feather: 2 },
      correction: {
        enabled: true,
        color: { r: 0, g: 0, b: 0 },
        temperature: 0,
        tint: 0,
        contrast: 0,
        sharpen: 0,
        saturation: 0,
        showMask: false,
        colorOrGray: "gray",
        invertMask: false,
      },
    });
    setRefreshKey(k => k + 1);
  };

  const resetVignette = () => {
    updateParam("vignette", {
      enabled: true,
      amount: 0,
      midpoint: 50,
      roundness: 0,
      feather: 50,
      invert: false,
    });
    setRefreshKey(k => k + 1);
  };

  return (
    <div className={cn("py-1", isMuted && "opacity-50")} key={refreshKey}>
      {/* Header */}
      <div className="flex items-center gap-1 px-1.5 py-1">
        <button
          onClick={() => setCollapsed(!collapsed)}
          title={collapsed ? "Expand effect" : "Collapse effect"}
          className="w-4 h-4 flex items-center justify-center rounded hover:bg-white/10 text-muted-foreground hover:text-foreground transition-colors shrink-0"
        >
          {collapsed ? (
            <ChevronRight className="w-3 h-3" />
          ) : (
            <ChevronDown className="w-3 h-3" />
          )}
        </button>

        {/* FX toggle */}
        <button
          onClick={handleToggleMute}
          className={cn(
            "text-[8px] font-bold px-1 py-0.5 rounded transition-colors shrink-0",
            isMuted
              ? "text-muted-foreground/40 line-through"
              : "text-foreground hover:text-white"
          )}
          title={isMuted ? "Enable Lumetri Color" : "Disable Lumetri Color"}
        >
          FX
        </button>

        <span className="text-[9px] font-medium flex-1 text-muted-foreground/90">Lumetri Color</span>

        {/* Menu (Remove) */}
        <div className="relative" ref={menuRef}>
          <button
            onClick={() => setMenuOpen(!menuOpen)}
            className="w-4 h-4 flex items-center justify-center text-muted-foreground/50 hover:text-white transition-colors shrink-0"
            title="Effect options"
          >
            <MoreHorizontal className="w-3 h-3" />
          </button>
          {menuOpen && (
            <div className="absolute right-0 top-5 z-50 bg-popover border border-border/40 rounded shadow-lg py-0.5 min-w-[100px]">
              <button
                onClick={() => { onRemove(); setMenuOpen(false); }}
                className="flex items-center gap-1.5 w-full px-2 py-1 text-[9px] text-red-400 hover:text-red-300 hover:bg-white/10 transition-colors"
              >
                <Trash2 className="w-2.5 h-2.5" /> Remove
              </button>
            </div>
          )}
        </div>
      </div>

      {!collapsed && (
      <>
      {/* BASIC CORRECTION */}
      <div className="border-b border-border/20">
        <div className="flex items-center gap-2 px-2 py-1.5">
          <Checkbox
            checked={getParam("basicCorrection.enabled", true)}
            onCheckedChange={(c) => updateParam("basicCorrection.enabled", !!c)}
            className="w-3.5 h-3.5"
          />
          <span className="text-[10px] font-medium flex-1">Basic Correction</span>
          <button onClick={resetBasicCorrection} className="text-muted-foreground hover:text-white"><RotateCcw className="w-3 h-3" /></button>
        </div>
        
        {getParam("basicCorrection.enabled", true) && (
          <div className="px-3 pb-2 space-y-1.5">
            <div className="flex items-center gap-2">
              <span className="text-[9px] text-muted-foreground w-16">Input LUT</span>
              <select value={getParam("basicCorrection.inputLut", "none")} onChange={(e) => updateParam("basicCorrection.inputLut", e.target.value)} className="flex-1 text-[9px] bg-background border border-border/40 rounded px-1 py-0.5">
                <option value="none">None</option>
                <option value="arri-logc">ARRI LogC</option>
                <option value="arri-logc2-rec709">ARRI LogC2 Rec.709</option>
                <option value="sony-slog">Sony S-Log</option>
                <option value="sony-slog2">Sony S-Log2</option>
                <option value="canon-clog">Canon C-Log</option>
                <option value="canon-clog3">Canon C-Log3</option>
                <option value="red-log">RED Log</option>
                <option value="red-log3g">RED Log3G</option>
                <option value="panasonic-vlog">Panasonic V-Log</option>
                <option value="fuji-flog">Fuji F-Log</option>
                <option value="dji-dlog">DJI D-Log</option>
              </select>
            </div>
            
            <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Color</div>
            <ControlRow label="Temperature" value={getParam("basicCorrection.whiteBalance.temperature", 0)} min={-100} max={100} onChange={(v) => updateParam("basicCorrection.whiteBalance.temperature", v)} onReset={() => { updateParam("basicCorrection.whiteBalance.temperature", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Tint" value={getParam("basicCorrection.whiteBalance.tint", 0)} min={-100} max={100} onChange={(v) => updateParam("basicCorrection.whiteBalance.tint", v)} onReset={() => { updateParam("basicCorrection.whiteBalance.tint", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Saturation" value={getParam("basicCorrection.whiteBalance.saturation", 100)} min={0} max={200} unit="%" onChange={(v) => updateParam("basicCorrection.whiteBalance.saturation", v)} onReset={() => { updateParam("basicCorrection.whiteBalance.saturation", 100); setRefreshKey(k => k + 1); }} />
            
            <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Light</div>
            <ControlRow label="Exposure" value={getParam("basicCorrection.light.exposure", 0)} min={-5} max={5} step={0.01} onChange={(v) => updateParam("basicCorrection.light.exposure", v)} onReset={() => { updateParam("basicCorrection.light.exposure", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Contrast" value={getParam("basicCorrection.light.contrast", 0)} min={-100} max={100} onChange={(v) => updateParam("basicCorrection.light.contrast", v)} onReset={() => { updateParam("basicCorrection.light.contrast", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Highlights" value={getParam("basicCorrection.light.highlights", 0)} min={-100} max={100} onChange={(v) => updateParam("basicCorrection.light.highlights", v)} onReset={() => { updateParam("basicCorrection.light.highlights", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Shadows" value={getParam("basicCorrection.light.shadows", 0)} min={-100} max={100} onChange={(v) => updateParam("basicCorrection.light.shadows", v)} onReset={() => { updateParam("basicCorrection.light.shadows", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Whites" value={getParam("basicCorrection.light.whites", 0)} min={-100} max={100} onChange={(v) => updateParam("basicCorrection.light.whites", v)} onReset={() => { updateParam("basicCorrection.light.whites", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Blacks" value={getParam("basicCorrection.light.blacks", 0)} min={-100} max={100} onChange={(v) => updateParam("basicCorrection.light.blacks", v)} onReset={() => { updateParam("basicCorrection.light.blacks", 0); setRefreshKey(k => k + 1); }} />
          </div>
        )}
      </div>

      {/* CREATIVE */}
      <div className="border-b border-border/20">
        <div className="flex items-center gap-2 px-2 py-1.5">
          <Checkbox checked={getParam("creative.enabled", true)} onCheckedChange={(c) => updateParam("creative.enabled", !!c)} className="w-3.5 h-3.5" />
          <span className="text-[10px] font-medium flex-1">Creative</span>
          <button onClick={resetCreative} className="text-muted-foreground hover:text-white"><RotateCcw className="w-3 h-3" /></button>
        </div>
        
        {getParam("creative.enabled", true) && (
          <div className="px-3 pb-2 space-y-1.5">
            <div className="flex items-center gap-2">
              <span className="text-[9px] text-muted-foreground w-16">Look</span>
              <select value={getParam("creative.look", "none")} onChange={(e) => updateParam("creative.look", e.target.value)} className="flex-1 text-[9px] bg-background border border-border/40 rounded px-1 py-0.5">
                <option value="none">None</option>
                <option value="cinematic">Cinematic</option>
                <option value="vintage">Vintage</option>
                <option value="bw">B&W</option>
                <option value="vibrant">Vibrant</option>
                <option value="muted">Muted</option>
                <option value="film">Film</option>
                <option value="warm">Warm</option>
                <option value="cool">Cool</option>
                <option value="high-contrast">High Contrast</option>
                <option value="faded">Faded</option>
              </select>
            </div>
            
            <div className="flex items-center gap-2 mt-2">
              <span className="text-[9px] text-muted-foreground w-16">Color Space</span>
              <select value={getParam("creative.colorSpace", "rec709")} onChange={(e) => updateParam("creative.colorSpace", e.target.value)} className="flex-1 text-[9px] bg-background border border-border/40 rounded px-1 py-0.5">
                <option value="rec709">Rec.709</option>
                <option value="rec2020">Rec.2020</option>
                <option value="p3-dci">P3 DCI</option>
                <option value="p3-d65">P3 D65</option>
                <option value="srgb">sRGB</option>
              </select>
            </div>
            
            <ControlRow label="Intensity" value={getParam("creative.intensity", 100)} min={0} max={100} unit="%" onChange={(v) => updateParam("creative.intensity", v)} onReset={() => { updateParam("creative.intensity", 100); setRefreshKey(k => k + 1); }} />
            
            <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Adjustments</div>
            <ControlRow label="Faded Film" value={getParam("creative.adjustments.fadedFilm", 0)} min={0} max={100} onChange={(v) => updateParam("creative.adjustments.fadedFilm", v)} onReset={() => { updateParam("creative.adjustments.fadedFilm", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Sharpen" value={getParam("creative.adjustments.sharpen", 0)} min={0} max={100} onChange={(v) => updateParam("creative.adjustments.sharpen", v)} onReset={() => { updateParam("creative.adjustments.sharpen", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Vibrance" value={getParam("creative.adjustments.vibrance", 0)} min={-100} max={100} onChange={(v) => updateParam("creative.adjustments.vibrance", v)} onReset={() => { updateParam("creative.adjustments.vibrance", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Saturation" value={getParam("creative.adjustments.saturation", 0)} min={-100} max={100} onChange={(v) => updateParam("creative.adjustments.saturation", v)} onReset={() => { updateParam("creative.adjustments.saturation", 0); setRefreshKey(k => k + 1); }} />
            
            <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Tint</div>
            <div className="flex items-center gap-2">
              <ColorWheel value={getParam("creative.shadowTint", { r: 0, g: 0, b: 0 })} onChange={(c) => updateParam("creative.shadowTint", c)} outerRing ringRotation={180} />
              <ColorWheel value={getParam("creative.highlightTint", { r: 0, g: 0, b: 0 })} onChange={(c) => updateParam("creative.highlightTint", c)} outerRing ringRotation={180} />
            </div>
            <ControlRow label="Tint Balance" value={getParam("creative.tintBalance", 0)} min={-100} max={100} onChange={(v) => updateParam("creative.tintBalance", v)} onReset={() => { updateParam("creative.tintBalance", 0); setRefreshKey(k => k + 1); }} />
          </div>
        )}
      </div>

      {/* CURVES - Two collapsible sub-sections: RGB Curves and Hue Saturation Curves */}
      <div className="border-b border-border/20">
        <div className="flex items-center gap-2 px-2 py-1.5">
          <Checkbox checked={getParam("curves.enabled", true)} onCheckedChange={(c) => updateParam("curves.enabled", !!c)} className="w-3.5 h-3.5" />
          <span className="text-[10px] font-medium flex-1">Curves</span>
          <button onClick={resetCurves} className="text-muted-foreground hover:text-white"><RotateCcw className="w-3 h-3" /></button>
        </div>
        
        {getParam("curves.enabled", true) && (
          <div className="px-3 pb-2 space-y-2">
            {/* RGB Curves sub-section */}
            <div className="border border-border/30 rounded p-2">
              <div className="flex items-center gap-2 mb-2">
                <Checkbox 
                  checked={getParam("curves.rgbCurves.enabled", true)} 
                  onCheckedChange={(c) => updateParam("curves.rgbCurves.enabled", !!c)} 
                  className="w-3 h-3" 
                />
                <span className="text-[9px] font-medium">RGB Curves</span>
              </div>
              
              {getParam("curves.rgbCurves.enabled", true) && (
                <div>
                  {/* Channel selector dots - Master, Red, Green, Blue */}
                  <div className="flex items-center gap-2 mb-2">
                    {["master", "red", "green", "blue"].map((channel) => (
                      <button
                        key={channel}
                        onClick={() => {
                          setActiveChannel(channel);
                          updateParam("curves.activeChannel", channel);
                        }}
                        className={cn(
                          "w-5 h-5 rounded-full text-[8px] flex items-center justify-center transition-[color,background-color,border-color]",
                          activeChannel === channel
                            ? channel === "master" ? "bg-white text-black" : channel === "red" ? "bg-red-500 text-white" : channel === "green" ? "bg-green-500 text-white" : "bg-blue-500 text-white"
                            : "bg-muted/30 text-muted-foreground hover:bg-muted/50"
                        )}
                      >
                        {channel === "master" ? "M" : channel[0].toUpperCase()}
                      </button>
                    ))}
                  </div>
                  
                  {/* RGB Curve Graph */}
                  <CurveGraph
                    points={rgbCurvePoints[activeChannel] || []}
                    strokeColor={activeChannel === "master" ? "white" : activeChannel}
                    isIdentityDiagonal={true}
                    showCenterLine={false}
                    onAddPoint={(x, y) => {
                      const current = rgbCurvePoints[activeChannel] || [];
                      if (x <= 2 || x >= 253) {
                        const existingEdgePoint = current.find((p: any) => Math.abs(p.x - x) < 5);
                        if (existingEdgePoint) return;
                      } else {
                        const closePoint = current.find((p: any) => Math.abs(p.x - x) < 12 && Math.abs(p.y - y) < 12);
                        if (closePoint) return;
                      }
                      const newPoints = [...current, { x, y }];
                      const updatedPoints = { ...rgbCurvePoints, [activeChannel]: newPoints };
                      setRgbCurvePoints(updatedPoints);
                      updateParam(`curves.rgbCurves.${activeChannel}.points`, newPoints);
                    }}
                    onClear={() => {
                      const updatedPoints = { ...rgbCurvePoints, [activeChannel]: [] };
                      setRgbCurvePoints(updatedPoints);
                      updateParam(`curves.rgbCurves.${activeChannel}.points`, []);
                    }}
                    onRemovePoint={(i) => {
                      const current = rgbCurvePoints[activeChannel] || [];
                      if (i >= 0 && i < current.length) {
                        const newPoints = current.filter((_: any, idx: number) => idx !== i);
                        const updatedPoints = { ...rgbCurvePoints, [activeChannel]: newPoints };
                        setRgbCurvePoints(updatedPoints);
                        updateParam(`curves.rgbCurves.${activeChannel}.points`, newPoints);
                      }
                    }}
                    onMovePoint={(i, x, y) => {
                      // Local-only update for smooth UI + RAF-throttled sync
                      const current = rgbCurvePoints[activeChannel] || [];
                      if (i < 0 || i >= current.length) return;
                      const newPoints = [...current];
                      newPoints[i] = { ...newPoints[i], x, y };
                      const updatedPoints = { ...rgbCurvePoints, [activeChannel]: newPoints };
                      setRgbCurvePoints(updatedPoints);
                      
                      // Update latest ref (never stale)
                      latestRgbPointsRef.current = { ...latestRgbPointsRef.current, [activeChannel]: newPoints };
                      
                      // Start RAF loop if not running
                      if (!isDraggingRef.current) {
                        isDraggingRef.current = true;
                        lastSyncRef.current = performance.now();
                        if (!rafRef.current) {
                          rafRef.current = requestAnimationFrame(rafLoop);
                        }
                      }
                      // Queue pending update
                      pendingPointsRef.current[`curves.rgbCurves.${activeChannel}.points`] = newPoints;
                    }}
                    onDragEnd={(i, x, y) => {
                      // Stop RAF and use LATEST REF not React state
                      isDraggingRef.current = false;
                      if (rafRef.current) {
                        cancelAnimationFrame(rafRef.current);
                        rafRef.current = null;
                      }
                      // Use latestRgbPointsRef.current not rgbCurvePoints!
                      const finalPoints = latestRgbPointsRef.current[activeChannel];
                      if (finalPoints) {
                        updateParam(`curves.rgbCurves.${activeChannel}.points`, finalPoints);
                      }
                    }}
                    height={200}
                  />
                </div>
              )}
            </div>
            
            {/* Hue Saturation Curves sub-section - 5 separate curves */}
            <div className="border border-border/30 rounded p-2">
              <div className="flex items-center gap-2 mb-2">
                <Checkbox 
                  checked={getParam("curves.hueSatCurves.enabled", true)} 
                  onCheckedChange={(c) => updateParam("curves.hueSatCurves.enabled", !!c)} 
                  className="w-3 h-3" 
                />
                <span className="text-[9px] font-medium flex-1">Hue Saturation Curves</span>
                <button onClick={resetHueSatCurves} className="text-muted-foreground hover:text-white">
                  <RotateCcw className="w-3 h-3" />
                </button>
              </div>
              
              {getParam("curves.hueSatCurves.enabled", true) && (
                <div className="space-y-2">
                  {[
                    { key: "hueVsSat", label: "Hue vs Sat", color: "#22c55e", isHueBased: true },
                    { key: "hueVsHue", label: "Hue vs Hue", color: "#eab308", isHueBased: true },
                    { key: "hueVsLuma", label: "Hue vs Luma", color: "#8b5cf6", isHueBased: true },
                    { key: "lumaVsSat", label: "Luma vs Sat", color: "white", isHueBased: false },
                    { key: "satVsSat", label: "Sat vs Sat", color: "white", isHueBased: false },
                  ].map((curve) => (
                    <div key={curve.key}>
                      <div className="flex items-center justify-between mb-1">
                        <div className="flex items-center gap-1">
                          <span className="text-[8px] text-muted-foreground">{curve.label}</span>
                          {curve.isHueBased && (
                            <button 
                              onClick={async () => {
                                if (!('EyeDropper' in window)) { alert('Use Chrome/Edge'); return; }
                                try {
                                  const eyeDropper = new (window as any).EyeDropper();
                                  const result = await eyeDropper.open();
                                  const hex = (result.sRGBHex || '#ff0000').replace('#', '');
                                  const r = parseInt(hex.slice(0, 2), 16);
                                  const g = parseInt(hex.slice(2, 4), 16);
                                  const b = parseInt(hex.slice(4, 6), 16);
                                  const max = Math.max(r, g, b), min = Math.min(r, g, b);
                                  let h = 0, s = 0, l = (max + min) / 2 / 255 * 100;
                                  if (max !== min) {
                                    const d = (max - min) / 255;
                                    s = l > 50 ? d / (2 - max / 255 - min / 255) * 100 : d / (max + min) / 255 * 100;
                                    if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) * 60;
                                    else if (max === g) h = ((b - r) / d + 2) * 60;
                                    else h = ((r - g) / d + 4) * 60;
                                  }
                                  const curveData = getParam(`curves.hueSatCurves.${curve.key}`, { enabled: true, points: [] }) as any;
                                  const current = curveData?.points || [];
                                  const newPoints = [...current, { x: Math.round((h / 360) * 255), y: 128 }].sort((a: any, b: any) => a.x - b.x);
                                  updateParam(`curves.hueSatCurves.${curve.key}`, { enabled: true, points: newPoints });
                                } catch {}
                              }}
                              className="text-muted-foreground/50 hover:text-white"
                              title="Pick color from screen"
                            >
                              <Pipette className="w-2.5 h-2.5" />
                            </button>
                          )}
                          <button 
                            onClick={() => {
                              const updatedPoints = { ...hueSatCurvePoints, [curve.key]: [] };
                              setHueSatCurvePoints(updatedPoints);
                              updateParam(`curves.hueSatCurves.${curve.key}`, { enabled: true, points: [] });
                            }}
                            className="text-muted-foreground/50 hover:text-white"
                            title="Reset curve"
                          >
                            <RotateCcw className="w-2.5 h-2.5" />
                          </button>
                          {!curve.isHueBased && (
                            <button 
                              onClick={(e) => {
                                // 3-point picker: click on curve area to add kernel
                                const rect = (e.target as HTMLElement).closest('.cursor-crosshair')?.getBoundingClientRect();
                                if (rect) {
                                  // Calculate center Y from click position
                                  const clickY = 1 - ((e.clientY - rect.top) / rect.height);
                                  const centerY = Math.max(0, Math.min(1, clickY));
                                  
                                  // Get existing points
                                  const curveData = getParam(`curves.hueSatCurves.${curve.key}`, { points: [] }) as any;
                                  const currentPoints = curveData?.points || [];
                                  
                                  // Create 3-point kernel
                                  const kernel = createThreePointKernel(centerY, 0.125, 0.5);
                                  
                                  // Merge with existing points
                                  const normalized = normalizeUIPoints(currentPoints);
                                  const merged = insertKernel(normalized, kernel);
                                  const finalPoints = denormalizeToUI(merged);
                                  
                                  updateParam(`curves.hueSatCurves.${curve.key}`, { enabled: true, points: finalPoints });
                                }
                              }}
                              className="text-muted-foreground/50 hover:text-white"
                              title="Add 3-point kernel (click on curve)"
                            >
                              <Plus className="w-2.5 h-2.5" />
                            </button>
                          )}
                        </div>
                        <div className="text-[6px] text-muted-foreground/50">
                          {curve.isHueBased 
                            ? "← Hue (0-360°) →" 
                            : curve.key === 'lumaVsSat' 
                              ? "← Luma →" 
                              : "← Input →"}
                        </div>
                      </div>
                      {curve.isHueBased ? (
                        <HueSatCurveGraph
                          curveType={curve.key as any}
                          points={hueSatCurvePoints[curve.key] || []}
                          strokeColor={curve.color}
                          onAddPoint={(x, y) => {
                            const current = hueSatCurvePoints[curve.key] || [];
                            const closePoint = current.find((p: any) => Math.abs(p.x - x) < 15 && Math.abs(p.y - y) < 15);
                            if (closePoint) return;
                            // 3-point kernel for hueVsSat and hueVsHue, single point for hueVsLuma
                            const isHueVsLuma = curve.key === 'hueVsLuma';
                            let newPoints;
                            if (!isHueVsLuma) {
                              const kernelWidth = 32;
                              const leftX = Math.max(0, x - kernelWidth);
                              const rightX = Math.min(255, x + kernelWidth);
                              newPoints = [...current, { x: leftX, y: 128 }, { x, y }, { x: rightX, y: 128 }];
                            } else {
                              newPoints = [...current, { x, y }];
                            }
                            const updatedPoints = { ...hueSatCurvePoints, [curve.key]: newPoints };
                            setHueSatCurvePoints(updatedPoints);
                            updateParam(`curves.hueSatCurves.${curve.key}`, { enabled: true, points: newPoints });
                          }}
                          onClear={() => {
                            const updatedPoints = { ...hueSatCurvePoints, [curve.key]: [] };
                            setHueSatCurvePoints(updatedPoints);
                            updateParam(`curves.hueSatCurves.${curve.key}.points`, []);
                          }}
                          onRemovePoint={(i) => {
                            const current = hueSatCurvePoints[curve.key] || [];
                            if (i >= 0 && i < current.length) {
                              const newPoints = current.filter((_: any, idx: number) => idx !== i);
                              const updatedPoints = { ...hueSatCurvePoints, [curve.key]: newPoints };
                              setHueSatCurvePoints(updatedPoints);
                              updateParam(`curves.hueSatCurves.${curve.key}.points`, newPoints);
                            }
                          }}
                          onMovePoint={(i, x, y) => {
                            // Local-only update for smooth UI + RAF-throttled sync
                            const current = hueSatCurvePoints[curve.key] || [];
                            const newPoints = [...current];
                            newPoints[i] = { ...newPoints[i], x, y };
                            const updatedPoints = { ...hueSatCurvePoints, [curve.key]: newPoints };
                            setHueSatCurvePoints(updatedPoints);
                            
                            // Update latest ref
                            latestHueSatPointsRef.current = { ...latestHueSatPointsRef.current, [curve.key]: newPoints };
                            
                            // Start RAF loop if not running
                            if (!isDraggingRef.current) {
                              isDraggingRef.current = true;
                              lastSyncRef.current = performance.now();
                              if (!rafRef.current) {
                                rafRef.current = requestAnimationFrame(rafLoop);
                              }
                            }
                            // Queue pending update
                            pendingPointsRef.current[`curves.hueSatCurves.${curve.key}.points`] = newPoints;
                          }}
                          onDragEnd={(i, x, y) => {
                            // Stop RAF and use LATEST REF not React state
                            isDraggingRef.current = false;
                            if (rafRef.current) {
                              cancelAnimationFrame(rafRef.current);
                              rafRef.current = null;
                            }
                            // Use latestHueSatPointsRef.current not hueSatCurvePoints!
                            const finalPoints = latestHueSatPointsRef.current[curve.key];
                            if (finalPoints) {
                              updateParam(`curves.hueSatCurves.${curve.key}.points`, finalPoints);
                            }
                          }}
                          height={200}
                        />
) : (
                        <CurveGraph
                          points={hueSatCurvePoints[curve.key] || []}
                          strokeColor={curve.color}
                          showCenterLine={true}
                          onAddPoint={(x, y) => {
                            const current = hueSatCurvePoints[curve.key] || [];
                            if (x <= 2 || x >= 253) {
                              const existingEdgePoint = current.find((p: any) => Math.abs(p.x - x) < 5);
                              if (existingEdgePoint) return;
                            } else {
                              const closePoint = current.find((p: any) => Math.abs(p.x - x) < 12 && Math.abs(p.y - y) < 12);
                              if (closePoint) return;
                            }
                            // 3-point kernel for Luma vs Sat and Sat vs Sat - ADD to existing
                            const kernelWidth = 32;
                            const leftX = Math.max(0, x - kernelWidth);
                            const rightX = Math.min(255, x + kernelWidth);
                            const newPoints = [...current, { x: leftX, y: 128 }, { x, y }, { x: rightX, y: 128 }];
                            const updatedPoints = { ...hueSatCurvePoints, [curve.key]: newPoints };
                            setHueSatCurvePoints(updatedPoints);
                            updateParam(`curves.hueSatCurves.${curve.key}`, { enabled: true, points: newPoints });
                          }}
                          onClear={() => {
                            const updatedPoints = { ...hueSatCurvePoints, [curve.key]: [] };
                            setHueSatCurvePoints(updatedPoints);
                            updateParam(`curves.hueSatCurves.${curve.key}.points`, []);
                          }}
                          onRemovePoint={(i) => {
                            const current = hueSatCurvePoints[curve.key] || [];
                            if (i >= 0 && i < current.length) {
                              const newPoints = current.filter((_: any, idx: number) => idx !== i);
                              const updatedPoints = { ...hueSatCurvePoints, [curve.key]: newPoints };
                              setHueSatCurvePoints(updatedPoints);
                              updateParam(`curves.hueSatCurves.${curve.key}.points`, newPoints);
                            }
                          }}
                          onMovePoint={(i, x, y) => {
                            // Local-only update for smooth UI + RAF-throttled sync
                            const current = hueSatCurvePoints[curve.key] || [];
                            const newPoints = [...current];
                            newPoints[i] = { x, y };
                            const updatedPoints = { ...hueSatCurvePoints, [curve.key]: newPoints };
                            setHueSatCurvePoints(updatedPoints);
                            
                            // Update latest ref
                            latestHueSatPointsRef.current = { ...latestHueSatPointsRef.current, [curve.key]: newPoints };
                            
                            // Start RAF loop if not running
                            if (!isDraggingRef.current) {
                              isDraggingRef.current = true;
                              lastSyncRef.current = performance.now();
                              if (!rafRef.current) {
                                rafRef.current = requestAnimationFrame(rafLoop);
                              }
                            }
                            // Queue pending update
                            pendingPointsRef.current[`curves.hueSatCurves.${curve.key}.points`] = newPoints;
                          }}
                          onDragEnd={(i, x, y) => {
                            // Stop RAF and use LATEST REF not React state
                            isDraggingRef.current = false;
                            if (rafRef.current) {
                              cancelAnimationFrame(rafRef.current);
                              rafRef.current = null;
                            }
                            // Use latestHueSatPointsRef.current not hueSatCurvePoints!
                            const finalPoints = latestHueSatPointsRef.current[curve.key];
                            if (finalPoints) {
                              updateParam(`curves.hueSatCurves.${curve.key}.points`, finalPoints);
                            }
                          }}
                          height={200}
                        />
                      )}
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}
      </div>

      {/* COLOR WHEELS & MATCH - Triangle layout */}
      <div className="border-b border-border/20">
        <div className="flex items-center gap-2 px-2 py-1.5">
          <Checkbox checked={getParam("colorWheelsAndMatch.enabled", true)} onCheckedChange={(c) => updateParam("colorWheelsAndMatch.enabled", !!c)} className="w-3.5 h-3.5" />
          <span className="text-[10px] font-medium flex-1">Color Wheels</span>
          <button onClick={resetColorWheels} className="text-muted-foreground hover:text-white"><RotateCcw className="w-3 h-3" /></button>
        </div>
        
        {getParam("colorWheelsAndMatch.enabled", true) && (
          <div className="px-3 pb-2 space-y-2">
            {/* Match controls */}
            <div className="text-[8px] text-muted-foreground font-medium mb-1">Match</div>
            <div className="flex flex-wrap items-center gap-2 mb-2">
              <label className="flex items-center gap-1.5 text-[9px] text-muted-foreground">
                <input type="checkbox" checked={getParam("colorWheelsAndMatch.comparisonView", false)} onChange={(e) => updateParam("colorWheelsAndMatch.comparisonView", e.target.checked)} className="w-3 h-3" />
                Comparison View
              </label>
              <label className="flex items-center gap-1.5 text-[9px] text-muted-foreground">
                <input type="checkbox" checked={getParam("colorWheelsAndMatch.faceDetection", false)} onChange={(e) => updateParam("colorWheelsAndMatch.faceDetection", e.target.checked)} className="w-3 h-3" />
                Face Detection
              </label>
            </div>
            <button className="text-[9px] px-3 py-1 bg-primary/80 text-white rounded hover:bg-primary mb-3">Apply Match</button>
            
            <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Color Wheels</div>
            <div className="space-y-3">
              {/* Shadows */}
              <div className="flex items-stretch justify-center gap-2">
                <div className="flex flex-col items-center">
                  <span className="text-[8px] text-muted-foreground mb-1">Shadows</span>
                  <ColorWheel
                    value={shadowBase}
                    onChange={(c) => {
                      setShadowBase(c);
                      const amt = getParam("colorWheelsAndMatch.shadowsAmount", 0);
                      const scale = amt / 100;
                      updateParam("colorWheelsAndMatch.shadows", {
                        r: Math.round(c.r * scale),
                        g: Math.round(c.g * scale),
                        b: Math.round(c.b * scale),
                      });
                    }}
                    size={80}
                    outerRing
                  />
                </div>
                <div className="h-[80px] w-[20px]">
                  <AmountSlider
                    value={getParam("colorWheelsAndMatch.shadowsAmount", 0)}
                    onChange={(v) => {
                      updateParam("colorWheelsAndMatch.shadowsAmount", v);
                      const scale = v / 100;
                      updateParam("colorWheelsAndMatch.shadows", {
                        r: Math.round(shadowBase.r * scale),
                        g: Math.round(shadowBase.g * scale),
                        b: Math.round(shadowBase.b * scale),
                      });
                    }}
                    ariaLabel="Shadows amount"
                    vertical
                  />
                </div>
              </div>
              
              {/* Midtones */}
              <div className="flex items-stretch justify-center gap-2">
                <div className="flex flex-col items-center">
                  <span className="text-[8px] text-muted-foreground mb-1">Midtones</span>
                  <ColorWheel
                    value={midtoneBase}
                    onChange={(c) => {
                      setMidtoneBase(c);
                      const amt = getParam("colorWheelsAndMatch.midtonesAmount", 0);
                      const scale = amt / 100;
                      updateParam("colorWheelsAndMatch.midtones", {
                        r: Math.round(c.r * scale),
                        g: Math.round(c.g * scale),
                        b: Math.round(c.b * scale),
                      });
                    }}
                    size={80}
                    outerRing
                  />
                </div>
                <div className="h-[80px] w-[20px]">
                  <AmountSlider
                    value={getParam("colorWheelsAndMatch.midtonesAmount", 0)}
                    onChange={(v) => {
                      updateParam("colorWheelsAndMatch.midtonesAmount", v);
                      const scale = v / 100;
                      updateParam("colorWheelsAndMatch.midtones", {
                        r: Math.round(midtoneBase.r * scale),
                        g: Math.round(midtoneBase.g * scale),
                        b: Math.round(midtoneBase.b * scale),
                      });
                    }}
                    ariaLabel="Midtones amount"
                    vertical
                  />
                </div>
              </div>

              {/* Highlights */}
              <div className="flex items-stretch justify-center gap-2">
                <div className="flex flex-col items-center">
                  <span className="text-[8px] text-muted-foreground mb-1">Highlights</span>
                  <ColorWheel
                    value={highlightBase}
                    onChange={(c) => {
                      setHighlightBase(c);
                      const amt = getParam("colorWheelsAndMatch.highlightsAmount", 0);
                      const scale = amt / 100;
                      updateParam("colorWheelsAndMatch.highlights", {
                        r: Math.round(c.r * scale),
                        g: Math.round(c.g * scale),
                        b: Math.round(c.b * scale),
                      });
                    }}
                    size={80}
                    outerRing
                  />
                </div>
                <div className="h-[80px] w-[20px]">
                  <AmountSlider
                    value={getParam("colorWheelsAndMatch.highlightsAmount", 0)}
                    onChange={(v) => {
                      updateParam("colorWheelsAndMatch.highlightsAmount", v);
                      const scale = v / 100;
                      updateParam("colorWheelsAndMatch.highlights", {
                        r: Math.round(highlightBase.r * scale),
                        g: Math.round(highlightBase.g * scale),
                        b: Math.round(highlightBase.b * scale),
                      });
                    }}
                    ariaLabel="Highlights amount"
                    vertical
                  />
                </div>
              </div>
            </div>
          </div>
        )}
      </div>

      {/* HSL SECONDARY - Key, H/S/L bars, Mask preview, Refine, Correction */}
      <div className="border-b border-border/20">
        <div className="flex items-center gap-2 px-2 py-1.5">
          <Checkbox checked={getParam("hslSecondary.enabled", true)} onCheckedChange={(c) => updateParam("hslSecondary.enabled", !!c)} className="w-3.5 h-3.5" />
          <span className="text-[10px] font-medium flex-1">HSL Secondary</span>
          <button onClick={resetHSLSecondary} className="text-muted-foreground hover:text-white"><RotateCcw className="w-3 h-3" /></button>
        </div>
        
        {getParam("hslSecondary.enabled", true) && (
          <div className="px-3 pb-2 space-y-2">
            {/* Key - Set/Add/Remove eyedropper buttons. Clicking activates the eyedropper;
                the next click on the preview samples the pixel and dispatches the H/S/L range. */}
            <div className="text-[8px] text-muted-foreground font-medium mb-1">Key</div>
            <div className="flex gap-1 mb-2">
              <button
                onClick={() => {
                  if (hslEyedropper.active && hslEyedropper.mode === "set") {
                    hslEyedropper.cancel();
                    return;
                  }
                  hslEyedropper.activate("set", { clipId, effectId: (effect as any).id });
                }}
                className={cn(
                  "flex items-center gap-1 px-2 py-1 rounded text-[8px] hover:bg-muted/50",
                  hslEyedropper.active && hslEyedropper.mode === "set"
                    ? "bg-primary text-white"
                    : "bg-muted/30",
                )}
                title="Click then click the preview to sample a color and replace the key"
              >
                <Pipette className="w-3 h-3" /> Set
              </button>
              <button
                onClick={() => {
                  if (hslEyedropper.active && hslEyedropper.mode === "add") {
                    hslEyedropper.cancel();
                    return;
                  }
                  hslEyedropper.activate("add", { clipId, effectId: (effect as any).id });
                }}
                className={cn(
                  "px-2 py-1 rounded text-[8px] hover:bg-muted/50",
                  hslEyedropper.active && hslEyedropper.mode === "add"
                    ? "bg-emerald-500 text-white"
                    : "bg-muted/30",
                )}
                title="Click then click the preview to widen the key to include this color"
              >
                Add
              </button>
              <button
                onClick={() => {
                  if (hslEyedropper.active && hslEyedropper.mode === "remove") {
                    hslEyedropper.cancel();
                    return;
                  }
                  hslEyedropper.activate("remove", { clipId, effectId: (effect as any).id });
                }}
                className={cn(
                  "px-2 py-1 rounded text-[8px] hover:bg-muted/50",
                  hslEyedropper.active && hslEyedropper.mode === "remove"
                    ? "bg-rose-500 text-white"
                    : "bg-muted/30",
                )}
                title="Click then click the preview to exclude this color from the key"
              >
                Remove
              </button>
            </div>
            {hslEyedropper.active && (
              <div className="text-[8px] text-amber-400 mb-1.5">
                Click the preview to {hslEyedropper.mode === "set" ? "set" : hslEyedropper.mode === "add" ? "add to" : "remove from"} the key. Press Esc to cancel.
              </div>
            )}
            
            {/* H/S/L Range bars - FIXED: wrong paths -> selector.hueRange, selector.saturationRange, selector.lumaRange */}
            <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">HSL Range</div>
<div className="flex items-center gap-2 mt-2 mb-1">
              <span className="text-[8px] text-muted-foreground font-medium flex-1">HSL Range</span>
              {/* Mask status pill: tells the user at a glance whether the
                  mask preview is on, which mode is active, and whether
                  Invert is engaged. Replaces the silent "nothing happens"
                  state when the user has HSL enabled but the mask is off. */}
              {(() => {
                const showMask = getParam("hslSecondary.correction.showMask", true);
                const mode = getParam("hslSecondary.correction.colorOrGray", "gray");
                const invert = getParam("hslSecondary.correction.invertMask", false);
                const enabled = getParam("hslSecondary.enabled", true);
                if (!enabled) return null;
                const modeLabel = mode === "colored" ? "Colored" : mode === "color" ? "Color" : "Gray";
                const bg = showMask ? "bg-emerald-600" : "bg-zinc-600";
                return (
                  <span
                    className={`text-[8px] px-1.5 py-0.5 rounded ${bg} text-white font-medium`}
                    title={showMask
                      ? "Mask preview visible. Invert is " + (invert ? "ON." : "off.")
                      : "Mask preview hidden. Tick 'Show Mask' to see isolation."}
                  >
                    {showMask ? `Mask: ${modeLabel}${invert ? " (inverted)" : ""}` : "Mask: hidden"}
                  </span>
                );
              })()}
              {/* Current key color swatch – shows the most recently picked
                  setColor / first addColor so the user can see at a glance
                  what color the key is centered on. */}
              {(() => {
                const setColor = getParam("hslSecondary.key.setColor", null);
                const addColors: string[] = getParam("hslSecondary.key.addColors", []) || [];
                const swatch = setColor ?? addColors[addColors.length - 1] ?? null;
                if (!swatch) return null;
                return (
                  <div className="flex items-center gap-1">
                    <div
                      style={{
                        width: 12,
                        height: 12,
                        borderRadius: 2,
                        border: "1px solid rgba(255,255,255,0.4)",
                        background: swatch,
                      }}
                      title={`Current key color: ${swatch}`}
                    />
                    <span className="text-[8px] text-muted-foreground font-mono">{swatch}</span>
                  </div>
                );
              })()}
            </div>
            <RangeSlider label="H" min={0} max={360} valueMin={getParam("hslSecondary.selector.hueRange.min", 0)} valueMax={getParam("hslSecondary.selector.hueRange.max", 360)} onChange={(min, max) => updateParam("hslSecondary.selector.hueRange", { min, max })} gradient="hue" onDoubleClickReset={() => updateParam("hslSecondary.selector.hueRange", { min: 0, max: 360 })} />
            <RangeSlider label="S" min={0} max={100} valueMin={getParam("hslSecondary.selector.saturationRange.min", 0)} valueMax={getParam("hslSecondary.selector.saturationRange.max", 100)} onChange={(min, max) => updateParam("hslSecondary.selector.saturationRange", { min, max })} gradient="saturation" saturationHue={getParam("hslSecondary.selector.hueRange.min", 0)} onDoubleClickReset={() => updateParam("hslSecondary.selector.saturationRange", { min: 0, max: 100 })} />
            <RangeSlider label="L" min={0} max={100} valueMin={getParam("hslSecondary.selector.lumaRange.min", 0)} valueMax={getParam("hslSecondary.selector.lumaRange.max", 100)} onChange={(min, max) => updateParam("hslSecondary.selector.lumaRange", { min, max })} gradient="luma" onDoubleClickReset={() => updateParam("hslSecondary.selector.lumaRange", { min: 0, max: 100 })} />
            
            {/* Mask preview controls - FIXED: showMask, colorOrGray, invertMask under correction */}
            <div className="flex flex-wrap items-center gap-2 mt-2">
              <label className="flex items-center gap-1.5 text-[9px] text-muted-foreground">
                <input type="checkbox" checked={getParam("hslSecondary.correction.showMask", true)} onChange={(e) => updateParam("hslSecondary.correction.showMask", e.target.checked)} className="w-3 h-3" />
                Show Mask
              </label>
              <select value={getParam("hslSecondary.correction.colorOrGray", "gray")} onChange={(e) => updateParam("hslSecondary.correction.colorOrGray", e.target.value)} className="text-[9px] bg-background border border-border/40 rounded px-1 py-0.5">
                <option value="color">Color</option>
                <option value="gray">Gray</option>
                <option value="colored">Colored</option>
              </select>
              <label className="flex items-center gap-1.5 text-[9px] text-muted-foreground">
                <input type="checkbox" checked={getParam("hslSecondary.correction.invertMask", false)} onChange={(e) => updateParam("hslSecondary.correction.invertMask", e.target.checked)} className="w-3 h-3" />
                Invert
              </label>
              <button onClick={resetHSLSecondary} className="text-[8px] text-muted-foreground hover:text-white">Reset</button>
            </div>
            
            {/* Refine */}
            <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Refine</div>
            <ControlRow label="Denoise" value={getParam("hslSecondary.refine.denoise", 0)} min={0} max={100} onChange={(v) => updateParam("hslSecondary.refine.denoise", v)} onReset={() => { updateParam("hslSecondary.refine.denoise", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Blur" value={getParam("hslSecondary.refine.blur", 0)} min={0} max={100} onChange={(v) => updateParam("hslSecondary.refine.blur", v)} onReset={() => { updateParam("hslSecondary.refine.blur", 0); setRefreshKey(k => k + 1); }} />
            {/* Feather = % of the key range width. Default 2 is what the
                renderers used to hard-code, so the shipped look is unchanged. */}
            <ControlRow label="Feather" value={getParam("hslSecondary.refine.feather", 2)} min={0} max={100} onChange={(v) => updateParam("hslSecondary.refine.feather", v)} onReset={() => { updateParam("hslSecondary.refine.feather", 2); setRefreshKey(k => k + 1); }} />
            
            {/* Correction */}
            <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Correction</div>
            <div className="flex items-center gap-2 mb-2">
              <ColorWheel value={getParam("hslSecondary.correction.color", { r: 0, g: 0, b: 0 })} onChange={(c) => updateParam("hslSecondary.correction.color", c)} size={60} />
            </div>
            <ControlRow label="Temperature" value={getParam("hslSecondary.correction.temperature", 0)} min={-100} max={100} onChange={(v) => updateParam("hslSecondary.correction.temperature", v)} onReset={() => { updateParam("hslSecondary.correction.temperature", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Tint" value={getParam("hslSecondary.correction.tint", 0)} min={-100} max={100} onChange={(v) => updateParam("hslSecondary.correction.tint", v)} onReset={() => { updateParam("hslSecondary.correction.tint", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Contrast" value={getParam("hslSecondary.correction.contrast", 0)} min={-100} max={100} onChange={(v) => updateParam("hslSecondary.correction.contrast", v)} onReset={() => { updateParam("hslSecondary.correction.contrast", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Sharpen" value={getParam("hslSecondary.correction.sharpen", 0)} min={0} max={100} onChange={(v) => updateParam("hslSecondary.correction.sharpen", v)} onReset={() => { updateParam("hslSecondary.correction.sharpen", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Saturation" value={getParam("hslSecondary.correction.saturation", 0)} min={-100} max={100} onChange={(v) => updateParam("hslSecondary.correction.saturation", v)} onReset={() => { updateParam("hslSecondary.correction.saturation", 0); setRefreshKey(k => k + 1); }} />
            <p className="text-[8px] text-muted-foreground/80 italic mt-1.5 leading-snug">Tip: untick <span className="font-semibold not-italic">Show Mask</span> above to preview the actual color correction on the selected pixels. The mask preview and the correction preview are mutually exclusive in Premiere/Resolve too.</p>
          </div>
        )}
      </div>

      {/* VIGNETTE */}
      <div className="border-b border-border/20">
        <div className="flex items-center gap-2 px-2 py-1.5">
          <Checkbox checked={getParam("vignette.enabled", true)} onCheckedChange={(c) => updateParam("vignette.enabled", !!c)} className="w-3.5 h-3.5" />
          <span className="text-[10px] font-medium flex-1">Vignette</span>
          <button onClick={resetVignette} className="text-muted-foreground hover:text-white"><RotateCcw className="w-3 h-3" /></button>
        </div>
        
        {getParam("vignette.enabled", true) && (
          <div className="px-3 pb-2 space-y-1.5">
            <ControlRow label="Amount" value={getParam("vignette.amount", 0)} min={-100} max={100} onChange={(v) => updateParam("vignette.amount", v)} onReset={() => { updateParam("vignette.amount", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Midpoint" value={getParam("vignette.midpoint", 50)} min={0} max={100} onChange={(v) => updateParam("vignette.midpoint", v)} onReset={() => { updateParam("vignette.midpoint", 50); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Roundness" value={getParam("vignette.roundness", 0)} min={-100} max={100} onChange={(v) => updateParam("vignette.roundness", v)} onReset={() => { updateParam("vignette.roundness", 0); setRefreshKey(k => k + 1); }} />
            <ControlRow label="Feather" value={getParam("vignette.feather", 50)} min={0} max={100} onChange={(v) => updateParam("vignette.feather", v)} onReset={() => { updateParam("vignette.feather", 50); setRefreshKey(k => k + 1); }} />
            <div className="flex items-center gap-2 mt-1">
              <input 
                type="checkbox" 
                checked={getParam("vignette.invert", false)} 
                onChange={(e) => updateParam("vignette.invert", e.target.checked)}
                className="w-3.5 h-3.5 accent-primary cursor-pointer" 
              />
              <span className="text-[9px] text-muted-foreground">Invert</span>
            </div>
          </div>
        )}
      </div>

      {/* Mask Section - Standard mask controls like all other effects */}
          <EffectMaskEditor
            effect={effect}
            clipId={clipId}
            canvasWidth={canvasSize?.width ?? 1920}
            canvasHeight={canvasSize?.height ?? 1080}
            onUpdate={updateParam}
            disabled={isMuted}
          />
      </>
      )}
    </div>
  );
};

export default LumetriColorPanel;
