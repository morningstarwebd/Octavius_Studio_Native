/**
 * layer-grade-stack.tsx
 *
 * Layer Stack + Grade Stack sections from the reference design.
 * Layer Stack lists per-clip grading layers with their opacity.
 * Grade Stack lists the currently-applied adjustments as chips,
 * derived from the ACTIVE CLIP's actual effect params (not hardcoded).
 */

import { useMemo } from "react";
import { useEngineClips, useEngineSelector } from "../../engine";
import { selectActiveClip, selectSelection } from "../../engine/selectors";
import { dispatchEditorCommand } from "../../bridge/dispatch-facade";
import { applyEffect, updateEffectParams } from "../../engine/commands";
import { createLumetriColorParams } from "../../engine/lumetri-types";
import { Eye, Plus, Blend } from "@/components/shared/premium-lucide";
import { cn } from "@/lib/utils";
import type { Clip } from "../../engine/engine-core";
import { BLEND_MODE_GROUPS, BLEND_MODE_DETAIL_KEY } from "./blend-modes";
import { updateDetails } from "../../engine/commands";

function isNonDefault(value: unknown, def: unknown): boolean {
  return JSON.stringify(value) !== JSON.stringify(def);
}

export function LayerGradeStack() {
  const clips = useEngineClips();
  const clip = useEngineSelector(selectActiveClip);
  const selection = useEngineSelector(selectSelection);
  const allClips = useEngineSelector((s) => {
    const ss = s as { clips?: Record<string, Clip> };
    return ss.clips ?? {};
  });
  const activeClip: Clip | null =
    clip ?? (selection.length > 0 ? allClips[selection[0]] ?? null : null);

  const lumetriEffect = activeClip?.appliedEffects.find(
    (e) => e.kind === "ocx-color-grade" || e.kind === "cc-lumetri"
  );
  const ascCdlEffect = activeClip?.appliedEffects.find(
    (e) => e.kind === "asc-cdl" || e.kind === "cc-asc-cdl"
  );

  const defaults = useMemo(() => createLumetriColorParams() as unknown as Record<string, unknown>, []);

  const chips = useMemo(() => {
    const p = (lumetriEffect?.params || {}) as Record<string, unknown>;
    const hasLumetri = !!lumetriEffect;
    if (!hasLumetri) {
      return [
        { label: "LUT", enabled: false },
        { label: "WB", enabled: false },
        { label: "Wheels", enabled: false },
        { label: "Curves", enabled: false },
        { label: "HSL", enabled: false },
        { label: "Vignette", enabled: false },
        { label: "ASC CDL", enabled: !!ascCdlEffect },
      ];
    }
    const bc = (p.basicCorrection || {}) as Record<string, unknown>;
    const wb = (bc.whiteBalance || {}) as Record<string, unknown>;
    const light = (bc.light || {}) as Record<string, unknown>;
    const creative = (p.creative || {}) as Record<string, unknown>;
    const curves = (p.curves || {}) as Record<string, unknown>;
    const hsl = (p.hslSecondary || {}) as Record<string, unknown>;
    const vignette = (p.vignette || {}) as Record<string, unknown>;
    const cw = p.colorWheelsAndMatch as unknown;

    const dBc = (defaults.basicCorrection || {}) as Record<string, unknown>;
    const dWb = (dBc.whiteBalance || {}) as Record<string, unknown>;
    const dLight = (dBc.light || {}) as Record<string, unknown>;
    const dCreative = (defaults.creative || {}) as Record<string, unknown>;
    const dCurves = (defaults.curves || {}) as Record<string, unknown>;
    const dHsl = (defaults.hslSecondary || {}) as Record<string, unknown>;
    const dVig = (defaults.vignette || {}) as Record<string, unknown>;

    return [
      {
        label: "LUT",
        enabled:
          isNonDefault(bc.inputLut, (dBc as Record<string, unknown>).inputLut) ||
          isNonDefault(creative.look, (dCreative as Record<string, unknown>).look),
      },
      {
        label: "WB",
        enabled:
          isNonDefault(wb.temperature ?? 0, (dWb as Record<string, unknown>).temperature ?? 0) ||
          isNonDefault(wb.tint ?? 0, (dWb as Record<string, unknown>).tint ?? 0) ||
          isNonDefault(wb.saturation ?? 100, (dWb as Record<string, unknown>).saturation ?? 100) ||
          isNonDefault(light.exposure ?? 0, (dLight as Record<string, unknown>).exposure ?? 0),
      },
      {
        label: "Wheels",
        enabled: isNonDefault(cw, defaults.colorWheelsAndMatch as unknown),
      },
      {
        label: "Curves",
        enabled:
          isNonDefault((curves as Record<string, unknown>)?.rgbCurves, (dCurves as unknown as Record<string, unknown>)?.rgbCurves) ||
          isNonDefault((curves as Record<string, unknown>)?.hueSatCurves, (dCurves as unknown as Record<string, unknown>)?.hueSatCurves),
      },
      {
        label: "HSL",
        enabled: isNonDefault(hsl, dHsl as unknown),
      },
      {
        label: "Vignette",
        enabled: isNonDefault(vignette?.amount ?? 0, (dVig as Record<string, unknown>)?.amount ?? 0),
      },
      {
        label: "ASC CDL",
        enabled: !!ascCdlEffect,
      },
    ];
  }, [lumetriEffect, ascCdlEffect, defaults]);

  const layers = clips.filter(
    (c) =>
      c.type === "video" ||
      c.type === "image" ||
      c.type === "adjustment" ||
      c.type === "colormatte"
  );

  const handleAddAdjustment = () => {
    if (!activeClip) return;
    const exists = activeClip.appliedEffects.some((e) => e.kind === "ocx-color-grade" || e.kind === "cc-lumetri");
    if (!exists) {
      const defaultsParams = createLumetriColorParams() as unknown as Record<string, unknown>;
      void dispatchEditorCommand(applyEffect(activeClip.id, "ocx-color-grade", defaultsParams));
    }
  };

  const handleResetAll = () => {
    if (!activeClip) return;
    const lumEff = activeClip.appliedEffects.find((e) => e.kind === "ocx-color-grade" || e.kind === "cc-lumetri");
    if (lumEff) {
      const def = createLumetriColorParams() as unknown as Record<string, unknown>;
      void dispatchEditorCommand(updateEffectParams(activeClip.id, lumEff.id, def));
    }
  };

  return (
    <div className="border-t border-border/40">
      {/* Layer Stack */}
      <div className="px-2 py-1.5">
        <div className="flex items-center justify-between mb-1">
          <div className="text-[10px] font-semibold uppercase tracking-wide text-muted-foreground">
            Layer Stack
          </div>
          <div className="text-[9px] text-muted-foreground">100%</div>
        </div>
        <div className="space-y-0.5">
          {layers.length === 0 && (
            <div className="text-[9px] text-muted-foreground italic px-1 py-1">
              No layers
            </div>
          )}
          {layers.map((c) => {
            const isActive = activeClip?.id === c.id;
            const blendMode = (c.details?.[BLEND_MODE_DETAIL_KEY] as string) ?? "normal";
            return (
              <div
                key={c.id}
                className={cn(
                  "flex items-center gap-1 px-1.5 py-1 rounded text-[10px] group",
                  isActive
                    ? "bg-primary/15 text-primary border border-primary/30"
                    : "hover:bg-accent/30 border border-transparent"
                )}
              >
                <div className="flex items-center gap-1.5 min-w-0 flex-1">
                  <span className="w-2 h-2 rounded-sm bg-current opacity-70 flex-shrink-0" />
                  <span className="truncate max-w-[90px]">{c.name}</span>
                </div>
                <select
                  value={blendMode}
                  onChange={(e) => void dispatchEditorCommand(updateDetails(c.id, { [BLEND_MODE_DETAIL_KEY]: e.target.value }))}
                  onClick={(e) => e.stopPropagation()}
                  className="h-5 max-w-[90px] rounded border border-border/40 bg-background px-1 text-[8px] text-muted-foreground focus:border-primary/50 focus:outline-none"
                  title="Blend mode — 27 Premiere modes"
                >
                  {BLEND_MODE_GROUPS.map((g) => (
                    <optgroup key={g.group} label={g.group}>
                      {g.modes.map((m) => (
                        <option key={m.value} value={m.value}>{m.label}</option>
                      ))}
                    </optgroup>
                  ))}
                </select>
                <span className="text-[9px] text-muted-foreground/70 hidden group-hover:inline">100%</span>
                <Eye className="w-3 h-3 text-muted-foreground/60" />
              </div>
            );
          })}
        </div>
      </div>

      {/* Grade Stack */}
      <div className="px-2 py-1.5 border-t border-border/40">
        <div className="flex items-center justify-between mb-1">
          <div className="text-[10px] font-semibold uppercase tracking-wide text-muted-foreground">
            Grade Stack
            <span className="ml-1 text-[9px] normal-case opacity-70">
              (applied adjustments)
            </span>
          </div>
        </div>
        <div className="flex flex-wrap gap-1">
          {chips.map((g) => (
            <span
              key={g.label}
              className={cn(
                "px-2 py-0.5 text-[9px] rounded-full border",
                g.enabled
                  ? "border-border/60 bg-card text-foreground"
                  : "border-border/30 bg-muted/30 text-muted-foreground line-through opacity-60"
              )}
            >
              {g.label}
            </span>
          ))}
        </div>
        <div className="flex items-center justify-between mt-2">
          <button
            onClick={handleAddAdjustment}
            className="flex items-center gap-1 px-2 py-1 text-[10px] rounded border border-dashed border-border/60 text-muted-foreground hover:text-foreground hover:border-primary/50"
          >
            <Plus className="w-3 h-3" /> Add Adjustment
          </button>
          <button
            onClick={handleResetAll}
            className="px-2 py-1 text-[10px] rounded border border-border/60 text-muted-foreground hover:text-foreground"
          >
            Reset All
          </button>
        </div>
      </div>
    </div>
  );
}
