import type { RenderSize } from "../render/render-types";
import { TransitionEngine } from "../render/transition-engine";
import {
  getTransitionShader,
  hasTransitionShader,
} from "../render/transition-shaders";
import { getTransitionDef } from "../data/video-transitions";
import { encodeTransitionParams, type TransitionParams } from "./params";
import {
  FAMILY_RENDERER,
  UnsupportedTransitionError,
  requireFamily,
  type TransitionFamily,
} from "./family-map";
import { logTransitionFrame } from "./diagnostics";
import { createFamilyRenderers } from "./renderers";

const RENDERERS = createFamilyRenderers();

export interface TransitionRenderRequest {
  kind: string;
  /** Normalized 0..1 position through the transition. */
  progress: number;
  durationMs: number;
  easing?: string;
  direction?: string;
  /** User/engine supplied control values in project state (typed). */
  params?: TransitionParams;
  outgoing: HTMLCanvasElement | HTMLVideoElement;
  incoming: HTMLCanvasElement | HTMLVideoElement;
  size: RenderSize;
  /** Reusable output canvas; created on first use if omitted. */
  targetCanvas?: HTMLCanvasElement;
  /** Optional extra texture for shader kinds that need one. */
  extraTexture?: WebGLTexture | null;
  /** Output frame index, used purely for diagnostics. */
  frame?: number;
}

export interface ResolvedTransitionRenderRequest extends TransitionRenderRequest {
  family: TransitionFamily;
  controls: Record<string, number>;
  def: ReturnType<typeof getTransitionDef>;
}

export interface TransitionRenderResult {
  canvas: HTMLCanvasElement;
  family: TransitionFamily;
  renderer: string;
}

export interface FamilyRenderer {
  readonly family: TransitionFamily;
  render(
    req: ResolvedTransitionRenderRequest,
    engine: TransitionEngine,
  ): HTMLCanvasElement;
}

/**
 * Stage 1: resolve the transition definition. Fails explicitly when the kind
 * is unknown (no silent fallback to fade()).
 */
export function resolveTransition(
  kind: string,
): NonNullable<ReturnType<typeof getTransitionDef>> {
  const def = getTransitionDef(kind);
  if (!def) {
    throw new UnsupportedTransitionError(
      kind,
      `Unknown transition kind '${kind}' in registry.`,
    );
  }
  return def;
}

/**
 * Stage 2: resolve the family. Fails explicitly when the kind has no family.
 */
export function resolveFamily(kind: string): TransitionFamily {
  return requireFamily(kind);
}

/**
 * Stage 3: resolve parameters by merging the shader's default uniforms with
 * any caller-supplied control values.
 *
 * `params` is the TYPED project-state bag. Colors become R/G/B numeric
 * channels, toggles 0/1, selects their option index — the only sanctioned
 * crossing into shader-uniform space (`transitions/params.ts`). The legacy
 * numeric-only signature is preserved for callers that already uniforms.
 */
export function resolveParameters(
  kind: string,
  params?: TransitionParams | Record<string, number>,
): Record<string, number> {
  const controls: Record<string, number> = {};
  if (hasTransitionShader(kind)) {
    const shader = getTransitionShader(kind)!;
    const defaults = (shader as { defaultUniforms?: Record<string, number> })
      .defaultUniforms;
    if (defaults) Object.assign(controls, defaults);
  }
  if (params) Object.assign(controls, encodeTransitionParams(getTransitionDef(kind), params));
  return controls;
}

/**
 * Stage 4: resolve the renderer for a family.
 */
export function resolveRenderer(family: TransitionFamily): FamilyRenderer {
  const renderer = RENDERERS[family];
  if (!renderer) {
    throw new UnsupportedTransitionError(
      family,
      `No renderer registered for family '${family}'.`,
    );
  }
  return renderer;
}

function buildResolved(
  req: TransitionRenderRequest,
): ResolvedTransitionRenderRequest {
  const def = resolveTransition(req.kind);
  const family = resolveFamily(req.kind);
  const controls = resolveParameters(req.kind, req.params);
  return { ...req, def, family, controls };
}

/**
 * Full pipeline: Request -> resolveTransition -> resolveFamily ->
 * resolveParameters -> resolveRenderer -> Renderer -> Frame Output.
 */
export function renderTransitionFrame(
  engine: TransitionEngine,
  req: TransitionRenderRequest,
): TransitionRenderResult {
  const resolved = buildResolved(req);
  const renderer = resolveRenderer(resolved.family);
  const canvas = renderer.render(resolved, engine);
  logTransitionFrame({
    frame: req.frame ?? -1,
    kind: resolved.kind,
    family: resolved.family,
    renderer: FAMILY_RENDERER[resolved.family].renderer,
    progress: resolved.progress,
    durationMs: resolved.durationMs,
    direction: resolved.direction ?? "out-to-in",
    width: resolved.size.width,
    height: resolved.size.height,
    parameterValues: resolved.controls,
  });
  return {
    canvas,
    family: resolved.family,
    renderer: FAMILY_RENDERER[resolved.family].renderer,
  };
}
