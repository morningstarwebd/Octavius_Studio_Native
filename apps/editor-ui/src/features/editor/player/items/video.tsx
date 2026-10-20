"use client";

import type { IVideo, IImage } from "@/features/editor/types";
import type { ClipMasks, Mask } from "../../engine/engine-core";
import { BaseSequence, SequenceItemOptions } from "../base-sequence";
import { calculateMediaStyles } from "../styles";
import { AbsoluteFill, Video as RemotionVideo, Img, useCurrentFrame } from "remotion";
import React, { useState, useEffect, useMemo, useRef, useLayoutEffect, useContext } from "react";
import { getEffectDef, isGpuCapable, type AppliedEffect } from "../../data/video-effects";
import { applyCDLTransform, normalizeCDLParams } from "../../render/grading/asc-cdl";
import { erodePolygon, flattenMaskPoints } from "../../render/mask-geometry";
import { GpuVideoWrapper } from "../../render/gpu-video-wrapper";
import { RotoSubjectVideo } from "./roto-subject";
import { engineStore } from "../../engine/engine-core";
import { isAudioEffectLive } from "../../data/audio-effects";
import { handoffTelemetry, cutReleaseTelemetry, logCutRelease } from "../handoff-telemetry";
import { useKeyframeStore, sampleKeyframeTrack } from "../../store/use-keyframe-store";
import { buildSourceTimeLUT } from "../../engine/keyframe-engine";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectClipById, isSelfAudioMuted } from "../../engine/selectors";
import { AdjustmentLayerContext } from "../adjustment-layer-context";
import { useEffectParamOverrides, useEffectParamOverridesVersion, mergeEffectParams } from "../effect-param-override-context";
import { useMonitorCompare } from "../monitor-compare";
import { sampleRuntimeClipValues } from "../sample-clip-values";

/**
 * The effect kinds that constitute "the grade".
 *
 * A compare view's "original" half is the same source frame with these
 * removed from the render input — the frame before the colourist touched
 * it. Everything else (blur, lighting, masks) is not a grade and stays.
 */
const GRADING_EFFECT_KINDS = new Set([
  "lumetri-color",
  "asc-cdl",
  "color-balance",
]);

const handleVideoError = (e: any, ctx?: { clipId?: string; src?: string }) => {
  // Remotion's onError fires for unsupported codecs, missing blob URLs,
  // and similar playback failures. Log it once per clip and stop the
  // uncaught error from blowing up the player UI.
  console.warn(
    "[video.tsx] video element error - the browser refused to play this clip. " +
      "This is usually a codec issue (e.g. the file is not H.264/AAC). " +
      "See https://remotion.dev/docs/media-playback-error for help." +
      (ctx?.clipId ? ` clipId=${ctx.clipId}` : "") +
      (ctx?.src ? ` src=${ctx.src}` : ""),
    e,
  );
};

const renderMask = (mask: Mask, width: number, height: number): string => {
  if (!mask.enabled) return "";

  const cx = mask.centerX || width / 2;
  const cy = mask.centerY || height / 2;

  if (mask.type === "custom" && mask.points && mask.points.length >= 3) {
    const pts = mask.points;
    const hasHandles = pts.some(p => p.handleIn || p.handleOut);
    if (hasHandles) {
      // Build SVG path with cubic bezier curves
      let d = `M ${pts[0].x}px ${pts[0].y}px`;
      for (let i = 1; i < pts.length; i++) {
        const prev = pts[i - 1];
        const curr = pts[i];
        const cp1 = prev.handleOut || prev;
        const cp2 = curr.handleIn || curr;
        if (prev.handleOut || curr.handleIn) {
          d += ` C ${cp1.x}px ${cp1.y}px ${cp2.x}px ${cp2.y}px ${curr.x}px ${curr.y}px`;
        } else {
          d += ` L ${curr.x}px ${curr.y}px`;
        }
      }
      // Close: last point to first
      const last = pts[pts.length - 1];
      const first = pts[0];
      const cp1 = last.handleOut || last;
      const cp2 = first.handleIn || first;
      if (last.handleOut || first.handleIn) {
        d += ` C ${cp1.x}px ${cp1.y}px ${cp2.x}px ${cp2.y}px ${first.x}px ${first.y}px`;
      }
      d += " Z";
      return `path('${d}')`;
    }
    // Straight-line polygon
    const pointsStr = pts.map(p => `${p.x}px ${p.y}px`).join(", ");
    return `polygon(${pointsStr})`;
  }
  
  if (mask.type === "oval") {
    const rx = mask.radiusX || width * 0.3;
    const ry = mask.radiusY || height * 0.3;
    return `ellipse(${rx}px ${ry}px at ${cx}px ${cy}px)`;
  }
  
  if (mask.type === "rectangle") {
    const x = mask.x || 0;
    const y = mask.y || 0;
    const w = mask.width || width;
    const h = mask.height || height;
    const r = mask.cornerRadius || 0;
    if (r > 0) {
      return `inset(${y}px ${width - x - w}px ${height - y - h}px ${x}px round ${r}px)`;
    }
    return `inset(${y}px ${width - x - w}px ${height - y - h}px ${x}px)`;
  }
  
  return "";
};

// Build the CSS filter chain + overlay styles for a given effect list.
// Shared by the main render path and by per-mask effect layers (the layered
// compositing used by the canonical effect-mask system), so every layer
// derives identical filter semantics from its own effect subset.
const computeFilterChain = (
  effects: Array<{ kind: string; enabled?: boolean; params?: any }> | null | undefined,
  details: Record<string, unknown>,
  rtValues: Record<string, number | undefined> | null | undefined
): { combinedFilter: string; effectStyles: Record<string, string | number>; hasLumetri: boolean } => {
  const appliedFilters: string[] = [];
  const effectStyles: Record<string, string | number> = {};

  const detailsBrightness = rtValues?.brightness ?? (details as any).brightness;
  const detailsContrast = rtValues?.contrast ?? (details as any).contrast;
  const detailsSaturation = rtValues?.saturation ?? (details as any).saturation;

  const hasLumetri = effects?.some(e => e.kind === "lumetri-color");

  if (effects && effects.length > 0) {
    for (const effect of effects) {
      if (effect.enabled === false || effect.params?.__muted) continue;
      if (effect.kind === "lumetri-color" || effect.kind === "asc-cdl" || effect.kind === "color-balance" || effect.kind === "tint" || effect.kind === "extract" || effect.kind === "sharpen" || effect.kind === "camera-blur" || effect.kind === "gaussian-blur" || effect.kind === "directional-blur" || effect.kind === "reduce-interlace-flicker" || effect.kind === "unsharp-mask" || effect.kind === "lighting-effects") continue;
      const effectDef = getEffectDef(effect.kind);
      if (!effectDef) continue;
      try {
        const result = effectDef.buildFilter(effect.params || {});
        if (result.filter && result.filter.trim()) {
          appliedFilters.push(result.filter.trim());
        }
        if (result.style) {
          Object.assign(effectStyles, result.style);
        }
      } catch {
        // Skip broken effects
      }
    }
  }
  if (detailsBrightness !== undefined || detailsContrast !== undefined || detailsSaturation !== undefined) {
    const br = (detailsBrightness ?? 100) / 100;
    const co = (detailsContrast ?? 100) / 100;
    const sat = (detailsSaturation ?? 100) / 100;
    const filters: string[] = [];
    if (br !== 1) filters.push(`brightness(${br.toFixed(3)})`);
    if (co !== 1) filters.push(`contrast(${co.toFixed(3)})`);
    if (sat !== 1) filters.push(`saturate(${sat.toFixed(3)})`);
    if (filters.length > 0) appliedFilters.push(...filters);
  }
  if (rtValues?.blur != null && rtValues.blur > 0) {
    appliedFilters.push(`blur(${rtValues.blur}px)`);
  }
  return {
    combinedFilter: appliedFilters.join(" "),
    effectStyles,
    hasLumetri: Boolean(hasLumetri),
  };
};

