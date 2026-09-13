"use client";

import React, { useEffect, useMemo, useState } from "react";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectCanvasSize } from "../../engine/selectors";
import { ASPECT_PRESETS, SAFE_ZONE_PRESETS } from "./guide-constants";
import { aspectMaskPath, compositionLines, computeActiveFrame, customOverlayRect } from "./guide-geometry";
import type { PreviewGuideState, Rect, SafeZoneKind } from "./types";

// ── Resolve target ratio from guide state ──────────────────────────────────

function resolveTargetRatio(aspect: PreviewGuideState["aspectRatio"]): number | null {
  if (!aspect.enabled) return null;
  if (aspect.preset === "custom") return aspect.customRatio ?? aspect.ratio ?? null;
  if (aspect.ratio != null) return aspect.ratio;
  if (aspect.preset) {
    const def = ASPECT_PRESETS.find((p) => p.id === aspect.preset);
    if (def) return def.ratio;
  }
  return null;
}

// ── Safe zone color/style per kind ─────────────────────────────────────────

const SAFE_ZONE_STYLES: Record<SafeZoneKind, { stroke: string; dash: string; label: string }> = {
  action: { stroke: "rgba(255,255,255,0.65)", dash: "6 4", label: "Action Safe" },
  title: { stroke: "rgba(255,220,90,0.9)", dash: "4 4", label: "Title Safe" },
  subtitle: { stroke: "rgba(120,200,255,0.85)", dash: "2 3", label: "Subtitle" },
  platform: { stroke: "rgba(255,120,120,0.7)", dash: "8 4", label: "Platform" },
};

// ── Component ────────────────────────────────────────────────────────────────

