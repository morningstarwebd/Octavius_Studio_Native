/**
 * render/shared/renderers/canvas-renderer.ts — Canvas2D renderer implementation
 *
 * Consumes EvaluatedFrame + SceneIR + MediaFrame[] and renders to a Canvas2D context.
 * Renderer is pure drawing — no media loading, no caching, no business logic.
 * Used by the export pipeline.
 */

import type { RendererCapabilities } from "../renderer-interface";
import type {
  EvaluatedFrame,
  SceneIR,
  SceneNode,
  VideoNode,
  CaptionNode,
  EffectNode,
  NodeFrameState,
} from "../scene-ir";
import { isDebugEnabled } from "../debug-config";

export interface MediaFrame {
  readonly nodeId: string;
  readonly image: CanvasImageSource;
  readonly timestampMs: number;
}

export class CanvasRenderer {
  readonly name = "canvas2d";
  private canvas: HTMLCanvasElement | null = null;
  private ctx: CanvasRenderingContext2D | null = null;
  private lastDrawOperations = { drawImage: 0, fillText: 0, filters: 0, composite: 0 };

  async initialize(width: number, height: number): Promise<void> {
    this.canvas = document.createElement("canvas");
    this.canvas.width = width;
    this.canvas.height = height;
    this.ctx = this.canvas.getContext("2d")!;
  }

  getCanvas(): HTMLCanvasElement | null {
    return this.canvas;
  }

  getLastDrawOperations(): { drawImage: number; fillText: number; filters: number; composite: number } {
    return { ...this.lastDrawOperations };
  }

  dispose(): void {
    this.canvas = null;
    this.ctx = null;
  }

  capabilities(): RendererCapabilities {
    return {
      cssFilters: true,
      blendModes: true,
      masks: "clip-path",
      gpuEffects: false,
      transitions: false,
    };
  }