const getMaskStyle = (mask: Mask, width: number, height: number, maskId: string): { clipPath?: string; maskImage?: string; maskSize?: string; maskPosition?: string; maskRepeat?: string; feather?: number; invertedFeather?: boolean } => {
  if (!mask.enabled) return {};
  
  const cx = mask.centerX || width / 2;
  const cy = mask.centerY || height / 2;
  const feather = mask.feather || 0;
  const maskOpacity = (mask.opacity ?? 100) / 100; // 0-1, controls masked/outside area visibility (normal) or shape visibility (inverted)
  
  // Custom polygon mask
  if (mask.type === "custom" && mask.points && mask.points.length >= 3) {
    const pts = mask.points;
    const hasHandles = pts.some(p => p.handleIn || p.handleOut);

    // Build clip-path (polygon or path with bezier curves)
    let clipPath: string;
    if (hasHandles) {
      let d = `M ${pts[0].x}px ${pts[0].y}px`;
      for (let i = 1; i < pts.length; i++) {
        const prev = pts[i - 1];
        const curr = pts[i];
        const cp1 = prev.handleOut || prev;
        const cp2 = curr.handleIn || curr;
        if (prev.handleOut || curr.handleIn) {
          d += ` C ${cp1.x}px ${cp1.y}px ${cp2.x}px ${cp2.y}px ${curr.x}px ${curr.y}px`;
        } else {
          d += ` L ${curr.x}px ${curr.y}px`;
        }
      }
      const last = pts[pts.length - 1];
      const first = pts[0];
      const cp1 = last.handleOut || last;
      const cp2 = first.handleIn || first;
      if (last.handleOut || first.handleIn) {
        d += ` C ${cp1.x}px ${cp1.y}px ${cp2.x}px ${cp2.y}px ${first.x}px ${first.y}px`;
      }
      d += " Z";
      clipPath = `path('${d}')`;
    } else {
      clipPath = `polygon(${pts.map(p => `${p.x}px ${p.y}px`).join(", ")})`;
    }

    if (feather > 0) {
      const polyPoints = pts.map(p => `${p.x},${p.y}`).join(" ");
      const filterId = `${maskId}-poly-feather`;
      if (mask.inverted) {
        // Inverted feather: full white frame minus blurred polygon hole ΓåÆ visible outside, soft edge
        const maskSvg = `
          <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
            <defs>
              <filter id="${filterId}" x="-50%" y="-50%" width="200%" height="200%">
                <feGaussianBlur in="SourceGraphic" stdDeviation="${feather}"/>
              </filter>
              <mask id="${maskId}-inv-feather">
                <rect width="${width}" height="${height}" fill="white"/>
                <polygon points="${polyPoints}" fill="rgb(${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)})" filter="url(#${filterId})"/>
              </mask>
            </defs>
            <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-inv-feather)"/>
          </svg>
        `.trim().replace(/\s+/g, ' ');
        return {
          clipPath,
          feather,
          maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
          maskSize: `${width}px ${height}px`,
          maskPosition: "0 0",
          maskRepeat: "no-repeat",
          invertedFeather: true,
        };
      }
      // Normal feather: gray rect controls outside opacity, white blurred polygon on top
      const maskSvg = `
        <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
          <defs>
            <filter id="${filterId}" x="-50%" y="-50%" width="200%" height="200%">
              <feGaussianBlur in="SourceGraphic" stdDeviation="${feather}"/>
            </filter>
            <mask id="${maskId}-poly-mask">
              <rect width="${width}" height="${height}" fill="rgb(${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)})"/>
              <polygon points="${polyPoints}" fill="white" filter="url(#${filterId})"/>
            </mask>
          </defs>
          <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-poly-mask)"/>
        </svg>
      `.trim().replace(/\s+/g, ' ');
      return {
        clipPath,
        feather,
        maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
        maskSize: `${width}px ${height}px`,
        maskPosition: "0 0",
        maskRepeat: "no-repeat",
        invertedFeather: false,
      };
    }

    if (mask.inverted) {
      // Inverted without feather: full white frame with polygon hole punched out
      const polyPoints = pts.map(p => `${p.x},${p.y}`).join(" ");
      const maskSvg = `
        <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
          <defs>
            <mask id="${maskId}-inv">
              <rect width="${width}" height="${height}" fill="white"/>
              <polygon points="${polyPoints}" fill="rgb(${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)})"/>
            </mask>
          </defs>
          <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-inv)"/>
        </svg>
      `.trim().replace(/\s+/g, ' ');
      return {
        clipPath,
        maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
        maskSize: `${width}px ${height}px`,
        maskPosition: "0 0",
        maskRepeat: "no-repeat",
        invertedFeather: true,
      };
    }
    // Basic custom polygon ΓÇö use SVG mask when opacity < 1
    // Normal: gray rect `(1-maskOpacity)` controls outside, white shape inside
    // Inverted: white rect outside, gray shape `(1-maskOpacity)` controls inside
    if (maskOpacity < 1) {
      const polyPoints = pts.map(p => `${p.x},${p.y}`).join(" ");
      const hasH = pts.some(p => p.handleIn || p.handleOut);
      let shapeEl: string;
      if (hasH) {
        let d = `M ${pts[0].x} ${pts[0].y}`;
        for (let i = 1; i < pts.length; i++) {
          const prev = pts[i - 1];
          const curr = pts[i];
          const cp1 = prev.handleOut || prev;
          const cp2 = curr.handleIn || curr;
          if (prev.handleOut || curr.handleIn) {
            d += ` C ${cp1.x} ${cp1.y} ${cp2.x} ${cp2.y} ${curr.x} ${curr.y}`;
          } else {
            d += ` L ${curr.x} ${curr.y}`;
          }
        }
        const last = pts[pts.length - 1];
        const first = pts[0];
        const cp1 = last.handleOut || last;
        const cp2 = first.handleIn || first;
        if (last.handleOut || first.handleIn) {
          d += ` C ${cp1.x} ${cp1.y} ${cp2.x} ${cp2.y} ${first.x} ${first.y}`;
        }
        d += " Z";
        shapeEl = `<path d="${d}" fill="white"/>`;
      } else {
        shapeEl = `<polygon points="${polyPoints}" fill="white"/>`;
      }
      const maskSvg = `
        <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
          <defs>
            <mask id="${maskId}-poly-basic">
              <rect width="${width}" height="${height}" fill="rgb(${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)})"/>
              ${shapeEl}
            </mask>
          </defs>
          <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-poly-basic)"/>
        </svg>
      `.trim().replace(/\s+/g, ' ');
      return {
        clipPath,
        maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
        maskSize: `${width}px ${height}px`,
        maskPosition: "0 0",
        maskRepeat: "no-repeat",
      };
    }
    return { clipPath };
  }

  if (mask.type === "oval") {
    let rx = mask.radiusX || width * 0.3;
    let ry = mask.radiusY || height * 0.3;
    
    const expansion = mask.expansion || 0;
    rx = Math.max(0, rx + expansion);
    ry = Math.max(0, ry + expansion);
    
    if (feather > 0 && !mask.inverted) {
      // Normal feather: blurred ellipse = visible area with soft edges
      const filterId = `${maskId}-oval-feather`;
      const maskSvg = `
        <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
          <defs>
            <filter id="${filterId}" x="-50%" y="-50%" width="200%" height="200%">
              <feGaussianBlur in="SourceGraphic" stdDeviation="${feather}"/>
            </filter>
            <mask id="${maskId}-oval-mask">
              <rect width="${width}" height="${height}" fill="rgb(${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)})"/>
              <ellipse cx="${cx}" cy="${cy}" rx="${rx}" ry="${ry}" fill="white" filter="url(#${filterId})"/>
            </mask>
          </defs>
          <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-oval-mask)"/>
        </svg>
      `.trim().replace(/\s+/g, ' ');
      return {
        feather,
        maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
        maskSize: `${width}px ${height}px`,
        maskPosition: "0 0",
        maskRepeat: "no-repeat",
      };
    } else if (feather > 0 && mask.inverted) {
      // Inverted feather: full white frame minus blurred ellipse
      const filterId = `${maskId}-oval-feather-inv`;
      const maskSvg = `
        <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
          <defs>
            <filter id="${filterId}" x="-50%" y="-50%" width="200%" height="200%">
              <feGaussianBlur in="SourceGraphic" stdDeviation="${feather}"/>
            </filter>
            <mask id="${maskId}-oval-mask-inv">
              <rect width="${width}" height="${height}" fill="white"/>
              <ellipse cx="${cx}" cy="${cy}" rx="${rx}" ry="${ry}" fill="rgb(${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)})" filter="url(#${filterId})"/>
            </mask>
          </defs>
          <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-oval-mask-inv)"/>
        </svg>
      `.trim().replace(/\s+/g, ' ');
      return {
        feather,
        maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
        maskSize: `${width}px ${height}px`,
        maskPosition: "0 0",
        maskRepeat: "no-repeat",
      };
    } else if (mask.inverted) {
      // Inverted oval: full white frame with ellipse hole
      const maskSvg = `
        <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
          <defs>
            <mask id="${maskId}-oval-inv">
              <rect width="${width}" height="${height}" fill="white"/>
              <ellipse cx="${cx}" cy="${cy}" rx="${rx}" ry="${ry}" fill="rgb(${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)})"/>
            </mask>
          </defs>
          <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-oval-inv)"/>
        </svg>
      `.trim().replace(/\s+/g, ' ');
      return {
        clipPath: `ellipse(${rx}px ${ry}px at ${cx}px ${cy}px)`,
        maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
        maskSize: `${width}px ${height}px`,
        maskPosition: "0 0",
        maskRepeat: "no-repeat",
        invertedFeather: true,
      };
    } else {
      // Normal oval ΓÇö use SVG mask when opacity < 1
      if (maskOpacity < 1) {
        const maskSvg = `
          <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
            <defs>
              <mask id="${maskId}-oval-basic">
                <rect width="${width}" height="${height}" fill="rgb(${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)})"/>
                <ellipse cx="${cx}" cy="${cy}" rx="${rx}" ry="${ry}" fill="white"/>
              </mask>
            </defs>
            <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-oval-basic)"/>
          </svg>
        `.trim().replace(/\s+/g, ' ');
        return {
          clipPath: `ellipse(${rx}px ${ry}px at ${cx}px ${cy}px)`,
          maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
          maskSize: `${width}px ${height}px`,
          maskPosition: "0 0",
          maskRepeat: "no-repeat",
        };
      }
      return {
        clipPath: `ellipse(${rx}px ${ry}px at ${cx}px ${cy}px)`
      };
    }
  } else if (mask.type === "rectangle") {
    let x = mask.x || 0;
    let y = mask.y || 0;
    let w = mask.width || width;
    let h = mask.height || height;
    
    const expansion = mask.expansion || 0;
    const centerX = x + w / 2;
    const centerY = y + h / 2;
    x = centerX - (w / 2 + expansion);
    y = centerY - (h / 2 + expansion);
    w = w + expansion * 2;
    h = h + expansion * 2;
    
    // Rectangle with feather ΓÇö same SVG mask + feGaussianBlur as custom polygon
    if (feather > 0 && w > 0 && h > 0) {
      const filterId = `${maskId}-rect-feather`;
      if (mask.inverted) {
        // Inverted: full white frame minus blurred rect
        const maskSvg = `
          <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
            <defs>
              <filter id="${filterId}" x="-50%" y="-50%" width="200%" height="200%">
                <feGaussianBlur in="SourceGraphic" stdDeviation="${feather}"/>
              </filter>
              <mask id="${maskId}-rect-mask-inv">
                <rect width="${width}" height="${height}" fill="white"/>
                <rect x="${x}" y="${y}" width="${w}" height="${h}" fill="rgb(${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)})" filter="url(#${filterId})"/>
              </mask>
            </defs>
            <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-rect-mask-inv)"/>
          </svg>
        `.trim().replace(/\s+/g, ' ');
        return {
          feather,
          maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
          maskSize: `${width}px ${height}px`,
          maskPosition: "0 0",
          maskRepeat: "no-repeat",
        };
      }
      // Normal: blurred rect = visible area with soft edges
      const maskSvg = `
        <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
          <defs>
            <filter id="${filterId}" x="-50%" y="-50%" width="200%" height="200%">
              <feGaussianBlur in="SourceGraphic" stdDeviation="${feather}"/>
            </filter>
            <mask id="${maskId}-rect-mask">
              <rect width="${width}" height="${height}" fill="rgb(${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)})"/>
              <rect x="${x}" y="${y}" width="${w}" height="${h}" fill="white" filter="url(#${filterId})"/>
            </mask>
          </defs>
          <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-rect-mask)"/>
        </svg>
      `.trim().replace(/\s+/g, ' ');
      return {
        feather,
        maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
        maskSize: `${width}px ${height}px`,
        maskPosition: "0 0",
        maskRepeat: "no-repeat",
      };
    }
    
    const r = mask.cornerRadius || 0;
    const insetStr = r > 0
      ? `inset(${y}px ${width - x - w}px ${height - y - h}px ${x}px round ${r}px)`
      : `inset(${y}px ${width - x - w}px ${height - y - h}px ${x}px)`;

    if (mask.inverted) {
      // Inverted rect: full white frame with rect hole
      const maskSvg = `
        <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
          <defs>
            <mask id="${maskId}-rect-inv">
              <rect width="${width}" height="${height}" fill="white"/>
              <rect x="${x}" y="${y}" width="${w}" height="${h}" fill="rgb(${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)})"/>
            </mask>
          </defs>
          <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-rect-inv)"/>
        </svg>
      `.trim().replace(/\s+/g, ' ');
      return {
        clipPath: insetStr,
        maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
        maskSize: `${width}px ${height}px`,
        maskPosition: "0 0",
        maskRepeat: "no-repeat",
        invertedFeather: true,
      };
    }

    // Normal rectangle ΓÇö use SVG mask when opacity < 1
    if (maskOpacity < 1) {
      const maskSvg = `
        <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
          <defs>
            <mask id="${maskId}-rect-basic">
              <rect width="${width}" height="${height}" fill="rgb(${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)},${Math.round((1-maskOpacity)*255)})"/>
              <rect x="${x}" y="${y}" width="${w}" height="${h}" fill="white"${r > 0 ? ` rx="${r}" ry="${r}"` : ''}/>
            </mask>
          </defs>
          <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-rect-basic)"/>
        </svg>
      `.trim().replace(/\s+/g, ' ');
      return {
        clipPath: insetStr,
        maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
        maskSize: `${width}px ${height}px`,
        maskPosition: "0 0",
        maskRepeat: "no-repeat",
      };
    }

    return { clipPath: insetStr };
  }

  return {};
};

