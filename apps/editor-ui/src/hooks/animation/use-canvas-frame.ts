import { useCallback, useEffect, useRef } from "react";

/**
 * DPR-correct canvas bitmap + optional rAF draw loop.
 *
 * Reallocates the bitmap ONLY when CSS size or devicePixelRatio changes —
 * never on a scroll frame. Each paint resets the transform and clears.
 */
export function useCanvasFrame(
  canvasRef: React.RefObject<HTMLCanvasElement | null>,
  cssWidth: number,
  cssHeight: number,
  draw: (ctx: CanvasRenderingContext2D) => void,
  options?: { animate?: boolean },
): () => void {
  const drawRef = useRef(draw);
  drawRef.current = draw;
  const sizeRef = useRef({ w: 0, h: 0, dpr: 0 });

  const paint = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas || cssWidth <= 0 || cssHeight <= 0) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const last = sizeRef.current;
    if (last.w !== cssWidth || last.h !== cssHeight || last.dpr !== dpr) {
      canvas.width = cssWidth * dpr;
      canvas.height = cssHeight * dpr;
      canvas.style.width = `${cssWidth}px`;
      canvas.style.height = `${cssHeight}px`;
      sizeRef.current = { w: cssWidth, h: cssHeight, dpr };
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, cssWidth, cssHeight);
    drawRef.current(ctx);
  }, [canvasRef, cssWidth, cssHeight]);

  useEffect(() => {
    paint();
  }, [paint]);

  useEffect(() => {
    if (!options?.animate) return;
    let rafId = 0;
    const loop = () => {
      paint();
      rafId = requestAnimationFrame(loop);
    };
    rafId = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(rafId);
  }, [paint, options?.animate]);

  return paint;
}