  /**
   * Render a single frame from EvaluatedFrame + SceneIR + MediaFrame[].
   *
   * Effect execution order (fixed, documented):
   *   1. Crop
   *   2. Transform
   *   3. Per-node Opacity
   *   4. Per-node Effects (from effectIndex)
   *   5. Rasterization (drawImage / fillRect)
   *   6. Text Overlay (fillText)
   *   7. Scene Compositing (handled by caller via globalCompositeOperation)
   */
  renderFromFrame(
    frame: EvaluatedFrame,
    scene: SceneIR,
    media: readonly MediaFrame[],
  ): void {
    if (!this.ctx || !this.canvas) throw new Error("Not initialized");
    const ctx = this.ctx;
    const debug = isDebugEnabled();

    // Diagnostic counters
    let drawImageCount = 0;
    let effectsAppliedCount = 0;
    let textDrawCount = 0;

    // Build media lookup: nodeId -> CanvasImageSource
    const mediaMap = new Map<string, CanvasImageSource>();
    for (const mf of media) {
      mediaMap.set(mf.nodeId, mf.image);
    }

    // Clear canvas
    ctx.clearRect(0, 0, scene.width, scene.height);

    // Draw background
    if (scene.background.type === "color") {
      ctx.fillStyle = scene.background.value;
      ctx.fillRect(0, 0, scene.width, scene.height);
    }

    // Get renderable nodes via nodeIndex (skip audio/effect/transition)
    const sortedNodes: (VideoNode | CaptionNode)[] = [];
    for (const [nodeId, state] of frame.nodeStates) {
      const node = scene.nodeIndex.get(nodeId);
      if (node && (node.kind === "video" || node.kind === "caption")) {
        sortedNodes.push(node);
      }
    }

    // Sort by zIndex + trackOrder
    sortedNodes.sort((a, b) => {
      const aZ = a.zIndex + a.trackOrder * 1000;
      const bZ = b.zIndex + b.trackOrder * 1000;
      return aZ - bZ;
    });

    // Render each node in effect execution order
    for (const node of sortedNodes) {
      const state = frame.nodeStates.get(node.id);
      if (!state) continue;

      ctx.save();

      // 1. Crop
      if (node.kind === "video" && node.crop) {
        this.applyCrop(ctx, node.crop, scene.width, scene.height);
      }

      // 2. Transform
      ctx.translate(scene.width / 2, scene.height / 2);
      ctx.translate(state.x, state.y);
      ctx.scale(state.scaleX, state.scaleY);
      if (state.rotate !== 0) {
        ctx.rotate((state.rotate * Math.PI) / 180);
      }
      ctx.translate(-scene.width / 2, -scene.height / 2);

      // 3. Per-node Opacity (MUST be before any draw calls)
      ctx.globalAlpha = state.opacity * state.transitionOpacity;

      // 4. Per-node Effects (from effectIndex)
      const effects = scene.effectIndex.get(node.id) ?? [];
      for (const effect of effects) {
        this.applyEffect(ctx, effect, state);
        effectsAppliedCount++;
        if (debug) {
          console.log(
            `[Render] APPLY EFFECT effect=${effect.effectKind} clipId=${node.id} params=`,
            effect.params,
          );
        }
      }

      // 5. Rasterization
      if (node.kind === "video") {
        const imageSource = mediaMap.get(node.id);
        if (imageSource) {
          ctx.drawImage(
            imageSource,
            0, 0,
            node.staticTransform.width,
            node.staticTransform.height,
          );
          drawImageCount++;
          if (debug) {
            console.log(
              `[Render] DRAW VIDEO clipId=${node.id} src=`,
              (node as VideoNode).src?.substring(0, 50),
              `drawn=true`,
            );
          }
        } else if (debug) {
          console.log(
            `[Render] DRAW VIDEO clipId=${node.id} drawn=false (no media resolved)`,
          );
        }
      }

      // 6. Text Overlay
      if (node.kind === "caption") {
        this.renderCaptionNode(ctx, node, scene);
        textDrawCount++;
        if (debug) {
          const activeWords = node.words.filter((w) => w.isActive).length;
          console.log(
            `[Render] DRAW CAPTION captionId=${node.id} words=${activeWords}`,
          );
        }
      }

      ctx.restore();
    }

    // Frame summary
    this.lastDrawOperations = {
      drawImage: drawImageCount,
      fillText: textDrawCount,
      filters: effectsAppliedCount,
      composite: 1,
    };
    if (debug) {
      console.log(
        `[Render] Frame ${frame.frame}: drawImage=${drawImageCount} effects=${effectsAppliedCount} text=${textDrawCount} totalNodes=${sortedNodes.length}`,
      );
    }
  }

  /**
   * Render a single frame from RenderInstruction[] + EvaluatedScene.
   *
   * Dumb executor: executes precomputed instructions. Zero evaluation logic.
   * This is the new export path — instruction builder is a pure function.
   */
  renderFromInstructions(
    instructions: readonly import("../render-instruction").RenderInstruction[],
    scene: import("../evaluated-scene").EvaluatedScene,
  ): void {
    if (!this.ctx || !this.canvas) throw new Error("Not initialized");
    const ctx = this.ctx;

    let drawImageCount = 0;
    let textDrawCount = 0;

    // Clear canvas
    ctx.clearRect(0, 0, scene.width, scene.height);

    // Draw background
    if (scene.background.type === "color") {
      ctx.fillStyle = scene.background.value;
      ctx.fillRect(0, 0, scene.width, scene.height);
    }

    // Sort by renderOrder
    const sorted = [...instructions].sort((a, b) => a.renderOrder - b.renderOrder);

    // Execute instructions
    for (const inst of sorted) {
      ctx.save();

      // Apply crop
      if (inst.crop) {
        const path = new Path2D();
        path.rect(
          inst.crop.left,
          inst.crop.top,
          scene.width - inst.crop.left - inst.crop.right,
          scene.height - inst.crop.top - inst.crop.bottom,
        );
        ctx.clip(path);
      }

      // Apply transform. Media boxes land with their top-left at (x,y) and
      // scale/rotate about their own anchor point (CSS transform-origin
      // semantics). Text instructions already carry canvas-absolute unscaled
      // word positions, so their CTM only scales/rotates about the resolved
      // pivot (§2/§3 of TRANSFORM_CONTRACT.md).
      if (inst.kind === "drawText") {
        const pivotX = inst.layout?.pivotX ?? inst.transform.x;
        const pivotY = inst.layout?.pivotY ?? inst.transform.y;
        ctx.translate(pivotX, pivotY);
        ctx.scale(inst.transform.scaleX, inst.transform.scaleY);
        if (inst.transform.rotate !== 0) {
          ctx.rotate((inst.transform.rotate * Math.PI) / 180);
        }
        ctx.translate(-pivotX, -pivotY);
      } else {
        ctx.translate(inst.transform.x, inst.transform.y);
        ctx.translate(
          inst.transform.anchorX * inst.transform.width,
          inst.transform.anchorY * inst.transform.height,
        );
        ctx.scale(inst.transform.scaleX, inst.transform.scaleY);
        if (inst.transform.rotate !== 0) {
          ctx.rotate((inst.transform.rotate * Math.PI) / 180);
        }
        ctx.translate(
          -inst.transform.anchorX * inst.transform.width,
          -inst.transform.anchorY * inst.transform.height,
        );
      }

      // Apply filter (precomputed CSS string)
      if (inst.filter) {
        ctx.filter = inst.filter;
      }

      // Apply opacity
      ctx.globalAlpha = inst.opacity;

      // Execute instruction
      if (inst.kind === "drawVideo" || inst.kind === "drawImage") {
        if (inst.image) {
          ctx.drawImage(inst.image, 0, 0, inst.transform.width, inst.transform.height);
          drawImageCount++;
        }
      } else if (inst.kind === "drawText") {
        this.renderTextInstruction(ctx, inst);
        textDrawCount++;
      }

      ctx.restore();
    }

    this.lastDrawOperations = {
      drawImage: drawImageCount,
      fillText: textDrawCount,
      filters: 0,
      composite: 1,
    };
  }