/**
 * Union all ENABLED masks into a single SVG luminance mask (matching the
 * native runtime's `combined_coverage` = union/max). Each mask contributes its
 * own per-pixel visibility as a grayscale layer; layers are combined with
 * `mix-blend-mode: lighten` (= max of luminance) so the result equals the
 * runtime's union of mask visibility:
 *
 *   normal:   layer = gray(1-opacity) outside, white inside
 *   inverted: layer = white outside, gray(1-opacity) inside
 *
 * Feather contract (identical to the runtime): the slider value IS the visible
 * transition width, so σ = feather/2 — feGaussianBlur stdDeviation is feather/2
 * here and the runtime uses erf with σ = ½·feather. The overlay guide ring at
 * +feather therefore marks where the ramp actually ends.
 */
export const getCombinedMaskStyle = (
  masks: Mask[],
  width: number,
  height: number,
  maskId: string,
): { maskImage?: string; maskSize?: string; maskPosition?: string; maskRepeat?: string; clipPath?: string } => {
  const enabled = masks.filter((m) => m.enabled && (m.type !== "custom" || (m.points && m.points.length >= 3)));
  if (enabled.length === 0) return {};

  const layers: string[] = [];
  const filterDefs: string[] = [];
  enabled.forEach((mask, i) => {
    const maskOpacity = (mask.opacity ?? 100) / 100;
    const g = Math.round((1 - maskOpacity) * 255);
    const feather = mask.feather || 0;
    const filterId = `${maskId}-m${i}-blur`;

    let shape = "";
    if (mask.type === "oval") {
      const expansion = mask.expansion || 0;
      const rx = Math.max(0, mask.radiusX + expansion);
      const ry = Math.max(0, mask.radiusY + expansion);
      shape = `<ellipse cx="${mask.centerX}" cy="${mask.centerY}" rx="${rx}" ry="${ry}"/>`;
    } else if (mask.type === "rectangle") {
      const expansion = mask.expansion || 0;
      let x = mask.x || 0;
      let y = mask.y || 0;
      let w = mask.width || 0;
      let h = mask.height || 0;
      const cx = x + w / 2;
      const cy = y + h / 2;
      x = cx - (w / 2 + expansion);
      y = cy - (h / 2 + expansion);
      w = w + expansion * 2;
      h = h + expansion * 2;
      const r = mask.cornerRadius || 0;
      shape = `<rect x="${x}" y="${y}" width="${w}" height="${h}"${r > 0 ? ` rx="${r}" ry="${r}"` : ""}/>`;
    } else if (mask.type === "custom") {
      const pts = mask.points || [];
      const hasHandles = pts.some((p) => p.handleIn || p.handleOut);
      const expansion = mask.expansion || 0;
      if (expansion > 0) {
        // Dilation: fill ∪ round-join stroke of width 2e is the EXACT disc
        // dilation of the shape — identical to the native SDF `d - e`.
        // Strokes need a concrete path/polygon; flatten handles if present.
        const flat = hasHandles
          ? flattenMaskPoints(pts)
          : pts.map((p) => ({ x: p.x, y: p.y }));
        const d = `M ${flat.map((p) => `${p.x} ${p.y}`).join(" L ")} Z`;
        shape = `<path d="${d}" stroke-width="${expansion * 2}" stroke-linejoin="round" stroke-linecap="round"/>`;
      } else if (expansion < 0) {
        // Erosion: miter vertex offset (native SDF `d - e` shrinks by |e|).
        // Collapses to empty coverage when the offset self-intersects — the
        // native SDF behaves the same way (no coverage inside).
        const flat = hasHandles
          ? flattenMaskPoints(pts)
          : pts.map((p) => ({ x: p.x, y: p.y }));
        const eroded = erodePolygon(flat, -expansion);
        shape = eroded
          ? `<polygon points="${eroded.map((p) => `${p.x} ${p.y}`).join(" ")}"/>`
          : "";
      } else if (hasHandles) {
        let d = `M ${pts[0].x} ${pts[0].y}`;
        for (let k = 1; k < pts.length; k++) {
          const prev = pts[k - 1];
          const curr = pts[k];
          const cp1 = prev.handleOut || prev;
          const cp2 = curr.handleIn || curr;
          if (prev.handleOut || curr.handleIn) {
            d += ` C ${cp1.x} ${cp1.y} ${cp2.x} ${cp2.y} ${curr.x} ${curr.y}`;
          } else {
            d += ` L ${curr.x} ${curr.y}`;
          }
        }
        const last = pts[pts.length - 1];
        const first = pts[0];
        const cp1 = last.handleOut || last;
        const cp2 = first.handleIn || first;
        if (last.handleOut || first.handleIn) {
          d += ` C ${cp1.x} ${cp1.y} ${cp2.x} ${cp2.y} ${first.x} ${first.y}`;
        }
        d += " Z";
        shape = `<path d="${d}"/>`;
      } else {
        shape = `<polygon points="${pts.map((p) => `${p.x} ${p.y}`).join(" ")}"/>`;
      }
    }

    const blurredShape =
      feather > 0 ? `<g filter="url(#${filterId})">${shape}</g>` : shape;
    const rectFill = mask.inverted ? "white" : `rgb(${g},${g},${g})`;
    const shapeFill = mask.inverted ? `rgb(${g},${g},${g})` : "white";
    const filterDef =
      feather > 0
        ? `<filter id="${filterId}" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur in="SourceGraphic" stdDeviation="${feather / 2}"/></filter>`
        : "";
    const shapeWithFill = blurredShape
      .replace(/^<(\w+)/, `<$1 fill="${shapeFill}"`)
      // Dilated shapes carry a stroke-width (the round-join stroke IS the
      // dilation) — it must be painted with the same luminance as the fill.
      .replace('stroke-width=', `stroke="${shapeFill}" stroke-width=`);
    layers.push(
      `<g style="mix-blend-mode: lighten"><rect width="${width}" height="${height}" fill="${rectFill}"/>${shapeWithFill}</g>`,
    );
    if (filterDef) filterDefs.push(filterDef);
  });

  const defs = filterDefs.join("");
  const layerBodies = layers.join("");
  const maskSvg = `
    <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
      <defs>${defs}<mask id="${maskId}-union">
        <rect width="${width}" height="${height}" fill="black"/>
        ${layerBodies}
      </mask></defs>
      <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-union)"/>
    </svg>
  `.trim().replace(/\s+/g, " ");

  return {
    maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
    maskSize: `${width}px ${height}px`,
    maskPosition: "0 0",
    maskRepeat: "no-repeat",
  };
};

