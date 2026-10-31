import type { IImage } from "@/features/editor/types";
import type { ClipMasks } from "../../engine/engine-core";
import { BaseSequence, SequenceItemOptions } from "../base-sequence";
import { calculateContainerStyles, calculateMediaStyles } from "../styles";
import { AbsoluteFill, Img, useCurrentFrame } from "remotion";
import React, { useState, useEffect } from "react";
import { getEffectDef, type AppliedEffect } from "../../data/video-effects";
import { isMatteMask } from "../mask/layer-spec";
import { useResolvedMaskStyle } from "../mask/use-resolved-mask-style";
import type { MaskTimeInput } from "../mask/matte-time";
import { useEngineSelector } from "../../engine/engine-provider";
import { useKeyframeStore } from "../../store/use-keyframe-store";
import { applyTrackedAffineToMask, hasAnyMaskTrack, sampleMaskTrackAffine } from "../mask-tracking";
import { GpuVideoWrapper } from "../../render/gpu-video-wrapper";
import { engineStore } from "../../engine/engine-core";
import { selectClipById } from "../../engine/selectors";
import { useEffectParamOverrides, useEffectParamOverridesVersion, mergeEffectParams } from "../effect-param-override-context";

export default function Image({
  item,
  options
}: {
  item: IImage;
  options: SequenceItemOptions;
}) {
  const { details } = item;
  const { size: canvasSize, fps } = options;

  const currentFrame = useCurrentFrame();
  useKeyframeStore(); // subscribe: tracked mask keys must repaint

  const masksData = (details as any).masks as ClipMasks | undefined;

  const crop = details?.crop || {
    x: 0,
    y: 0,
    width: details.width || canvasSize?.width || 1920,
    height: details.height || canvasSize?.height || 1080
  };

  const clipBlur = details.blur !== undefined ? Number(details.blur) : 0;
  const clipBrightness = details.brightness !== undefined ? Number(details.brightness) : 100;
  const clipContrast = details.contrast !== undefined ? Number(details.contrast) : 100;
  const clipSaturation = details.saturation !== undefined ? Number(details.saturation) : 100;

  // === APPLY ALL EFFECTS ===
  // CRITICAL: Read from ENGINE STATE with reactive subscription.
  // Change detection is reference/length/param-object identity — the old
  // JSON.stringify-per-dispatch hash allocated a full string of the effects
  // array on EVERY store change for EVERY image clip on the timeline.
  // The reducer replaces appliedEffects (and effect params objects) only
  // when an effect actually changes, so identity checks are sufficient.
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

    const clip = selectClipById(item.id)(engineStore.getState());
    const effects = (clip?.appliedEffects || []) as AppliedEffect[];
    lastRef = effects;
    setEngineAppliedEffects(effects);

    return unsubscribe;
  }, [item.id]);
  
  let appliedEffects: AppliedEffect[] | undefined = engineAppliedEffects;
  
  if (!appliedEffects || appliedEffects.length === 0) {
    appliedEffects = (details as any).appliedEffects as AppliedEffect[] | undefined;
  }
  const effectFilters: string[] = [];
  const effectStyles: Record<string, string | number> = {};
  
  if (appliedEffects && appliedEffects.length > 0) {
    for (const effect of appliedEffects) {
      if (effect.enabled === false) continue;
      
      const effectDef = getEffectDef(effect.kind);
      if (!effectDef) continue;
      
      try {
        const result = effectDef.buildFilter(effect.params || {});
        
        if (result.filter && result.filter.trim()) {
          effectFilters.push(result.filter.trim());
        }
        
        if (result.style) {
          Object.assign(effectStyles, result.style);
        }
      } catch (e) {
        // Skip broken effects
      }
    }
  }
  
  const combinedEffectFilter = effectFilters.join(" ");

  const filterStyle: React.CSSProperties = {
    filter: `blur(${clipBlur}px) brightness(${clipBrightness}%) contrast(${clipContrast}%) saturate(${clipSaturation}%) ${combinedEffectFilter}`,
    ...effectStyles,
  };

  const width = canvasSize?.width || 1920;
  const height = canvasSize?.height || 1080;
  
  const hasMaskTracks = hasAnyMaskTrack(item.id);
  const maskTrackTime = hasMaskTracks ? (currentFrame / fps) * 1000 : 0;
  const masks = React.useMemo(() => {
    const rawMasks = masksData?.masks ?? [];
    if (!hasMaskTracks) return rawMasks;
    return rawMasks.map((m) => {
      if (isMatteMask(m)) return m;
      const affine = sampleMaskTrackAffine(item.id, m.id, maskTrackTime);
      return affine ? applyTrackedAffineToMask(m, affine, width, height) : m;
    });
  }, [masksData, hasMaskTracks, item.id, maskTrackTime, width, height]);
  const clipLocalMs = (currentFrame / fps) * 1000;
  const maskTime = React.useMemo<MaskTimeInput>(
    () => ({
      clipMs: clipLocalMs,
      timelineMs: ((item.display?.from as number) ?? 0) + clipLocalMs,
      trim: { from: (item.trim?.from as number) ?? 0, to: (item.trim?.to as number) ?? 0 },
      details: (details ?? {}) as Record<string, unknown>,
    }),
    [clipLocalMs, item.display?.from, item.trim?.from, item.trim?.to, details],
  );
  const projectId = useEngineSelector((s) => s.id);
  const maskStyle = useResolvedMaskStyle({
    masks,
    width,
    height,
    maskId: item.id,
    time: maskTime,
    projectId,
  }).style;

  const containerStyle = calculateContainerStyles(details, crop, {
    ...filterStyle,
    overflow: "hidden",
  }, item.type, canvasSize, (item as any).transform);

  const mediaStyle = calculateMediaStyles(details, crop, canvasSize);

  const finalStyle: React.CSSProperties = {
    ...containerStyle,
    ...mediaStyle,
    ...maskStyle,
  };

  // Prepare effects for GPU wrapper
  // Keyframe-evaluated effect params merged over static params per frame.
  const effectOverridesRef = useEffectParamOverrides();
	useEffectParamOverridesVersion(); // paused-scrub re-render subscription
  const cssOverride = effectOverridesRef?.current.get(item.id);
  const gpuEffects = appliedEffects?.map(eff => ({
    id: eff.id,
    kind: eff.kind,
    params: cssOverride?.[eff.id]
      ? { ...eff.params, ...cssOverride[eff.id] }
      : mergeEffectParams(effectOverridesRef, item.id, eff.id, eff.params),
    enabled: eff.enabled !== false,
  })) || [];

  const children = (
    <AbsoluteFill>
      <div style={finalStyle}>
        {appliedEffects && appliedEffects.length > 0 ? (
          <GpuVideoWrapper
            width={width}
            height={height}
            effects={gpuEffects}
            className="w-full h-full"
          >
            <Img data-id={item.id} src={details.src as string} style={{ width: "100%", height: "100%" }} />
          </GpuVideoWrapper>
        ) : (
          <Img data-id={item.id} src={details.src as string} style={{ width: "100%", height: "100%" }} />
        )}
      </div>
    </AbsoluteFill>
  );

  return BaseSequence({ item, options, children });
}