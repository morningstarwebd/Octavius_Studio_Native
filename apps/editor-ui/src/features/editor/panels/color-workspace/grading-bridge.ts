/**
 * grading-bridge.ts — Per-clip grading bridge
 *
 * The Color Workspace reuses the EXISTING clip effect system — it never
 * invents a second grading model. Every knob in the workspace edits the
 * same Lumetri / ASC-CDL effect instances you would edit by hand in the
 * Effect Controls panel, through the same engine commands (APPLY_EFFECT /
 * UPDATE_EFFECT). That keeps preview, timeline selection, undo, save /
 * reload and export in sync — the workspace is an alternate UI for the
 * same underlying effect data.
 *
 * Why a bridge:
 *  - The color-workspace tool panels (BasicCorrection, ColorWheels, Curves,
 *    HSLSecondary, etc.) were originally wired to globalGrading params with
 *    flat paths like "whiteBalance.temperature".
 *  - The canonical per-clip model is LumetriColorParams (nested: basicCorrection,
 *    creative, curves, colorWheelsAndMatch, hslSecondary, vignette …).
 *  - The bridge translates between the two shapes and auto-creates the
 *    backing effect when a user touches a control before the clip has one.
 *
 * Nothing in the edit workspace is modified. This file is the only
 * translation boundary between the workspace UI and the existing engine.
 */

import { useCallback, useMemo } from "react";
import { useEngineSelector } from "../../engine/engine-provider";
import { engineStore } from "../../engine/engine-core";
import { dispatchEditorCommand, dispatchEditorCommands } from "../../bridge/dispatch-facade";
import {
  applyEffect,
  updateEffectParams,
} from "../../engine/commands";
import {
  createLumetriColorParams,
  LUMETRI_DEFAULTS,
} from "../../engine/lumetri-types";
import type { Clip } from "../../engine/engine-core";

// ─── Effect kind constants (match video-effects.ts registry) ───────────────

const LUMETRI_KIND = "lumetri-color";
const ASC_CDL_KIND = "asc-cdl";

// ─── Lumetri param shape (matches lumetri-types.ts) ────────────────────────

function deepGet(obj: unknown, path: string, fallback?: unknown): unknown {
  const keys = path.split(".");
  let cur: unknown = obj;
  for (const k of keys) {
    if (cur == null || typeof cur !== "object") return fallback;
    cur = (cur as Record<string, unknown>)[k];
    if (cur === undefined) return fallback;
  }
  return cur;
}

function setNestedValue(
  obj: Record<string, unknown>,
  path: string,
  value: unknown
): Record<string, unknown> {
  const keys = path.split(".");
  const result = { ...obj };
  let current: Record<string, unknown> = result;
  for (let i = 0; i < keys.length - 1; i++) {
    const key = keys[i];
    current[key] =
      current[key] && typeof current[key] === "object"
        ? { ...(current[key] as Record<string, unknown>) }
        : {};
    current = current[key] as Record<string, unknown>;
  }
  current[keys[keys.length - 1]] = value;
  return result;
}

// Workspace → Lumetri param path translation
// The workspace panels write flat paths (whiteBalance.* etc); the Lumetri
// effect stores them nested. This table keeps panel files unchanged.
const PATH_MAP: Record<string, string> = {
  // Basic Correction — panels write `whiteBalance.*` / `light.*`, effect has `basicCorrection.*`
  "whiteBalance.": "basicCorrection.whiteBalance.",
  "light.": "basicCorrection.light.",
  "inputLut": "basicCorrection.inputLut",
  "inputLUT": "basicCorrection.inputLut",
  // Curves — panel writes `rgbCurves.*` / `hueSatCurves.*`, effect has `curves.*`
  "rgbCurves.": "curves.rgbCurves.",
  "hueSatCurves.": "curves.hueSatCurves.",
  // Creative — panel writes `adjustments.*` / `tint.*`, effect has `creative.*`
  "adjustments.": "creative.adjustments.",
  "tint.": "creative.tint.",
  // Creative top-level singletons
  "look": "creative.look",
  "colorSpace": "creative.colorSpace",
  // Vignette — panel writes `vignette.*`, same at top level
  // (no translation needed, stays `vignette.*`)
  // Qualifier / LUT — orphaned panels that wrote flat qualifier/lut keys
  // Map them so the first drag persists (even if engine ignores the extra namespace until wired)
  "qualifier.": "hslSecondary.qualifier.",
  "lut.": "lut.",
};