const GuideLayer: React.FC = () => {
  // Subscribe ONLY to canvasSize + guides. Never to playhead/timeline.
  const canvasSize = useEngineSelector(selectCanvasSize);
  const guides = useEngineSelector((s) => (s as unknown as { ui: { guides: PreviewGuideState } }).ui?.guides ?? null);

  // Custom overlay object URL resolution (async, cached per assetId)
  const [customUrl, setCustomUrl] = useState<string | null>(null);

  const assetId = guides?.customOverlay.assetId ?? null;
  const enabled = guides?.customOverlay.enabled ?? false;

  useEffect(() => {
    if (!enabled || !assetId) {
      setCustomUrl(null);
      return;
    }
    let cancelled = false;
    // Try asset resolver first; fall back to entry.objectUrl / uploads
    (async () => {
      try {
        // Check if assetId is already a URL (data: or blob: or http)
        if (assetId.startsWith("data:") || assetId.startsWith("blob:") || assetId.startsWith("http")) {
          if (!cancelled) setCustomUrl(assetId);
          return;
        }
        // Try resolve via AssetResolver / uploads lookup
        const { engineStore } = await import("../../engine/engine-core");
        const state = engineStore.getState() as unknown as {
          uploads?: Array<{ id: string; assetRef?: string; objectUrl?: string }>;
          assets?: Record<string, { url?: string }>;
        };
        const upload = state.uploads?.find((u) => u.id === assetId || u.assetRef === assetId);
        if (upload?.objectUrl && !cancelled) {
          setCustomUrl(upload.objectUrl);
          return;
        }
        const asset = state.assets?.[assetId];
        if (asset?.url && !cancelled) {
          setCustomUrl(asset.url);
          return;
        }
        // Try AssetResolver
        try {
          const mod = await import("../../media/storage/asset-resolver");
          // asset-resolver exports AssetResolver class or singleton — try both
          const resolver = (mod as unknown as { assetResolver?: { createObjectUrl: (r: string) => Promise<string | null> } }).assetResolver;
          if (resolver) {
            const url = await resolver.createObjectUrl(assetId);
            if (url && !cancelled) { setCustomUrl(url); return; }
          }
        } catch { /* ignore */ }
        // Last resort: treat assetId as-is if it looks like a path
        if (!cancelled) setCustomUrl(assetId);
      } catch {
        if (!cancelled) setCustomUrl(null);
      }
    })();
    return () => { cancelled = true; };
  }, [assetId, enabled]);

  // Memoize all geometry on (canvasSize, guides) only — never playhead
  const derived = useMemo(() => {
    if (!guides || !guides.visible) return null;

    const targetRatio = resolveTargetRatio(guides.aspectRatio);
    const activeFrame = computeActiveFrame(canvasSize, targetRatio);

    // Aspect mask
    const maskPath = guides.aspectRatio.enabled ? aspectMaskPath(canvasSize, activeFrame) : null;
    const maskOpacity = guides.aspectRatio.maskOpacity;

    // Composition lines (operate on activeFrame per §5)
    let compLines: ReturnType<typeof compositionLines> = [];
    let showCenterDot = false;
    if (guides.composition.enabled && guides.composition.type !== "none") {
      compLines = compositionLines(guides.composition.type, activeFrame);
      showCenterDot = guides.composition.type === "center";
    }

    // Safe zones
    let safeRects: Array<{ kind: SafeZoneKind; rect: Rect }> = [];
    if (guides.safeZone.enabled && guides.safeZone.presetId) {
      const preset = SAFE_ZONE_PRESETS.find((p) => p.id === guides.safeZone.presetId);
      if (preset) {
        for (const [kind, rect] of Object.entries(preset.zones) as Array<[SafeZoneKind, Rect | undefined]>) {
          if (!rect) continue;
          if (!guides.safeZone.visibleKinds[kind]) continue;
          // Rect is normalized 0–1 in activeFrame space; convert to canvas space
          safeRects.push({
            kind,
            rect: {
              x: activeFrame.x + rect.x * activeFrame.width,
              y: activeFrame.y + rect.y * activeFrame.height,
              w: rect.w * activeFrame.width,
              h: rect.h * activeFrame.height,
            },
          });
        }
      }
    }

    // Center point for center cross
    const centerDot = showCenterDot
      ? { x: activeFrame.x + activeFrame.width / 2, y: activeFrame.y + activeFrame.height / 2 }
      : null;

    return {
      activeFrame,
      maskPath,
      maskOpacity,
      compLines,
      centerDot,
      safeRects,
      composition: guides.composition,
      safeOpacity: guides.safeZone.opacity,
      aspectBorder: guides.aspectRatio.borderEnabled,
      targetRatio,
    };
  }, [canvasSize, guides]);

  if (!guides || !guides.visible || !derived) return null;

  const hasAnyVisible =
    (guides.composition.enabled && guides.composition.type !== "none") ||
    (guides.aspectRatio.enabled && derived.maskPath != null) ||
    (guides.aspectRatio.enabled && derived.aspectBorder && derived.activeFrame.width < canvasSize.width - 0.5) ||
    (guides.safeZone.enabled && derived.safeRects.length > 0) ||
    (guides.customOverlay.enabled && customUrl);

  if (!hasAnyVisible && !guides.aspectRatio.enabled) return null;
  // Even if only aspect ratio frame border needs showing, render:
  const showAspectBorder =
    guides.aspectRatio.enabled &&
    derived.aspectBorder &&
    (derived.activeFrame.width < canvasSize.width - 0.5 || derived.activeFrame.height < canvasSize.height - 0.5);

  // If nothing to draw at all, bail
  if (!hasAnyVisible && !showAspectBorder) return null;

  const vb = `0 0 ${canvasSize.width} ${canvasSize.height}`;

  return (
    <svg
      data-guide-layer="true"
      data-ai-exclude="true"
      className="pointer-events-none absolute inset-0"
      style={{
        width: "100%",
        height: "100%",
        overflow: "visible",
        zIndex: 110,
      }}
      viewBox={vb}
      preserveAspectRatio="none"
      aria-hidden
    >
      {/* Aspect ratio mask — dimmed outside active frame */}
      {derived.maskPath && (
        <path d={derived.maskPath} fill={`rgba(0,0,0,${derived.maskOpacity})`} fillRule="evenodd" />
      )}

      {/* Aspect ratio active frame border */}
      {showAspectBorder && (
        <rect
          x={derived.activeFrame.x}
          y={derived.activeFrame.y}
          width={derived.activeFrame.width}
          height={derived.activeFrame.height}
          fill="none"
          stroke="rgba(255,255,255,0.75)"
          strokeWidth={1}
          vectorEffect="non-scaling-stroke"
        />
      )}

      {/* Safe zones */}
      {derived.safeRects.map(({ kind, rect }) => {
        const style = SAFE_ZONE_STYLES[kind];
        return (
          <rect
            key={kind}
            x={rect.x}
            y={rect.y}
            width={rect.w}
            height={rect.h}
            fill="none"
            stroke={style.stroke}
            strokeWidth={1}
            strokeDasharray={style.dash}
            opacity={derived.safeOpacity}
            vectorEffect="non-scaling-stroke"
          />
        );
      })}

      {/* Composition guides */}
      {derived.compLines.map((l, i) => (
        <line
          key={i}
          x1={l.x1}
          y1={l.y1}
          x2={l.x2}
          y2={l.y2}
          stroke={derived.composition.color}
          strokeWidth={derived.composition.lineWidth}
          opacity={derived.composition.opacity}
          vectorEffect="non-scaling-stroke"
        />
      ))}

      {/* Center dot */}
      {derived.centerDot && (
        <circle
          cx={derived.centerDot.x}
          cy={derived.centerDot.y}
          r={3}
          fill={derived.composition.color}
          opacity={derived.composition.opacity}
        />
      )}

      {/* Ratio label — tiny, low opacity, corner of active frame */}
      {guides.aspectRatio.enabled && derived.targetRatio && (
        <text
          x={derived.activeFrame.x + 6}
          y={derived.activeFrame.y + 14}
          fontSize={10}
          fontFamily="ui-monospace, monospace"
          fill="rgba(255,255,255,0.55)"
          style={{ paintOrder: "stroke", stroke: "rgba(0,0,0,0.6)", strokeWidth: 2 }}
        >
          {formatRatioLabel(derived.targetRatio)}
        </text>
      )}

      {/* Custom overlay image */}
      {guides.customOverlay.enabled && customUrl && (
        <CustomOverlayImage
          frame={derived.activeFrame}
          url={customUrl}
          opacity={guides.customOverlay.opacity}
          scale={guides.customOverlay.scale}
          position={guides.customOverlay.position}
        />
      )}
    </svg>
  );
};