  private renderTextInstruction(
    ctx: CanvasRenderingContext2D,
    inst: import("../render-instruction").DrawTextInstruction,
  ): void {
    const { words, typography } = inst;

    ctx.save();

    // Font
    const fontWeight = typography.fontWeight ?? "normal";
    const fontSize = typography.fontSize ?? 24;
    const fontFamily = typography.fontFamily ?? "sans-serif";
    ctx.font = `${fontWeight} ${fontSize}px ${fontFamily}`;

    // Color and alignment
    ctx.fillStyle = typography.color ?? "#ffffff";
    ctx.textAlign = (typography.textAlign as CanvasTextAlign) ?? "center";
    ctx.textBaseline = "middle";

    // ── Box pass (below glyphs; mirrors the DOM container box) ─────────────
    const active = words.filter((w) => w.isActive);
    const bgColors = new Set(
      active
        .map((w) => w.backgroundColor)
        .filter((c): c is string => !!c && c !== "transparent"),
    );
    if (bgColors.size > 0) {
      const pad = active[0]?.padding ?? 0;
      const radius = active[0]?.borderRadius ?? 0;
      const bWidth = active[0]?.borderWidth ?? 0;
      const bColor = active[0]?.borderColor;
      const boxShadow = active[0]?.boxShadow;
      const unified =
        bgColors.size === 1 &&
        active.every((w) => (w.backgroundColor ?? null) === active[0].backgroundColor);
      if (unified) {
        // One container box hugging the whole run (DOM containerStyle x
        // buildCaptionBoxStyle when containerHandlesBg).
        let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
        for (const w of active) {
          x0 = Math.min(x0, w.x - w.width / 2);
          y0 = Math.min(y0, w.y - w.height / 2);
          x1 = Math.max(x1, w.x + w.width / 2);
          y1 = Math.max(y1, w.y + w.height / 2);
        }
        this.paintBox(
          ctx,
          x0 - pad,
          y0 - pad,
          x1 - x0 + 2 * pad,
          y1 - y0 + 2 * pad,
          radius,
          active[0].backgroundColor ?? "#000000",
          active[0].backgroundOpacity,
          bWidth,
          bColor,
          boxShadow,
        );
      } else {
        for (const w of active) {
          const bg = w.backgroundColor;
          if (!bg || bg === "transparent") continue;
          const wPad = w.padding ?? pad;
          ctx.save();
          if ((w.scale ?? 1) !== 1 || w.translateX || w.translateY) {
            ctx.translate(w.x + (w.translateX ?? 0), w.y + (w.translateY ?? 0));
            ctx.scale(w.scale ?? 1, w.scale ?? 1);
            ctx.translate(-w.x, -w.y);
          }
          this.paintBox(
            ctx,
            w.x - w.width / 2 - wPad,
            w.y - w.height / 2 - wPad,
            w.width + 2 * wPad,
            w.height + 2 * wPad,
            w.borderRadius ?? 0,
            bg,
            w.backgroundOpacity,
            w.borderWidth ?? 0,
            w.borderColor,
            w.boxShadow,
          );
          ctx.restore();
        }
      }
    }

    // Render active words
    for (const word of words) {
      if (!word.isActive) continue;

      ctx.save();

      // Per-word entry animation (evaluated headlessly; renderer only applies).
      // Scale about the word center (word.x/word.y) like preview's
      // transform-origin:center.
      if ((word.scale ?? 1) !== 1 || word.translateX || word.translateY) {
        ctx.translate(word.x + (word.translateX ?? 0), word.y + (word.translateY ?? 0));
        ctx.scale(word.scale ?? 1, word.scale ?? 1);
        ctx.translate(-word.x, -word.y);
      }

      // Per-word blur (e.g. wordReveal: blur 8px -> 0px).
      if (word.blur && word.blur > 0) {
        ctx.filter = `blur(${word.blur}px)`;
      }

      // Per-word font
      ctx.font = `${word.fontWeight} ${word.fontSize}px ${word.fontFamily}`;

      // Per-word fill — gradient takes precedence (Preview gates on
      // textGradient.enabled and resolves a per-word gradient).
      const g = word.gradient
        ? parseLinearGradient(word.gradient, word.x, word.y, word.width, word.height, ctx)
        : null;
      ctx.fillStyle = g ?? word.color;

      // Per-word opacity
      ctx.globalAlpha = word.opacity;

      // Draw anchored at the word center (matching headless evaluator output).
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";

      // Stroke (centered), outline is drawn as a wider transparent-fill stroke.
      if (word.stroke && word.stroke !== "none") {
        const [strokeW, strokeColor] = parseCssStroke(word.stroke);
        ctx.strokeStyle = strokeColor;
        ctx.lineWidth = strokeW;
        ctx.miterLimit = 2;
        ctx.strokeText(word.text, word.x, word.y);
      }

      // Fill
      ctx.fillText(word.text, word.x, word.y);

      // Underline / strikethrough (textDecoration → line segments, like CSS).
      if (word.underline) {
        const y = word.y + Math.max(2, word.fontSize * 0.08);
        drawDecorationLine(ctx, word.x - word.width / 2, y, word.width, word.opacity, word.color, word.fontSize);
      }
      if (word.strikethrough) {
        const y = word.y - word.fontSize * 0.15;
        drawDecorationLine(ctx, word.x - word.width / 2, y, word.width, word.opacity, word.color, word.fontSize);
      }

      ctx.restore();
    }

    ctx.restore();
  }

