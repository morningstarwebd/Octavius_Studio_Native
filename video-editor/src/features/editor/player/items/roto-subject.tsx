import React, { useEffect, useRef, useLayoutEffect } from "react";
import { useCurrentFrame } from "remotion";
import { resolveMatteBitmap, resolveMatteFrameIndex } from "../../rotoscope/render/matte-source";

interface RotoSubjectVideoProps {
  src: string;
  setId: string;
  version: number;
  width: number;
  height: number;
  fps: number;
  trimFromMs: number;
  speedLUT: ArrayLike<number> | null;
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
  fps,
  trimFromMs,
  speedLUT,
  maskStyle,
  className,
}) => {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const videoRef = useRef<HTMLVideoElement>(null);
  const rafRef = useRef<number | null>(null);
  const metaRef = useRef<{ fps: number; total: number } | null>(null);
  const matteRef = useRef<ImageBitmap | null>(null);
  const drawnFrameRef = useRef<number>(-1);

  useLayoutEffect(() => {
    const v = videoRef.current;
    if (!v) return;
    const currentFrame = useCurrentFrame();
    const sourceTimeMs = speedLUT
      ? (speedLUT[Math.min(currentFrame, speedLUT.length - 1)] ?? 0)
      : 0;
    const seekTime = trimFromMs / 1000 + sourceTimeMs / 1000;
    if (Math.abs(v.currentTime - seekTime) > 0.03) v.currentTime = seekTime;
  });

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
      const trimFromSec = trimFromMs / 1000;
      const localTime = Math.max(0, v.currentTime - trimFromSec);
      const fi = m ? resolveMatteFrameIndex(localTime, m.fps, m.total) : -1;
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
  }, [setId, version, width, height, fps, trimFromMs, speedLUT]);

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
