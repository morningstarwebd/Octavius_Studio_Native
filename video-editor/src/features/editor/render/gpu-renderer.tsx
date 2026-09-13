/**
 * gpu-renderer.tsx
 * ─────────────────────────────────────────────────────────────
 * React component that integrates the WebGL render pipeline
 * into the editor's preview system.
 * 
 * This replaces CSS-based effect rendering with real GPU processing.
 */

"use client";

import { useEffect, useRef, useState, useCallback } from "react";
import { useEngineSelector } from "../engine/engine-provider";
import { selectActiveClip } from "../engine/selectors";
import { createWebGLBackend } from "./backends/webgl";
import { createEffectExecutor } from "./effect-executor";
import type { EffectPass, RenderSize, EffectPassParams } from "./render-types";

interface GpuRendererProps {
  width?: number;
  height?: number;
  className?: string;
}

export function GpuRenderer({ width = 1280, height = 720, className }: GpuRendererProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const backendRef = useRef<ReturnType<typeof createWebGLBackend> | null>(null);
  const executorRef = useRef<ReturnType<typeof createEffectExecutor> | null>(null);
  const [isInitialized, setIsInitialized] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Get selected clip from engine
  const selectedClip = useEngineSelector(selectActiveClip);

  // Initialize WebGL on mount
  useEffect(() => {
    const initRenderer = async () => {
      if (!canvasRef.current) return;

      try {
        // Create and initialize WebGL backend
        const backend = createWebGLBackend();
        const initResult = await backend.initialize(canvasRef.current);

        if (!initResult) {
          setError("Failed to initialize WebGL");
          return;
        }

        backendRef.current = backend;

        // Create effect executor
        const executor = createEffectExecutor();
        const execResult = await executor.initialize(canvasRef.current);

        if (!execResult) {
          setError("Failed to initialize effect executor");
          return;
        }

        executorRef.current = executor;
        setIsInitialized(true);
        console.log("✅ GPU Renderer initialized successfully");
      } catch (err) {
        console.error("GPU Renderer init error:", err);
        setError(err instanceof Error ? err.message : "Unknown error");
      }
    };

    initRenderer();

    // Cleanup
    return () => {
      executorRef.current?.destroy();
      backendRef.current?.destroy();
    };
  }, []);

  // Render when clip or effects change
  useEffect(() => {
    if (!isInitialized || !canvasRef.current || !executorRef.current || !selectedClip) {
      return;
    }

    const renderFrame = async () => {
      const size: RenderSize = { width, height, frameRate: 30 };
      
      // Get effects from clip. The engine stores appliedEffects at the clip
      // root AND in details.appliedEffects (synced by the reducer). Some legacy
      // payloads only populate details, so check both.
      const clipAny = selectedClip as any;
      const appliedEffects: any[] =
        clipAny?.appliedEffects
        ?? clipAny?.details?.appliedEffects
        ?? [];
      
      if (appliedEffects.length === 0) {
        // No effects - just clear canvas
        const ctx = canvasRef.current?.getContext("2d");
        if (ctx) {
          ctx.clearRect(0, 0, width, height);
        }
        return;
      }

      // Convert engine effects to render effect passes
      const effectPasses: EffectPass[] = appliedEffects.map((eff: any, idx: number) => ({
        id: `${selectedClip.id}-effect-${idx}`,
        effectKind: eff.kind,
        name: eff.kind,
        enabled: !(eff.params as any)?.__muted,
        params: (eff.params || {}) as EffectPassParams,
        execution: {
          preferred: "webgl",
          fallback: ["css", "canvas2d"],
          supportsKeyframes: true,
          complexity: "medium",
          estimatedMemory: 0,
        },
      }));

      // Apply effects - for now, we'll do a simple test render
      // In full implementation, this would decode video frames and apply shaders
      console.log("🎨 Rendering effects:", effectPasses.map(e => e.effectKind));
    };

    renderFrame();
  }, [selectedClip, isInitialized, width, height]);

  if (error) {
    return (
      <div className="flex items-center justify-center bg-red-500/20 text-red-400 p-4">
        GPU Renderer Error: {error}
      </div>
    );
  }

  return (
    <div className="relative">
      <canvas
        ref={canvasRef}
        width={width}
        height={height}
        className={className}
        style={{ 
          width: "100%", 
          height: "100%",
          objectFit: "contain",
          background: "#000"
        }}
      />
      {!isInitialized && (
        <div className="absolute inset-0 flex items-center justify-center bg-black/50">
          <span className="text-white">Initializing GPU...</span>
        </div>
      )}
    </div>
  );
}

// Hook for using GPU rendering in any component
export function useGpuRenderer() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [isReady, setIsReady] = useState(false);

  const initialize = useCallback(async (canvas: HTMLCanvasElement) => {
    const backend = createWebGLBackend();
    const result = await backend.initialize(canvas);
    
    if (result) {
      canvasRef.current = canvas;
      setIsReady(true);
    }
    
    return result;
  }, []);

  return { canvasRef, isReady, initialize };
}

export default GpuRenderer;