  /**
   * Paint one rounded box (background + optional border + drop shadow),
   * mirroring buildCaptionBoxStyle on the canvas.
   */
  private paintBox(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    w: number,
    h: number,
    radius: number,
    color: string,
    opacity: number,
    borderWidth: number,
    borderColor: string | null,
    shadow: { x: number; y: number; blur: number; color: string } | null,
  ): void {
    ctx.save();
    const r = Math.max(0, Math.min(radius, Math.min(w, h) / 2));
    if (shadow && (shadow.blur > 0 || shadow.x !== 0 || shadow.y !== 0)) {
      ctx.shadowOffsetX = shadow.x;
      ctx.shadowOffsetY = shadow.y;
      ctx.shadowBlur = shadow.blur;
      ctx.shadowColor = shadow.color;
    }
    traceRoundedRect(ctx, x, y, w, h, r);
    ctx.globalAlpha = Math.max(0, Math.min(1, opacity > 0 ? opacity : 1));
    ctx.fillStyle = color;
    ctx.fill();
    // Clear the shadow so the border (and anything after) stays crisp.
    ctx.shadowOffsetX = 0;
    ctx.shadowOffsetY = 0;
    ctx.shadowBlur = 0;
    if (borderWidth > 0 && borderColor) {
      ctx.strokeStyle = borderColor;
      ctx.lineWidth = borderWidth;
      ctx.stroke();
    }
    ctx.restore();
  }

