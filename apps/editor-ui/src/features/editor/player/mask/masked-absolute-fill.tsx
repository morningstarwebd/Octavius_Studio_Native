import React from "react";
import { AbsoluteFill } from "remotion";
import type { Mask } from "../../engine/engine-core";
import type { MaskTimeInput } from "./matte-time";
import { useResolvedMaskStyle } from "./use-resolved-mask-style";

/**
 * AbsoluteFill that applies a resolved mask stack. Used for per-effect mask
 * layers, where each layer needs its own hook instance (hooks cannot run in a
 * `.map`). Geometry-only stacks resolve synchronously, identical to the
 * historical `getCombinedMaskStyle` call site.
 */
export function MaskedAbsoluteFill({
  masks,
  width,
  height,
  maskId,
  time,
  projectId,
  children,
}: {
  masks: Mask[];
  width: number;
  height: number;
  maskId: string;
  time: MaskTimeInput;
  projectId?: string;
  children: React.ReactNode;
}) {
  const { style } = useResolvedMaskStyle({ masks, width, height, maskId, time, projectId });
  return <AbsoluteFill style={style as React.CSSProperties}>{children}</AbsoluteFill>;
}
