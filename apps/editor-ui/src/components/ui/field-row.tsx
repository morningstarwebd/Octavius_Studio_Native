"use client";

/**
 * FieldRow — the single shared "[label] [slider] [number] [unit] [reset]" row.
 *
 * Two modes preserve the two previously separate behaviors:
 *  - panel (default): slider dispatches on every tick, RAF-throttled.
 *  - compact + commitOnRelease: slider only dispatches on release, with a
 *    local draft — the behavior of the legacy control-item leaf controls.
 *
 * All property editors should compose this row instead of rebuilding it.
 */
import { NumericField } from "@/components/ui/numeric-field";
import { Slider } from "@/components/ui/slider";
import { useRafThrottle } from "@/hooks/use-raf-throttle";
import { cn } from "@/lib/utils";
import { RotateCcw } from "lucide-react";
import React, { useCallback, useEffect, useState } from "react";

export interface FieldRowProps {
  label: string;
  ariaLabel?: string;
  value: number;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  onChange: (v: number) => void;
  /** Value used to decide whether the reset affordance is enabled. */
  defaultValue?: number;
  onReset?: () => void;
  precision?: number;
  className?: string;
  labelWidth?: string;
  numericWidth?: string;
  /** "panel" = padded section row, "compact" = dense leaf, "spread" = label-left + 128px numeric/slider grid. */
  variant?: "panel" | "compact" | "spread";
  /** Where the unit is drawn: inside NumericField, or as a suffix span. */
  unitPlacement?: "numeric" | "suffix";
  /** Dispatch only when the slider gesture ends (legacy leaf behavior). */
  commitOnRelease?: boolean;
}

export const FieldRow: React.FC<FieldRowProps> = ({
  label,
  ariaLabel,
  value,
  min = 0,
  max = 100,
  step = 1,
  unit,
  onChange,
  defaultValue,
  onReset,
  precision,
  className,
  labelWidth = "w-14",
  numericWidth = "w-[52px]",
  variant = "panel",
  unitPlacement,
  commitOnRelease = false,
}) => {
  const resolvedUnitPlacement =
    unitPlacement ?? (variant === "panel" ? "suffix" : "numeric");
  const [draft, setDraft] = useState(value);

  useEffect(() => {
    if (commitOnRelease) setDraft(value);
  }, [commitOnRelease, value]);

  const throttledChange = useRafThrottle((v: number) => onChange(v));

  const handleSliderChange = useCallback(
    (v: number) => {
      if (commitOnRelease) {
        setDraft(v);
      } else {
        throttledChange(v);
      }
    },
    [commitOnRelease, throttledChange],
  );

  const handleSliderCommit = useCallback(
    (v: number) => {
      if (commitOnRelease) onChange(v);
    },
    [commitOnRelease, onChange],
  );

  const handleNumericChange = useCallback(
    (v: number) => {
      if (commitOnRelease) setDraft(v);
      onChange(v);
    },
    [commitOnRelease, onChange],
  );

  const shown = commitOnRelease ? draft : value;
  const hasChanged =
    defaultValue !== undefined && Math.abs(value - defaultValue) > 0.001;

  if (variant === "spread") {
    return (
      <div className={cn("flex gap-2", className)}>
        <div className="flex flex-1 items-center text-sm text-muted-foreground">
          {label}
        </div>
        <div
          className="w-32"
          style={{ display: "grid", gridTemplateColumns: "1fr 80px" }}
        >
          <NumericField
            className="w-[44px]"
            value={shown}
            min={min}
            max={max}
            step={step}
            unit={unit}
            ariaLabel={ariaLabel ?? label}
            onChange={handleNumericChange}
          />
          <Slider
            value={[shown]}
            min={min}
            max={max}
            step={step}
            onValueChange={([v]) => handleSliderChange(v)}
            onValueCommit={([v]) => handleSliderCommit(v)}
            aria-label={ariaLabel ?? label}
          />
        </div>
      </div>
    );
  }

  const containerClass =
    variant === "compact"
      ? "flex gap-1 items-center"
      : "flex items-center gap-1.5 px-1.5 py-0.5 hover:bg-white/5 rounded group";

  return (
    <div className={cn(containerClass, className)}>
      <span
        className={cn(
          "text-[10px] text-muted-foreground shrink-0 truncate",
          labelWidth,
        )}
      >
        {label}
      </span>
      <div className="flex-1 min-w-0">
        <Slider
          value={[shown]}
          min={min}
          max={max}
          step={step}
          onValueChange={([v]) => handleSliderChange(v)}
          onValueCommit={([v]) => handleSliderCommit(v)}
          className="h-0.5"
        />
      </div>
      <NumericField
        className={cn(numericWidth, "flex-none justify-end")}
        value={shown}
        min={min}
        max={max}
        step={step}
        precision={precision}
        unit={resolvedUnitPlacement === "numeric" ? unit : undefined}
        ariaLabel={ariaLabel ?? label}
        onChange={handleNumericChange}
      />
      {unit && resolvedUnitPlacement === "suffix" ? (
        <span className="text-[9px] text-muted-foreground w-3 shrink-0">
          {unit}
        </span>
      ) : null}
      {onReset ? (
        <button
          type="button"
          onClick={onReset}
          className={cn(
            "shrink-0 w-4 h-4 flex items-center justify-center rounded transition-opacity",
            hasChanged ? "opacity-60 hover:opacity-100" : "opacity-0 group-hover:opacity-40",
          )}
          title="Reset to default"
        >
          <RotateCcw className="w-2.5 h-2.5" />
        </button>
      ) : (
        <span className="shrink-0 w-4" aria-hidden />
      )}
    </div>
  );
};

export default FieldRow;
