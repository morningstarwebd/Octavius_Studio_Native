"use client";

import { FieldRow } from "@/components/ui/field-row";
import React from "react";

/**
 * SliderInputRow — compatibility facade.
 *
 * The implementation now lives in the shared `FieldRow`. This export is kept
 * so every existing property section keeps its import path and behavior.
 */
export interface SliderInputRowProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  unit?: string;
  defaultValue: number;
  onChange: (v: number) => void;
  onReset?: () => void;
  precision?: number;
  /** Optional left icon (kept for API compatibility) */
  icon?: React.ReactNode;
}

export const SliderInputRow: React.FC<SliderInputRowProps> = ({
  label,
  value,
  min,
  max,
  step = 1,
  unit = "",
  defaultValue,
  onChange,
  onReset,
  precision = 2,
}) => (
  <FieldRow
    label={label}
    value={value}
    min={min}
    max={max}
    step={step}
    unit={unit}
    unitPlacement="suffix"
    defaultValue={defaultValue}
    onChange={onChange}
    onReset={onReset}
    precision={precision}
  />
);

export default SliderInputRow;