function formatRatioLabel(r: number): string {
  // Try to match preset labels, else numeric
  const preset = ASPECT_PRESETS.find((p) => Math.abs(p.ratio - r) < 0.001);
  if (preset) return preset.id;
  // Format as e.g. 21:9 approx
  if (r >= 1) return `${r.toFixed(2)}:1`;
  return `1:${(1 / r).toFixed(2)}`;
}

const CustomOverlayImage: React.FC<{
  frame: { x: number; y: number; width: number; height: number };
  url: string;
  opacity: number;
  scale: number;
  position: { x: number; y: number };
}> = ({ frame, url, opacity, scale, position }) => {
  const [natural, setNatural] = useState<{ width: number; height: number } | null>(null);

  useEffect(() => {
    const img = new window.Image();
    img.onload = () => setNatural({ width: img.naturalWidth, height: img.naturalHeight });
    img.onerror = () => setNatural({ width: frame.width, height: frame.height });
    img.src = url;
  }, [url, frame.width, frame.height]);

  const rect = useMemo(() => {
    const imgSize = natural ?? { width: frame.width, height: frame.height };
    return customOverlayRect(frame, imgSize, scale, position);
  }, [frame, natural, scale, position]);

  return <image href={url} x={rect.x} y={rect.y} width={rect.width} height={rect.height} opacity={opacity} preserveAspectRatio="xMidYMid meet" />;
};

export default GuideLayer;
