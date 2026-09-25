/**
 * color-workspace/embedded-scopes.tsx — Embedded video scopes for color workspace
 * Renders waveform, RGB parade, vectorscope, histogram in a compact layout.
 * Reuses the same computation and rendering as VideoScopesPanel but without floating wrapper.
 */

import { useCallback, useEffect, useRef, useState } from "react";
import { captureFrameForScopes, computeScopes } from "../video-scopes/compute-scopes";
import { drawWaveform, drawRGBParade, drawVectorscope, drawHistogram } from "../video-scopes/render-scopes";
import { useEngineSelector } from "../../engine/engine-provider";

type ScopeType = "waveform" | "parade" | "vectorscope" | "histogram";

const SCOPE_TYPES: { type: ScopeType; label: string }[] = [
  { type: "waveform", label: "Waveform" },
  { type: "parade", label: "Parade" },
  { type: "vectorscope", label: "Vectorscope" },
  { type: "histogram", label: "Histogram" },
];

export function EmbeddedScopes() {
  const [activeScope, setActiveScope] = useState<ScopeType>("waveform");
  const isPlaying = useEngineSelector((s) => s.ui?.isPlaying ?? false);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const rafRef = useRef<number>(0);
  const scopeDataRef = useRef<ReturnType<typeof computeScopes> | null>(null);
  const inflightRef = useRef(false);
const lastSequenceRef = useRef<number | null>(null);

  const renderLoop = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;

    // Capture and compute. Phase 1: the readback (native delivered frame) is
    // the source; the capture is rate-limited and shared across consumers.
    // Async with an in-flight guard so a slow read never stacks — the loop
    // keeps painting the last computed data meanwhile. The sequence guard
    // skips the recompute entirely when the monitor has not advanced, which is
    // what kept a panel-resize drag from recomputing scopes on every frame.
    if (!inflightRef.current) {
      inflightRef.current = true;
      void captureFrameForScopes().then(({ image, sequence }) => {
        inflightRef.current = false;
        if (!image) return;
        if (sequence !== null && sequence === lastSequenceRef.current) return;
        lastSequenceRef.current = sequence;
        scopeDataRef.current = computeScopes(image);
      });
    }

    // Skip if canvas has no dimensions yet
    if (w < 1 || h < 1) {
      rafRef.current = requestAnimationFrame(renderLoop);
      return;
    }

    // Clear
    ctx.fillStyle = "rgb(13,14,16)";
    ctx.fillRect(0, 0, w, h);

    const data = scopeDataRef.current;
    if (!data) {
      rafRef.current = requestAnimationFrame(renderLoop);
      return;
    }

    // Draw active scope
    switch (activeScope) {
      case "waveform":
        drawWaveform(ctx, data.waveform, w, h);
        break;
      case "parade":
        drawRGBParade(ctx, data.rgbParade, w, h);
        break;
      case "vectorscope":
        drawVectorscope(ctx, data, Math.min(w, h));
        break;
      case "histogram":
        drawHistogram(ctx, data.histogram, w, h);
        break;
    }

    // Throttle to ~15fps during playback to reduce main-thread pressure
    if (isPlaying) {
      setTimeout(() => {
        rafRef.current = requestAnimationFrame(renderLoop);
      }, 66);
    } else {
      rafRef.current = requestAnimationFrame(renderLoop);
    }
  }, [activeScope, isPlaying]);

  useEffect(() => {
    rafRef.current = requestAnimationFrame(renderLoop);
    return () => cancelAnimationFrame(rafRef.current);
  }, [renderLoop]);

  // Resize canvas to fill container
  const containerRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const container = containerRef.current;
    const canvas = canvasRef.current;
    if (!container || !canvas) return;

    const observer = new ResizeObserver(() => {
      const rect = container.getBoundingClientRect();
      canvas.width = Math.round(rect.width);
      canvas.height = Math.round(rect.height);
    });
    observer.observe(container);
    return () => observer.disconnect();
  }, []);

  return (
    <div className="h-full flex flex-col">
      {/* Scope type tabs */}
      <div className="flex gap-1 px-2 py-1 border-b border-border/30">
        {SCOPE_TYPES.map(({ type, label }) => (
          <button
            key={type}
            onClick={() => setActiveScope(type)}
            className={`px-2 py-0.5 text-[10px] rounded ${
              activeScope === type
                ? "bg-primary text-primary-foreground"
                : "text-muted-foreground hover:text-foreground"
            }`}
          >
            {label}
          </button>
        ))}
      </div>

      {/* Canvas */}
      <div ref={containerRef} className="flex-1 min-h-0">
        <canvas ref={canvasRef} className="w-full h-full" />
      </div>
    </div>
  );
}
