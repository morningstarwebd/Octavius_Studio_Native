"use client";

import React from "react";
import { BasicCorrectionCard } from "./basic-correction-card";
import { ColorWheelsCard } from "./color-wheels-card";
import { CurvesCard } from "./curves-card";
import { QualifierCard } from "./qualifier-card";
import { MaskCard } from "./mask-card";
import { TrackerCard } from "./tracker-card";
import { LensTransformCard } from "./lens-transform-card";

interface HorizontalToolStripProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
  onResetAll?: () => void;
}

export function HorizontalToolStrip({ params, onUpdate, onResetAll }: HorizontalToolStripProps) {
  return (
    <div className="h-[175px] flex items-stretch gap-1 px-2 py-1 bg-[#0e0f14] border-b border-[#20222a] overflow-x-auto no-scrollbar flex-shrink-0">
      {/* 1. Basic Correction */}
      <BasicCorrectionCard params={params} onUpdate={onUpdate} onResetAll={onResetAll} />

      {/* 2. Color Wheels (Log) */}
      <ColorWheelsCard params={params} onUpdate={onUpdate} />

      {/* 3. Curves */}
      <CurvesCard params={params} onUpdate={onUpdate} />

      {/* 4. Qualifier (HSL) */}
      <QualifierCard params={params} onUpdate={onUpdate} />

      {/* 5. Mask & Window */}
      <MaskCard params={params} onUpdate={onUpdate} />

      {/* 6. Tracker */}
      <TrackerCard params={params} onUpdate={onUpdate} />

      {/* 7. Lens & Transform */}
      <LensTransformCard params={params} onUpdate={onUpdate} />
    </div>
  );
}