export const Video = ({
  item,
  options
}: {
  item: IVideo;
  options: SequenceItemOptions;
}) => {
  const { fps, mutedTrackIds, owningTrackId, size: canvasSize } = options;
  const details = item.details || {};

  // Rotoscope subject: a cutout clip driven by a browser-native matte set.
  // Replaces the raw <video>/GPU media with a canvas that composites the
  // IndexedDB matte via destination-in — the single shared path used by
  // live preview, preview-cache bakes, and native export.
  const rotoSetId = ((item as any).rotoscopeMatteSetId ??
    (details as any).rotoscopeMatteSetId) as string | undefined;
  const rotoVersion = ((item as any).rotoscopeMatteVersion ??
    (details as any).rotoscopeMatteVersion) as number | null;
  const isRotoSubject =
    Boolean(rotoSetId) &&
    ((item as any).isRotoscopeSubject === true ||
      (details as any).isRotoscopeSubject === true) &&
    typeof details.src === "string";

  const renderRotoSubject = (): React.ReactNode => (
    <RotoSubjectVideo
      src={details.src as string}
      setId={rotoSetId as string}
      version={rotoVersion ?? 1}
      width={width}
      height={height}
      fps={fps}
      trimFromMs={(item.trim?.from as number) ?? 0}
      speedLUT={speedLUT}
      maskStyle={gpuMaskStyle}
      className="w-full h-full"
    />
  );

  // Compute disabled flag early — early return moves below all hooks
  const isDisabled = details.enabled === false;

  const playbackRate = (details as any).playbackRate || 1;
  
  const masksData = (details as any).masks as ClipMasks | undefined;
  const blendMode = (details as any).blendMode as string;
  const timeRemap = (details as any).timeRemap as number;
  const effectivePlaybackRate = Math.max(0.0625, timeRemap ? (timeRemap / 100) * playbackRate : playbackRate);

  // === KEYFRAMED SPEED (Time Remapping) ===
  const currentFrame = useCurrentFrame();
  const { getTrack } = useKeyframeStore();
  const speedTrack = getTrack(item.id, "timeRemap");
  const hasSpeedKeyframes = speedTrack && speedTrack.keyframes.length > 1;

  // Build lookup table: output frame -> source time (ms)
  const clipDurationMs = (item.display?.to ?? 0) - (item.display?.from ?? 0);
  const speedLUT = useMemo(() => {
    if (!hasSpeedKeyframes || !speedTrack || clipDurationMs <= 0) return null;
    return buildSourceTimeLUT(speedTrack, clipDurationMs, fps);
  }, [hasSpeedKeyframes, speedTrack, clipDurationMs, fps]);

  // Compute source time for current frame from LUT
  const sourceTimeMs = speedLUT ? speedLUT[Math.min(currentFrame, speedLUT.length - 1)] : 0;
  const sourceTimeSec = sourceTimeMs / 1000;

  // Seek raw <video> element to computed source time
  const speedVideoRef = useRef<HTMLVideoElement>(null);

  // === KEYFRAMED BUILT-INS (volume / adjustments) — render-time sampling ===
  // Same evaluated state as the RAF driver; items re-render per frame so we
  // sample directly. Returns null (stable) when nothing is animated, keeping
  // downstream memos intact for non-animated clips.
  const rtValues = sampleRuntimeClipValues(item.id, (currentFrame / fps) * 1000);

  useLayoutEffect(() => {
    if (speedVideoRef.current && hasSpeedKeyframes) {
      const seekTime = ((item.trim?.from ?? 0) / 1000) + sourceTimeSec;
      if (Math.abs(speedVideoRef.current.currentTime - seekTime) > 0.01) {
        speedVideoRef.current.currentTime = seekTime;
      }
    }
  }, [sourceTimeSec, hasSpeedKeyframes, item.trim?.from]);

  // === APPLY ALL EFFECTS ===
  // Read from ENGINE STATE with reactive subscription.
  // Only re-renders when appliedEffects actually changes (not on
  // every SET_PLAYHEAD dispatch which fires 60x/sec during playback).
  // Change detection is reference/length/param-object identity — the old
  // JSON.stringify-per-dispatch hash allocated a full string of the effects
  // array on EVERY store change for EVERY video clip on the timeline. The
  // reducer replaces appliedEffects (and effect params objects) only when
  // an effect actually changes, so identity checks are sufficient.
  const [engineAppliedEffects, setEngineAppliedEffects] = useState<AppliedEffect[]>([]);
  
  useEffect(() => {
    let lastRef: AppliedEffect[] | null = null;
    const effectsChanged = (effects: AppliedEffect[]): boolean => {
      if (effects === lastRef) return false;
      if (!lastRef || effects.length !== lastRef.length) return true;
      for (let i = 0; i < effects.length; i++) {
        if (effects[i] !== lastRef[i] || effects[i].params !== lastRef[i].params) return true;
      }
      return false;
    };
    const unsubscribe = engineStore.subscribe(() => {
      const clip = selectClipById(item.id)(engineStore.getState());
      const effects = (clip?.appliedEffects || []) as AppliedEffect[];
      if (effectsChanged(effects)) {
        lastRef = effects;
        setEngineAppliedEffects(effects);
      }
    }, { skipPlayhead: true });
    
    // Initial read
    const clip = selectClipById(item.id)(engineStore.getState());
    const effects = (clip?.appliedEffects || []) as AppliedEffect[];
    lastRef = effects;
    setEngineAppliedEffects(effects);
    
    return unsubscribe;
  }, [item.id]);
  
  // Use reactive engine data, fallback to timeline
  let appliedEffects: AppliedEffect[] | undefined = engineAppliedEffects;
  
  if (!appliedEffects || appliedEffects.length === 0) {
    appliedEffects = (item as any).appliedEffects as AppliedEffect[] | undefined;
  }
  if (!appliedEffects || appliedEffects.length === 0) {
    appliedEffects = (details as any).appliedEffects as AppliedEffect[] | undefined;
  }

  // Merge adjustment layer effects (from context)
  const adjustmentEffectsMap = useContext(AdjustmentLayerContext);
  const adjustmentFx = adjustmentEffectsMap.get(item.id) ?? [];
  const baseAppliedEffects = useMemo(
    () => [...(appliedEffects ?? []), ...adjustmentFx],
    [appliedEffects, adjustmentFx]
  );
  // CSS-path preview parity (spec Phase 14/15): layer keyframe-evaluated
  // params over static params here so NON-GPU (CSS filter) effects animate
  // too. Identity is preserved when no overrides exist, so clips without
  // animated effects keep their memoized filter chains.
  const effectOverridesRefCss = useEffectParamOverrides();
	useEffectParamOverridesVersion(); // paused-scrub re-render subscription
  const cssOverride = effectOverridesRefCss?.current.get(item.id);
  const allAppliedEffects =
    !cssOverride || Object.keys(cssOverride).length === 0
      ? baseAppliedEffects
      : baseAppliedEffects.map(eff =>
          cssOverride[eff.id]
            ? { ...eff, params: { ...eff.params, ...cssOverride[eff.id] } }
            : eff
        );
  // ── Compare view: the "original" half ─────────────────────────────────
  // A compare view renders the SAME source frame twice: graded and
  // ungraded. The ungraded half is a DIFFERENT RENDER INPUT — the effect
  // stack without the grade — not a copy of the graded one. See
  // `player/monitor-compare.tsx`.
  const compareUngraded = useMonitorCompare().side === "original";
  const renderEffects = useMemo(
    () =>
      compareUngraded
        ? (allAppliedEffects ?? []).filter(
            (eff) => !GRADING_EFFECT_KINDS.has(eff.kind),
          )
        : allAppliedEffects,
    [allAppliedEffects, compareUngraded],
  );

  // Memoize effect processing: builds CSS filter chains and inline styles.
  // Without this, every render of the video clip rebuilds the filter string,
  // which is wasted work when appliedEffects hasn'''t changed.
  const effectResult = useMemo(
    () => computeFilterChain(renderEffects, details, rtValues),
    [renderEffects, (details as any).brightness, (details as any).contrast, (details as any).saturation, rtValues]
  );

  const combinedFilter = effectResult.combinedFilter;
  const effectStyles = effectResult.effectStyles;
  const hasLumetri = effectResult.hasLumetri;
  
  const isTrackMuted = Boolean(owningTrackId && mutedTrackIds?.has(owningTrackId));
  // details.volume is percent 0–200 (100 = unity — the ONE shared volume
  // parameter, see setVolume in engine/commands.ts). Convert to gain here.
  let baseVolume = Math.max(0, Math.min(2, Number(details.volume ?? 100) / 100));
  // Keyframed volume wins over the static value while animating (rtValues are percent).
  if (rtValues?.volume != null) baseVolume = Math.max(0, Math.min(2, rtValues.volume / 100));
  // When this clip carries live (production) audio effects, previewAudioMixer
  // is the authoritative audio path. Keep the native <Video> mounted but
  // silence it (volume 0) so its audio isn't doubled by the processed graph.
  const liveAudioEffects = (engineStore.getState().clips?.[item.id]?.appliedEffects ?? [])
    .filter((e: any) => e.enabled !== false && isAudioEffectLive(e.kind));
  const drivenByMixer = liveAudioEffects.length > 0;
  const effectiveVolume = isTrackMuted || drivenByMixer ? 0 : baseVolume;
  // Element-level invariant: extracted-audio videos must never emit their own
  // embedded audio on any pipeline (normal RemotionVideo, raw <video>, GPU).
  // isSelfAudioMuted covers volume===0 and companion-exists regardless of volume.
  const selfAudioMuted =
    effectiveVolume === 0 ||
    isSelfAudioMuted(
      item as unknown as import("../../engine/engine-core").Clip,
      engineStore.getState() as unknown as import("../../engine/engine-core").Project
    );

  const startFrame = Math.floor(((item.trim?.from ?? 0) / 1000) * fps);
  const endFrame = Math.floor(((item.trim?.to ?? 0) / 1000) * fps);
  // Live-path boundary hold (Bug B): keep the <video> element mounted past the
  // clip's logical end so its last frame covers the next clip's <video> seek
  // gap at a plain cut. The wrapper <Sequence> duration is already extended by
  // boundaryHoldFrames in base-sequence.tsx; extend RemotionVideo's endAt to
  // match, otherwise Remotion unmounts the <video> at the logical end while the
  // wrapper stays mounted (black frame: wrap:Y vid:N).
  const holdEndFrame =
    (endFrame || startFrame + 1) + (options.boundaryHoldFrames ?? 0);

  // Fix 4: during the boundary hold (playhead past the clip's logical end),
  // pin the <video> to its last decoded frame so the outgoing clip keeps
  // showing its final frame instead of going black (Remotion blanks past
  // endAt). The wrapper Sequence is extended by boundaryHoldFrames; we clamp
  // the element rather than seeking past the source end.
  const containerDivRef = useRef<HTMLDivElement>(null);
  const heldVideoElRef = useRef<HTMLVideoElement | null>(null);
  const wasClampingRef = useRef(false);
  const logicalEndFrame = endFrame - startFrame;
  useLayoutEffect(() => {
    if (!options.boundaryHoldFrames || options.boundaryHoldFrames <= 0) {
      heldVideoElRef.current = null;
      wasClampingRef.current = false;
      return;
    }
    if (currentFrame > logicalEndFrame) {
      // Phase 3b — SEEK-FREE boundary hold. The outgoing clip is frozen at the
      // frame it is ALREADY displaying. The media-following player is paused
      // during the hold (Fix 1), so the <video> does not advance past its last
      // decoded frame and never enters a `seeking` state. Forcing el.currentTime
      // here was the residual cut artifact: the pin-seek threw A into `seeking`
      // for one frame, dropping canPaintFrame(A) and opening a presentation hole
      // (emptyWindow / rogue frame). We now keep A exactly where it is and let B
      // take over when it becomes paintable. The <video> element stays mounted
      // via the endAt extension (holdEndFrame) so it cannot unmount to black.
      const el =
        heldVideoElRef.current ??
        (containerDivRef.current?.querySelector("video") as HTMLVideoElement | null) ??
        null;
      heldVideoElRef.current = el;
      // Diagnostic only: prove zero clamp seeks occur (never assigned).
      handoffTelemetry.clampSeekingNow = false;
      if (!wasClampingRef.current) {
        handoffTelemetry.clampSeekCount = 0;
        console.warn("[Cut:HOLD-FREEZE]", {
          note: "outgoing hold entered (seek-free)",
          clipId: (item as { id?: string })?.id ?? null,
          outgoingCurrentTimeMs:
            el?.currentTime != null ? +(el.currentTime * 1000).toFixed(1) : null,
          outgoingSeeking: !!el?.seeking,
          canPaintFrameOut:
            !!(el && (el.readyState ?? -1) >= 2 && (el.videoWidth ?? 0) > 0 && el.seeking !== true && el.currentTime != null && el.currentTime >= 0),
        });
      }
      wasClampingRef.current = true;
    } else {
      if (wasClampingRef.current) {
        console.warn("[Cut:HOLD-FREEZE]", {
          note: "outgoing hold exited",
          clipId: (item as { id?: string })?.id ?? null,
        });
      }
      heldVideoElRef.current = null;
      wasClampingRef.current = false;
    }
  }, [currentFrame, logicalEndFrame, fps, options.boundaryHoldFrames]);

  // Cut handoff release timing: the clamp holds for the whole fixed
  // boundary-hold window; the outgoing clip unmounts when its extended Sequence
  // ends — that is the moment the lingering last frame stops. Capture it so
  // [Cut:SEAM-RELEASE] can compare it against the incoming's first paint.
  useEffect(() => {
    return () => {
      if (wasClampingRef.current) {
        cutReleaseTelemetry.outgoingClampReleasedAt = performance.now();
        logCutRelease();
      }
    };
  }, []);

  const crop = details?.crop || {
    x: 0,
    y: 0,
    width: details.width || canvasSize?.width || 1920,
    height: details.height || canvasSize?.height || 1080
  };

  const mediaStyle = calculateMediaStyles(details, crop, canvasSize);
  const width = canvasSize?.width || 1920;
  const height = canvasSize?.height || 1080;
  
  // Memoize mask lookup and SVG-string generation (the encodeURIComponent
  // for inline SVG is expensive when recomputed on every frame).
  const maskStyle = useMemo(
    () => getCombinedMaskStyle(masksData?.masks ?? [], width, height, item.id),
    [masksData, width, height, item.id],
  );
  const hasMaskImage = !!maskStyle.maskImage;
  const isInverted = false;
  const maskOpacity = 1;
  const showClipPath = undefined;

const containerStyle: React.CSSProperties = {
    ...mediaStyle,
transformOrigin: "center center",
    // Always apply CSS filter as baseline fallback
    // GpuVideoWrapper overlays WebGL when GPU works, falls back to CSS when it fails
    filter: combinedFilter || undefined,
    ...effectStyles,
  };
  
  // Video style - for non-GPU path, includes clip paths and mask
  const videoStyle: React.CSSProperties = {
    width: "100%",
    height: "100%",
    ...(showClipPath ? { clipPath: showClipPath } : {}),
    ...(hasMaskImage ? {
      maskImage: maskStyle.maskImage,
      WebkitMaskImage: maskStyle.maskImage,
      maskSize: maskStyle.maskSize,
      WebkitMaskSize: maskStyle.maskSize,
      maskPosition: maskStyle.maskPosition,
      WebkitMaskPosition: maskStyle.maskPosition,
      maskRepeat: "no-repeat",
      WebkitMaskRepeat: "no-repeat",
    } : {}),
  };

  // Mask-only style for GPU path - applied to GpuVideoWrapper container to clip the canvas
  const gpuMaskStyle: React.CSSProperties = {
    ...(showClipPath ? { clipPath: showClipPath } : {}),
    ...(hasMaskImage ? {
      maskImage: maskStyle.maskImage,
      WebkitMaskImage: maskStyle.maskImage,
      maskSize: maskStyle.maskSize,
      WebkitMaskSize: maskStyle.maskSize,
      maskPosition: maskStyle.maskPosition,
      WebkitMaskPosition: maskStyle.maskPosition,
      maskRepeat: "no-repeat",
      WebkitMaskRepeat: "no-repeat",
    } : {}),
  };

  // Prepare effects for rendering
  // Check both enabled flag AND __muted param (FX toggle sets __muted)
  // Keyframe-evaluated effect params (spec Phase 14/15) are merged over the
  // static params here — the renderer still receives ONE params object per
  // effect, in existing stack order. This map is recomputed every frame
  // (the ref is written by useKeyframePlayback's RAF loop), so animated
  // values reach the GPU pipeline without React state updates.
  const effectOverridesRef = useEffectParamOverrides();
	useEffectParamOverridesVersion(); // paused-scrub re-render subscription

  const gpuEffects = renderEffects?.map(eff => ({
    id: eff.id,
    kind: eff.kind,
    params: mergeEffectParams(effectOverridesRef, item.id, eff.id, eff.params),
    enabled: eff.enabled !== false && !(eff.params?.__muted),
  })) || [];

  // Global grading state — OFF on the ungraded half of a compare view.
  const globalGradingState = useEngineSelector((s) => s.globalGrading);
  const globalGrading = compareUngraded ? undefined : globalGradingState;

  // Early return AFTER all hooks — React Rules of Hooks satisfied
  if (isDisabled) return null;

  // Use GPU path if effects exist OR global grading is enabled.
  // Local pre-render (details.rendered === true) takes the flat
  // fast path: src is a baked blob, so skip the GPU pipeline
  // entirely. This is the smooth-playback fast path the
  // timeline Render action enables.
  const isLocallyRendered = (details as any)?.rendered === true;
  const effectiveEffects = isLocallyRendered ? [] : renderEffects;

  const useGpu = !isLocallyRendered && (globalGrading?.enabled || (effectiveEffects && effectiveEffects.length > 0 && effectiveEffects.some(eff => isGpuCapable(eff.kind))));

  // ─── Effect masking (canonical mask system, target = applied effect) ───
  // Semantic contract: output = mix(base, effected, maskCoverage) — the mask
  // is a spatial selector for the effect; the effect implementation itself is
  // untouched. Realized as stacked DOM layers that reuse the canonical CSS
  // mask evaluator (getMaskStyle), so oval/rect/freeform geometry, feather,
  // expansion, opacity and inversion behave exactly like opacity masks.
  const effectMaskLayers = useMemo(() => {
    if (isLocallyRendered || hasSpeedKeyframes) return [] as {
      effectId: string;
      layerFilter: string;
      layerStyles: Record<string, string | number>;
      layerGpuEffects: { kind: string; params: Record<string, unknown>; enabled: boolean }[];
      maskCss: React.CSSProperties;
    }[];
    const bagOf = (eff: AppliedEffect) => (eff.params as any)?.effectMasks as ClipMasks | undefined;
    const isActiveFx = (eff: any) =>
      (eff as any).enabled !== false && !eff.params?.__muted && !!bagOf(eff)?.masks?.some(m => m.enabled);
    // At most 3 masked effects per clip (each adds one GPU context + media element).
    const activeMasked = (renderEffects || []).filter(isActiveFx).slice(0, 3);
    if (activeMasked.length === 0) return [];
    const maskedIds = new Set(activeMasked.map(e => e.id));
    return activeMasked.map((masked, idx) => {
      // Cumulative stack for this layer: every effect except LATER masked
      // effects (earlier masked effects included). Stacking these layers over
      // the base reproduces sequential mix() semantics for the whole stack.
      const fxList = (renderEffects || []).filter(
        e => !maskedIds.has(e.id) ||
          activeMasked.findIndex(m => m.id === e.id) <= idx
      );
      const chain = computeFilterChain(fxList, details, rtValues);
      const gpuFx = fxList.map(eff => ({
        kind: eff.kind,
        params: mergeEffectParams(effectOverridesRef, item.id, eff.id, eff.params),
        enabled: (eff as any).enabled !== false && !(eff.params?.__muted),
      }));
      const bag = bagOf(masked)!;
      const ms = getCombinedMaskStyle(bag.masks.filter(x => x.enabled), width, height, `fx-${masked.id}`);
      const maskCss: React.CSSProperties = {
        ...(ms.clipPath ? { clipPath: ms.clipPath } : {}),
        ...(ms.maskImage ? {
          maskImage: ms.maskImage,
          WebkitMaskImage: ms.maskImage,
          maskSize: ms.maskSize,
          WebkitMaskSize: ms.maskSize,
          maskPosition: ms.maskPosition,
          WebkitMaskPosition: ms.maskPosition,
          maskRepeat: "no-repeat" as const,
          WebkitMaskRepeat: "no-repeat" as const,
        } : {}),
      };
      return {
        effectId: masked.id,
        layerFilter: chain.combinedFilter || undefined as unknown as string,
        layerStyles: chain.effectStyles,
        layerGpuEffects: gpuFx,
        maskCss,
      };
    });
  }, [renderEffects, isLocallyRendered, hasSpeedKeyframes, details, rtValues, effectOverridesRef, item.id, width, height]);

  // Base-layer effect list: every effect except the masked ones.
  const baseLayerEffects = useMemo(() => {
    if (effectMaskLayers.length === 0) return renderEffects;
    const maskedIds = new Set((renderEffects || []).filter(eff =>
      (eff as any).enabled !== false && !eff.params?.__muted &&
      !!((eff.params as any)?.effectMasks as ClipMasks | undefined)?.masks?.some(m => m.enabled)
    ).map(e => e.id));
    return (renderEffects || []).filter(e => !maskedIds.has(e.id));
  }, [renderEffects, effectMaskLayers]);

  const children = (() => {
    // Layered compositing path (only when at least one effect carries masks).
    if (effectMaskLayers.length > 0) {
      const baseChain = computeFilterChain(baseLayerEffects, details, rtValues);
      const baseGpuEffects = (baseLayerEffects || []).map(eff => ({
        id: eff.id,
        kind: eff.kind,
        params: mergeEffectParams(effectOverridesRef, item.id, eff.id, eff.params),
        enabled: (eff as any).enabled !== false && !(eff.params?.__muted),
      }));
      const baseContainerStyle: React.CSSProperties = {
        ...mediaStyle,
        transformOrigin: "center center",
        filter: baseChain.combinedFilter || undefined,
        ...baseChain.effectStyles,
      };
      const renderBaseMedia = () =>
        isRotoSubject ? (
          renderRotoSubject()
        ) : hasSpeedKeyframes ? (
          <video
            ref={speedVideoRef}
            src={details.src as string}
            style={{ width: "100%", height: "100%", objectFit: "cover", ...videoStyle }}
            muted={selfAudioMuted}
            crossOrigin="anonymous"
            preload="auto"
          />
        ) : useGpu ? (
          <GpuVideoWrapper
            width={width}
            height={height}
            effects={baseGpuEffects}
            globalGrading={globalGrading}
            className="w-full h-full"
            maskStyle={gpuMaskStyle}
          >
            <RemotionVideo
              startFrom={startFrame}
              endAt={holdEndFrame}
              playbackRate={effectivePlaybackRate}
              src={details.src as string}
              volume={effectiveVolume}
              muted={selfAudioMuted}
              crossOrigin="anonymous"
              onError={(e) => handleVideoError(e, { clipId: item.id, src: details.src as string })}
              style={{ width: "100%", height: "100%" }}
            />
          </GpuVideoWrapper>
        ) : (
          <RemotionVideo
            startFrom={startFrame}
            endAt={holdEndFrame}
            playbackRate={effectivePlaybackRate}
            src={details.src as string}
            volume={effectiveVolume}
            muted={selfAudioMuted}
            crossOrigin="anonymous"
            onError={(e) => handleVideoError(e, { clipId: item.id, src: details.src as string })}
            style={videoStyle}
          />
        );
      return (
        <AbsoluteFill>
          <div
            className={`video-item video-${item.id}`}
            style={baseContainerStyle}
            ref={containerDivRef}
          >
            {renderBaseMedia()}
            {isInverted && !hasMaskImage && (
              <div
                className="absolute inset-0"
                style={{
                  clipPath: maskStyle.clipPath,
                  opacity: maskOpacity,
                  background: "black",
                }}
              />
            )}
          </div>
          {/* One layer per masked effect: full cumulative effect stack,
              CSS-masked by that effect's canonical mask evaluation. Duplicated
              media is muted so audio is never doubled. */}
          {effectMaskLayers.map(layer => (
            <AbsoluteFill key={`fx-mask-${layer.effectId}`} style={layer.maskCss}>
              <div
                className={`video-item video-${item.id}-fxmask-${layer.effectId}`}
                style={{
                  ...mediaStyle,
                  transformOrigin: "center center",
                  filter: layer.layerFilter,
                  ...layer.layerStyles,
                }}
              >
                {isRotoSubject ? (
                  renderRotoSubject()
                ) : useGpu ? (
                  <GpuVideoWrapper
                    width={width}
                    height={height}
                    effects={layer.layerGpuEffects}
                    globalGrading={globalGrading}
                    className="w-full h-full"
                    maskStyle={gpuMaskStyle}
                  >
                    <RemotionVideo
                      startFrom={startFrame}
                      endAt={holdEndFrame}
                      playbackRate={effectivePlaybackRate}
                      src={details.src as string}
                      volume={0}
                      muted
                      crossOrigin="anonymous"
                      onError={(e) => handleVideoError(e, { clipId: item.id, src: details.src as string })}
                      style={{ width: "100%", height: "100%" }}
                    />
                  </GpuVideoWrapper>
                ) : (
                  <RemotionVideo
                    startFrom={startFrame}
                    endAt={holdEndFrame}
                    playbackRate={effectivePlaybackRate}
                    src={details.src as string}
                    volume={0}
                    muted
                    crossOrigin="anonymous"
                    onError={(e) => handleVideoError(e, { clipId: item.id, src: details.src as string })}
                    style={videoStyle}
                  />
                )}
              </div>
            </AbsoluteFill>
          ))}
        </AbsoluteFill>
      );
    }
    return (
      <AbsoluteFill>
        <div
          className={`video-item video-${item.id}`}
          style={containerStyle}
          ref={containerDivRef}
        >
          {isRotoSubject ? (
            renderRotoSubject()
          ) : hasSpeedKeyframes ? (
            <video
              ref={speedVideoRef}
              src={details.src as string}
              style={{ width: "100%", height: "100%", objectFit: "cover", ...videoStyle }}
              muted={selfAudioMuted}
              crossOrigin="anonymous"
              preload="auto"
            />
          ) : useGpu ? (
            <GpuVideoWrapper
              width={width}
              height={height}
              effects={gpuEffects}
              globalGrading={globalGrading}
              className="w-full h-full"
              maskStyle={gpuMaskStyle}
            >
              <RemotionVideo
                startFrom={startFrame}
                endAt={holdEndFrame}
                playbackRate={effectivePlaybackRate}
                src={details.src as string}
                volume={effectiveVolume}
                muted={selfAudioMuted}
                crossOrigin="anonymous"
                onError={(e) => handleVideoError(e, { clipId: item.id, src: details.src as string })}
                style={{ width: "100%", height: "100%" }}
              />
            </GpuVideoWrapper>
          ) : (
            <RemotionVideo
              startFrom={startFrame}
              endAt={holdEndFrame}
              playbackRate={effectivePlaybackRate}
              src={details.src as string}
              volume={effectiveVolume}
              muted={selfAudioMuted}
              crossOrigin="anonymous"
              onError={(e) => handleVideoError(e, { clipId: item.id, src: details.src as string })}
              style={videoStyle}
            />
          )}
          {isInverted && !hasMaskImage && (
            <div
              className="absolute inset-0"
              style={{
                clipPath: maskStyle.clipPath,
                opacity: maskOpacity,
                background: "black",
              }}
            />
          )}
        </div>
      </AbsoluteFill>
    );
  })();

  return BaseSequence({ item, options, children });
};