  private applyCrop(
    ctx: CanvasRenderingContext2D,
    crop: { top: number; right: number; bottom: number; left: number },
    width: number,
    height: number,
  ): void {
    const path = new Path2D();
    path.rect(
      crop.left,
      crop.top,
      width - crop.left - crop.right,
      height - crop.top - crop.bottom,
    );
    ctx.clip(path);
  }

  private applyEffect(
    ctx: CanvasRenderingContext2D,
    effect: EffectNode,
    _state: NodeFrameState,
  ): void {
    // CSS filter effects
    if (effect.execution === "css") {
      const filters: string[] = [];
      const p = effect.params;

      if (effect.effectKind === "blur" && typeof p.radius === "number") {
        filters.push(`blur(${p.radius}px)`);
      }
      if (effect.effectKind === "brightness" && typeof p.amount === "number") {
        filters.push(`brightness(${p.amount})`);
      }
      if (effect.effectKind === "contrast" && typeof p.amount === "number") {
        filters.push(`contrast(${p.amount})`);
      }
      if (effect.effectKind === "saturate" && typeof p.amount === "number") {
        filters.push(`saturate(${p.amount})`);
      }
      if (effect.effectKind === "hue-rotate" && typeof p.degrees === "number") {
        filters.push(`hue-rotate(${p.degrees}deg)`);
      }
      if (effect.effectKind === "sepia" && typeof p.amount === "number") {
        filters.push(`sepia(${p.amount})`);
      }
      if (effect.effectKind === "grayscale" && typeof p.amount === "number") {
        filters.push(`grayscale(${p.amount})`);
      }
      if (effect.effectKind === "invert" && typeof p.amount === "number") {
        filters.push(`invert(${p.amount})`);
      }

      if (filters.length > 0) {
        const existing = ctx.filter;
        ctx.filter = existing === "none"
          ? filters.join(" ")
          : `${existing} ${filters.join(" ")}`;
      }
    }
    // WebGL and canvas2d effects deferred to Phase 2
  }

  private renderCaptionNode(
    ctx: CanvasRenderingContext2D,
    node: CaptionNode,
    scene: SceneIR,
  ): void {
    const t = node.typography;
    ctx.font = `${t.fontStyle} ${t.fontWeight} ${t.fontSize}px ${t.fontFamily}`;
    ctx.fillStyle = t.color;
    ctx.textAlign = t.textAlign as CanvasTextAlign;
    ctx.textBaseline = "middle";

    // Apply text shadow
    if (t.textShadow && t.textShadow !== "none") {
      ctx.shadowColor = "rgba(0,0,0,0.5)";
      ctx.shadowBlur = 4;
      ctx.shadowOffsetX = 2;
      ctx.shadowOffsetY = 2;
    }

    // Apply text stroke
    if (t.WebkitTextStroke && t.WebkitTextStroke !== "none") {
      const strokeParts = String(t.WebkitTextStroke).match(/([\d.]+)px\s+(.+)/);
      if (strokeParts) {
        const strokeWidth = parseFloat(strokeParts[1]);
        const strokeColor = strokeParts[2];
        ctx.strokeStyle = strokeColor;
        ctx.lineWidth = strokeWidth * 2;
      }
    }

    // Render words with their compiled positions
    for (const word of node.words) {
      if (!word.isActive) continue;

      // Compute position from word metadata
      const wordWidth = node.staticTransform.width / Math.max(word.lineWordCount, 1);
      const wordX =
        (scene.width - node.staticTransform.width) / 2 +
        word.positionInLine * wordWidth;
      const lineHeight =
        typeof t.fontSize === "number" ? t.fontSize * 1.3 : 24 * 1.3;
      const wordY =
        (scene.height - node.staticTransform.height) / 2 +
        word.lineIndex * lineHeight;

      // Stroke first, then fill (paint order)
      if (t.WebkitTextStroke && t.WebkitTextStroke !== "none") {
        ctx.strokeText(word.text, wordX, wordY, wordWidth);
      }
      ctx.fillText(word.text, wordX, wordY, wordWidth);
    }

    // Reset shadow
    ctx.shadowColor = "transparent";
    ctx.shadowBlur = 0;
    ctx.shadowOffsetX = 0;
    ctx.shadowOffsetY = 0;
  }
}
// ─── Module-level pure helpers for the text instruction renderer ────────────
//
// All four are deterministic and use only ctx primitives supported by both the
// DOM canvases and node-canvas (w1 harness): beginPath / moveTo / lineTo /
// arcTo / closePath. No Path2D objects (the w1 headless shim only implements
// rect()).