function translateToLumetriPath(path: string): string {
  for (const [prefix, mapped] of Object.entries(PATH_MAP)) {
    if (path === prefix) return mapped;
    if (path.startsWith(prefix)) return mapped + path.slice(prefix.length);
  }
  return path;
}

function flattenLumetriParams(params: Record<string, unknown>): Record<string, unknown> {
  // Unwrap the nesting so workspace panels see their flat paths
  const bc = (params.basicCorrection || {}) as Record<string, unknown>;
  const wb = (bc.whiteBalance || {}) as Record<string, unknown>;
  const light = (bc.light || {}) as Record<string, unknown>;
  const creative = (params.creative || {}) as Record<string, unknown>;
  const adjustments = (creative.adjustments || {}) as Record<string, unknown>;
  const tint = (creative.tint || {}) as Record<string, unknown>;
  const curves = (params.curves || {}) as Record<string, unknown>;
  const hsl = (params.hslSecondary || {}) as Record<string, unknown>;
  const qualifierStored = (params.qualifier || {}) as Record<string, unknown>;
  // Flatten only what panels read as flat keys
  return {
    // Basic Correction (panels expect flat whiteBalance/light)
    whiteBalance: wb,
    light,
    inputLUT: bc.inputLut,
    // Creative (panels expect flat adjustments/tint)
    adjustments,
    tint,
    look: creative.look,
    colorSpace: creative.colorSpace,
    // Wheels / vignette / curves already top-level in effect — pass through
    colorWheelsAndMatch: params.colorWheelsAndMatch,
    vignette: params.vignette,
    rgbCurves: (curves as Record<string, unknown>).rgbCurves,
    hueSatCurves: (curves as Record<string, unknown>).hueSatCurves,
    // HSL secondary — bridge slices depend on panel; keep top-level reference
    key: (hsl as Record<string, unknown>)?.["key"],
    selector: (hsl as Record<string, unknown>)?.["selector"],
    refine: (hsl as Record<string, unknown>)?.["refine"],
    correction: (hsl as Record<string, unknown>)?.["correction"],
    hslSecondary: params.hslSecondary,
    // Orphaned panels (qualifier / LUT) — expose a shape that matches their expectations
    // Qualifier panel historically used flat `qualifier.*` top-level
    qualifier: Object.keys(qualifierStored).length > 0 ? qualifierStored : hsl,
    lut: {
      input: bc.inputLut ?? "none",
      creative: creative.look ?? "none",
      intensity: creative.intensity ?? 100,
    },
    // Profiles remain reachable
    mask: params.mask,
  };
}

// ─── Clip helpers ───────────────────────────────────────────────────────────

function findLumetriEffect(clip: Clip | undefined) {
  return clip?.appliedEffects.find((e) => e.kind === LUMETRI_KIND || e.kind === "cc-lumetri");
}

function findAscCdlEffect(clip: Clip | undefined) {
  return clip?.appliedEffects.find((e) => e.kind === ASC_CDL_KIND || e.kind === "cc-asc-cdl");
}

// ─── Hook — Lumetri bridge (per-clip) ─────────────────────────────────────

