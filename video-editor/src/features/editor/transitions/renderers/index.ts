import type { RenderSize } from "../../render/render-types";
import { TransitionEngine } from "../../render/transition-engine";
import type {
  FamilyRenderer,
  ResolvedTransitionRenderRequest,
} from "../pipeline";

function getTargetCanvas(
  req: ResolvedTransitionRenderRequest,
): HTMLCanvasElement {
  if (req.targetCanvas) return req.targetCanvas;
  const canvas = document.createElement("canvas");
  canvas.width = req.size.width;
  canvas.height = req.size.height;
  // Stash so subsequent frames reuse the same element within a render session.
  (req as ResolvedTransitionRenderRequest & { targetCanvas?: HTMLCanvasElement }).targetCanvas =
    canvas;
  return canvas;
}

/**
 * Every family shares the same physical rendering path (WebGL2 transition
 * engine + per-kind shader). The family designation routes diagnostics,
 * enforces required inputs, and lets us later specialise uniforms per family
 * without reintroducing transition-specific switch statements in callers.
 */
function makeFamilyRenderer(family: FamilyRenderer["family"]): FamilyRenderer {
  return {
    family,
    render(
      req: ResolvedTransitionRenderRequest,
      engine: TransitionEngine,
    ): HTMLCanvasElement {
      const texA = engine.uploadToSlot("A", req.outgoing);
      const texB = engine.uploadToSlot("B", req.incoming);
      if (!texA || !texB) {
        throw new Error(
          `FamilyRenderer(${family}): failed to upload source textures for '${req.kind}'.`,
        );
      }
      const result = engine.execute(
        req.kind,
        texA,
        texB,
        req.progress,
        req.size,
        req.easing ?? "linear",
        req.controls,
        req.extraTexture ?? undefined,
      );
      if (!result) {
        throw new Error(
          `FamilyRenderer(${family}): engine returned no frame for '${req.kind}'.`,
        );
      }
      const target = getTargetCanvas(req);
      engine.blitToTargetCanvas(result, req.size, target);
      return target;
    },
  };
}

export function createFamilyRenderers(): Record<
  FamilyRenderer["family"],
  FamilyRenderer
> {
  return {
    blend: makeFamilyRenderer("blend"),
    wipe: makeFamilyRenderer("wipe"),
    transform: makeFamilyRenderer("transform"),
    distortion: makeFamilyRenderer("distortion"),
    perspective: makeFamilyRenderer("perspective"),
    overlay: makeFamilyRenderer("overlay"),
  };
}

export type { RenderSize };
