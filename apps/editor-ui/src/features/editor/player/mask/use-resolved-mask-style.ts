/**
 * Resolve a mask stack to CSS, synchronously for geometry-only stacks and
 * asynchronously (one decode per frame) for stacks that contain matte
 * entries.
 *
 * Lifecycle rules enforced here:
 *  - a rendered style only ever uses frames resolved for the CURRENT mask
 *    signature; after a seek the stack falls back to the loading placeholder
 *    (coverage 0) instead of reusing the previous frame;
 *  - results from an invalidated provider epoch are dropped;
 *  - a project change invalidates the whole provider cache.
 */

import { useEffect, useMemo, useRef, useState } from "react";
import type { Mask } from "../../engine/engine-core";
import {
  buildMaskStackRender,
  isMaskEnabled,
  isMatteMask,
  maskStackToSvg,
  maskSvgToCss,
  type MaskStyleCss,
} from "./layer-spec";
import { matteTimeSeconds, resolveMaskTimes, type MaskTimeInput } from "./matte-time";
import type { MatteRequest, MatteStatus, PreviewMatteProvider } from "./matte-provider";
import { matteRequestSignature } from "./matte-provider";
import { previewMatteProvider } from "./browser-matte-adapter";

export interface ResolvedMaskStyle {
  style: MaskStyleCss;
  hasMatte: boolean;
  status: "none" | MatteStatus;
}

interface MatteLayerRequest {
  /** Index within the enabled stack (matches the SVG layer index). */
  uiIndex: number;
  mask: Mask;
  request: MatteRequest;
}

function matteRequestFor(mask: Mask, times: ReturnType<typeof resolveMaskTimes>): MatteRequest {
  return {
    setId: mask.matteSetId as string,
    version: typeof mask.matteVersion === "number" ? mask.matteVersion : null,
    timeSec: matteTimeSeconds(mask, times),
    alpha: mask.matteAlpha ?? "coverage",
    inverted: !!mask.inverted,
    opacity: (mask.opacity ?? 100) / 100,
    subtract: (mask.combine ?? "lighten") === "subtract",
    missing: mask.missingMatte ?? "fail",
    matteWidth: mask.matteWidth,
    matteHeight: mask.matteHeight,
    matteFormat: mask.matteFormat,
  };
}

export interface UseResolvedMaskStyleArgs {
  masks: Mask[];
  width: number;
  height: number;
  maskId: string;
  time: MaskTimeInput;
  projectId?: string;
  provider?: PreviewMatteProvider;
}

interface ResolvedState {
  signature: string;
  urls: Record<number, string>;
  status: "none" | MatteStatus;
}

const EMPTY_STATE: ResolvedState = { signature: "", urls: {}, status: "none" };

export function useResolvedMaskStyle({
  masks,
  width,
  height,
  maskId,
  time,
  projectId,
  provider = previewMatteProvider,
}: UseResolvedMaskStyleArgs): ResolvedMaskStyle {
  const hasMatte = useMemo(
    () => masks.some((m) => isMaskEnabled(m) && isMatteMask(m)),
    [masks],
  );
  const times = useMemo(
    () => resolveMaskTimes(time),
    [time.clipMs, time.timelineMs, time.trim.from, time.trim.to, time.details, time.speedTrack],
  );

  const descriptors = useMemo<MatteLayerRequest[]>(() => {
    if (!hasMatte) return [];
    const enabled = masks.filter(isMaskEnabled);
    const out: MatteLayerRequest[] = [];
    enabled.forEach((mask, uiIndex) => {
      if (!isMatteMask(mask) || (mask.combine ?? "lighten") === "none") return;
      out.push({ uiIndex, mask, request: matteRequestFor(mask, times) });
    });
    return out;
  }, [hasMatte, masks, times]);

  const signature = useMemo(
    () => descriptors.map((d) => matteRequestSignature(d.mask.id, d.request)).join("|"),
    [descriptors],
  );

  const [resolved, setResolved] = useState<ResolvedState>(EMPTY_STATE);

  // Cache hits are rendered immediately; no state round-trip needed.
  const peekUrls = useMemo(() => {
    if (!hasMatte) return {} as Record<number, string>;
    const urls: Record<number, string> = {};
    for (const d of descriptors) {
      const hit = provider.peek(d.request);
      if (hit?.status === "ready" && hit.url) urls[d.uiIndex] = hit.url;
    }
    return urls;
  }, [hasMatte, descriptors, provider]);

  useEffect(() => {
    if (!hasMatte) return;
    let cancelled = false;
    void (async () => {
      const urls: Record<number, string> = {};
      let worst: MatteStatus = "ready";
      try {
        for (const d of descriptors) {
          const res = await provider.resolve(d.request);
          if (cancelled || res.epoch !== provider.epoch) return;
          if (res.status === "ready" && res.url) urls[d.uiIndex] = res.url;
          else if (worst === "ready") worst = res.status;
        }
      } catch {
        if (!cancelled) setResolved({ signature, urls: {}, status: "provider-error" });
        return;
      }
      if (!cancelled) setResolved({ signature, urls, status: worst });
    })();
    return () => {
      cancelled = true;
    };
  }, [hasMatte, descriptors, signature, provider]);

  // Project switch: frames belong to the previous document.
  const lastProject = useRef(projectId);
  useEffect(() => {
    if (lastProject.current === projectId) return;
    lastProject.current = projectId;
    provider.invalidateAll();
    setResolved(EMPTY_STATE);
  }, [projectId, provider]);

  const current = resolved.signature === signature ? resolved : null;
  const urls = current ? current.urls : peekUrls;
  const status = current ? current.status : hasMatte ? "loading" : "none";

  const stack = useMemo(
    () =>
      buildMaskStackRender(masks, width, height, maskId, {
        matteHref: hasMatte ? (_mask, i) => urls[i] : undefined,
      }),
    [masks, width, height, maskId, hasMatte, urls],
  );
  const style = useMemo(
    () => maskSvgToCss(maskStackToSvg(stack, width, height), width, height),
    [stack, width, height],
  );

  return { style, hasMatte, status };
}