export function useLumetriBridge(clipId: string | null) {
  const clip = useEngineSelector((s) => {
    if (!clipId) return undefined;
    return (s.clips as Record<string, Clip>)[clipId];
  });

  const lumetriEffect = useMemo(() => findLumetriEffect(clip), [clip]);

  const params = useMemo<Record<string, unknown>>(() => {
    if (!lumetriEffect?.params) {
      // No effect yet — synthesize flattened defaults so sliders show sensible
      // values but the underlying effect doesn't exist until the user touches
      // a control. This avoids polluting the project with empty effects.
      const defaults = createLumetriColorParams() as unknown as Record<string, unknown>;
      return flattenLumetriParams(defaults);
    }
    // Existing effect — flatten its nested shape for the workspace panels
    return flattenLumetriParams(lumetriEffect.params as Record<string, unknown>);
  }, [lumetriEffect]);

  const rawParams = useMemo<Record<string, unknown>>(() => {
    if (!lumetriEffect?.params) return createLumetriColorParams() as unknown as Record<string, unknown>;
    return lumetriEffect.params as Record<string, unknown>;
  }, [lumetriEffect]);

  const handleUpdate = useCallback(
    (path: string, value: unknown) => {
      if (!clipId) return;

      // Ensure the Lumetri effect exists on this clip. Mirrors the manual
      // "Add Effect > Lumetri Color" flow — the workspace is an accelerator
      // for doing exactly that.
      const currentClip = (engineStore.getState() as unknown as { clips: Record<string, Clip> }).clips[clipId];
      let eff = findLumetriEffect(currentClip);
      if (!eff) {
        const defaultParams = createLumetriColorParams() as unknown as Record<string, unknown>;
        const addCommand = applyEffect(clipId, LUMETRI_KIND, defaultParams);
        if (addCommand.type === "APPLY_EFFECT") {
          const effectId = addCommand.payload.effect.id;
          const effectPath = translateToLumetriPath(path);
          const patch = setNestedValue({}, effectPath, value);
          void dispatchEditorCommands([
            addCommand,
            updateEffectParams(clipId, effectId, patch as Record<string, unknown>),
          ]);
        }
        return;
      }

      const effectPath = translateToLumetriPath(path);
      const patch = setNestedValue({}, effectPath, value);
      void dispatchEditorCommand(updateEffectParams(clipId, eff.id, patch as Record<string, unknown>));
    },
    [clipId]
  );

  const handleResetLumetri = useCallback(() => {
    if (!clipId || !lumetriEffect) return;
    const defaults = createLumetriColorParams() as unknown as Record<string, unknown>;
    void dispatchEditorCommand(updateEffectParams(clipId, lumetriEffect.id, defaults));
  }, [clipId, lumetriEffect]);

  return { params, rawParams, effect: lumetriEffect, onUpdate: handleUpdate, onResetAll: handleResetLumetri };
}

// ─── Hook — ASC CDL bridge (per-clip, separate effect) ────────────────────

export function useAscCdlBridge(clipId: string | null) {
  const clip = useEngineSelector((s) => {
    if (!clipId) return undefined;
    return (s.clips as Record<string, Clip>)[clipId];
  });

  const effect = useMemo(() => findAscCdlEffect(clip), [clip]);

  const params = useMemo<Record<string, unknown>>(() => {
    if (!effect?.params) {
      return {
        slopeR: 1, slopeG: 1, slopeB: 1,
        offsetR: 0, offsetG: 0, offsetB: 0,
        powerR: 1, powerG: 1, powerB: 1,
        saturation: 1,
      } as Record<string, unknown>;
    }
    return effect.params as Record<string, unknown>;
  }, [effect]);

  const handleUpdate = useCallback(
    (path: string, value: unknown) => {
      if (!clipId) return;
      const currentClip = (engineStore.getState() as unknown as { clips: Record<string, Clip> }).clips[clipId];
      let eff = findAscCdlEffect(currentClip);
      if (!eff) {
        const addCommand = applyEffect(clipId, ASC_CDL_KIND, {});
        if (addCommand.type === "APPLY_EFFECT") {
          const effectId = addCommand.payload.effect.id;
          const patch = setNestedValue({}, path, value);
          void dispatchEditorCommands([
            addCommand,
            updateEffectParams(clipId, effectId, patch as Record<string, unknown>),
          ]);
        }
        return;
      }
      const patch = setNestedValue({}, path, value);
      void dispatchEditorCommand(updateEffectParams(clipId, eff.id, patch as Record<string, unknown>));
    },
    [clipId]
  );

  return { params, effect, onUpdate: handleUpdate };
}

// ─── Grading summary (grade stack chips) ───────────────────────────────────

export function isLumetriModuleActive(
  rawLumetri: Record<string, unknown>,
  module: string,
  defaults: Record<string, unknown>
): boolean {
  const current = rawLumetri[module];
  const def = defaults[module];
  return JSON.stringify(current) !== JSON.stringify(def);
}
