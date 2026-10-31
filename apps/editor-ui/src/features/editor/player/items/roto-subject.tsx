import React, { useEffect, useRef, useLayoutEffect } from "react";
import { resolveMatteBitmap } from "../../rotoscope/render/matte-source";
import { matteFrameIndexFromSourceMs } from "../mask/matte-time";

interface RotoSubjectVideoProps {
  src: string;
  setId: string;
  version: number;
  width: number;
  height: number;
  trimFromMs: number;
  /** Source-media time the current output frame represents (ms). */
  sourceTimeMs: number;
  maskStyle: React.CSSProperties;
  className?: string;
}

const handleVideoError = (e: any, src?: string) => {
  console.warn(
    "[rotoscope] subject video element error",
    src ? `src=${src}` : "",
    e,
  );
};

export const RotoSubjectVideo: React.FC<RotoSubjectVideoProps> = ({
  src,
  setId,
  version,
  width,
  height,
  trimFromMs,
  sourceTimeMs,
  maskStyle,
  className,
}) => {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const videoRef = useRef<HTMLVideoElement>(null);
  const rafRef = useRef<number | null>(null);
  const metaRef = useRef<{ fps: number; total: number } | null>(null);
  const matteRef = useRef<ImageBitmap | null>(null);
  const drawnFrameRef = useRef<number>(-1);
  // Read by the RAF loop without re-subscribing it every frame.
  const sourceTimeRef = useRef(sourceTimeMs);

  useLayoutEffect(() => {
    sourceTimeRef.current = sourceTimeMs;
    const v = videoRef.current;
    if (!v) return;
    const seekTime = sourceTimeMs / 1000;
    if (Math.abs(v.currentTime - seekTime) > 0.03) v.currentTime = seekTime;
  }, [sourceTimeMs]);

  useEffect(() => {
    let cancelled = false;
    const canvas = canvasRef.current;
    const v = videoRef.current;
    if (!canvas || !v) return;
    canvas.width = width;
    canvas.height = height;

    const paint = () => {
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      if (matteRef.current) {
        ctx.globalCompositeOperation = "destination-in";
        try {
          ctx.drawImage(matteRef.current, 0, 0, width, height);
        } catch {
          /* tainted canvas */
        }
        ctx.globalCompositeOperation = "source-over";
      }
    };

    const draw = () => {
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      if (v.readyState < 2 || v.videoWidth === 0) return;
      ctx.clearRect(0, 0, width, height);
      ctx.globalCompositeOperation = "source-over";
      try {
        ctx.drawImage(v, 0, 0, width, height);
      } catch {
        /* tainted canvas */
      }
      const m = metaRef.current;
      const fi = m
        ? matteFrameIndexFromSourceMs(sourceTimeRef.current, trimFromMs, m.fps, m.total)
        : -1;
      if (fi >= 0 && fi !== drawnFrameRef.current) {
        drawnFrameRef.current = fi;
        resolveMatteBitmap(setId, version, fi).then((res) => {
          if (cancelled) return;
          matteRef.current = res.bitmap;
          paint();
        });
      } else if (fi < 0) {
        matteRef.current = null;
      } else {
        paint();
      }
    };

    const loop = () => {
      draw();
      rafRef.current = requestAnimationFrame(loop);
    };
    rafRef.current = requestAnimationFrame(loop);
    v.addEventListener("seeked", draw);
    v.addEventListener("loadeddata", draw);
    return () => {
      if (rafRef.current) cancelAnimationFrame(rafRef.current);
      v.removeEventListener("seeked", draw);
      v.removeEventListener("loadeddata", draw);
      matteRef.current?.close?.();
    };
  }, [setId, version, width, height, trimFromMs]);

  useEffect(() => {
    let cancelled = false;
    import("../../rotoscope/render/matte-source").then((m) =>
      m.loadMeta(setId, version).then((mm) => {
        if (!cancelled && mm) metaRef.current = { fps: mm.fps, total: mm.totalFrames };
      }),
    );
    return () => {
      cancelled = true;
    };
  }, [setId, version]);

  return (
    <>
      <canvas
        ref={canvasRef}
        className={className}
        style={{ width: "100%", height: "100%", ...maskStyle }}
      />
      <video
        ref={videoRef}
        src={src}
        muted
        playsInline
        crossOrigin="anonymous"
        preload="auto"
        onError={(e) => handleVideoError(e, src)}
        style={{
          position: "absolute",
          width: 1,
          height: 1,
          opacity: 0,
          pointerEvents: "none",
          top: -20,
          left: -20,
        }}
      />
    </>
  );
};