export const Image = ({
  item,
  options
}: {
  item: IImage;
  options: SequenceItemOptions;
}) => {
  const { fps, mutedTrackIds, owningTrackId, size: canvasSize } = options;
  const details = item.details || {};
  
  const masksData = (item as any).masks as ClipMasks | undefined;
  const blendMode = (item as any).blendMode as string;
  
  const crop = details?.crop || {
    x: 0,
    y: 0,
    width: details.width || canvasSize?.width || 1920,
    height: details.height || canvasSize?.height || 1080
  };

  const mediaStyle = calculateMediaStyles(details, crop, canvasSize);
  const width = canvasSize?.width || 1920;
  const height = canvasSize?.height || 1080;
  
  // Memoize mask style. encodeURIComponent on inline SVG is expensive and
  // the result only changes when masksData / width / height change.
  const maskStyle = useMemo(
    () => getCombinedMaskStyle(masksData?.masks ?? [], width, height, (item as any).id),
    [masksData, width, height, item.id],
  );
  const hasMaskImage = !!maskStyle.maskImage;
  const isInverted = false;
  const maskOpacity = 1;
  const showClipPath = undefined;
  
  const containerStyle: React.CSSProperties = {
    ...mediaStyle,
    transformOrigin: "center center",
  };
  
  const imageStyle: React.CSSProperties = {
    width: "100%",
    height: "100%",
    ...(showClipPath ? { clipPath: showClipPath } : {}),
    ...(hasMaskImage ? {
      maskImage: maskStyle.maskImage,
      WebkitMaskImage: maskStyle.maskImage,
      maskSize: maskStyle.maskSize,
      WebkitMaskSize: maskStyle.maskSize,
      maskPosition: maskStyle.maskPosition,
      WebkitMaskPosition: maskStyle.maskPosition,
      maskRepeat: "no-repeat",
      WebkitMaskRepeat: "no-repeat",
    } : {}),
  };

  const children = (() => {
    if (!details.src) {
      return <AbsoluteFill />;
    }

    return (
      <AbsoluteFill>
        <div
          className={`image-item image-${item.id}`}
          style={containerStyle}
        >
          <Img
            src={details.src as string}
            style={imageStyle}
          />
          {isInverted && !hasMaskImage && (
            <div
              className="absolute inset-0"
              style={{
                clipPath: maskStyle.clipPath,
                opacity: maskOpacity,
                background: "black",
              }}
            />
          )}
        </div>
      </AbsoluteFill>
    );
  })();

  return BaseSequence({ item, options, children });
};

export default Video;
