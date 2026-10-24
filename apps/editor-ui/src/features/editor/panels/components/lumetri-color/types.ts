import type React from "react";
import type { AppliedEffect } from "../../../data/video-effects";

export interface LumetriColorPanelProps {
  effect: AppliedEffect;
  clipId: string;
  onRemove: () => void;
}

export interface CurveGraphProps {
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

export interface HueSatCurveGraphProps {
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

export interface SectionProps {
  getParam: (key: string, fallback: any) => any;
  updateParam: (key: string, value: any) => void;
  setRefreshKey: React.Dispatch<React.SetStateAction<number>>;
}