function traceRoundedRect(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
): void {
  const rr = Math.max(0, Math.min(r, Math.min(w, h) / 2));
  ctx.beginPath();
  ctx.moveTo(x + rr, y);
  ctx.lineTo(x + w - rr, y);
  ctx.arcTo(x + w, y, x + w, y + rr, rr);
  ctx.lineTo(x + w, y + h - rr);
  ctx.arcTo(x + w, y + h, x + w - rr, y + h, rr);
  ctx.lineTo(x + rr, y + h);
  ctx.arcTo(x, y + h, x, y + h - rr, rr);
  ctx.lineTo(x, y + rr);
  ctx.arcTo(x, y, x + rr, y, rr);
  ctx.closePath();
}

/**
 * Parse the CSS gradient string the instruction builder emits for a word fill
 * (`linear-gradient(90deg, rgba(...) 0%, rgba(...) 100%)`) and build a canvas
 * gradient over the word box. CSS angles: 0deg = to top, 90deg = to right.
 */
function parseLinearGradient(
  css: string,
  cx: number,
  cy: number,
  width: number,
  height: number,
  ctx: CanvasRenderingContext2D,
): CanvasGradient | null {
  const m = css.trim().match(/^linear-gradient\((\d+)deg,(.+)\)$/);
  if (!m) return null;
  const angle = (parseFloat(m[1] || "90") * Math.PI) / 180;
  const stopRe = /rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*([\d.]+)\s*)?\)\s+([\d.]+)%/g;
  const stops: Array<{ pos: number; color: string }> = [];
  let mm: RegExpExecArray | null;
  while ((mm = stopRe.exec(m[2]))) {
    const a = mm[4] !== undefined ? parseFloat(mm[4]) : 1;
    stops.push({
      pos: parseFloat(mm[5]) / 100,
      color: `rgba(${mm[1]}, ${mm[2]}, ${mm[3]}, ${a})`,
    });
  }
  if (stops.length < 2) return null;
  const dx = Math.sin(angle);
  const dy = -Math.cos(angle);
  const len = Math.abs(dx) * width + Math.abs(dy) * height;
  const grad = ctx.createLinearGradient(
    cx - (dx * len) / 2,
    cy - (dy * len) / 2,
    cx + (dx * len) / 2,
    cy + (dy * len) / 2,
  );
  for (const s of stops) {
    grad.addColorStop(Math.max(0, Math.min(1, s.pos)), s.color);
  }
  return grad;
}

/** Parse "3px rgba(0, 255, 0, 255)" → [3, "rgba(...)"]. */
function parseCssStroke(css: string): [number, string] {
  const m = css.trim().match(/^([\d.]+)px\s+(.+)$/);
  if (!m) return [2, css.trim()];
  return [parseFloat(m[1]), m[2].trim()];
}

/** Draw a text-decoration line spanning a word's box (CSS ≈ text underline). */
function drawDecorationLine(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  width: number,
  opacity: number,
  color: string,
  fontSize: number,
): void {
  ctx.save();
  ctx.beginPath();
  ctx.strokeStyle = color;
  ctx.lineWidth = Math.max(1, Math.round(fontSize * 0.06));
  ctx.globalAlpha = ctx.globalAlpha * Math.max(0, Math.min(1, opacity));
  ctx.moveTo(x, y);
  ctx.lineTo(x + width, y);
  ctx.stroke();
  ctx.restore();
}
