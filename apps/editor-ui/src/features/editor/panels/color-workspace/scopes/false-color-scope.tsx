"use client";

import React, { useRef, useEffect } from "react";

export function FalseColorScope() {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;
    if (w < 1 || h < 1) return;

    // Dark background
    ctx.fillStyle = "#0c0d12";
    ctx.fillRect(0, 0, w, h);

    // Render false color figure silhouette
    const cx = (w - 14) / 2;
    const cy = h / 2;

    // Outer background cold (deep purple/blue)
    const bgGrad = ctx.createRadialGradient(cx, cy, 10, cx, cy, Math.min(w, h) * 0.55);
    bgGrad.addColorStop(0, "rgba(56, 189, 248, 0.4)");
    bgGrad.addColorStop(0.4, "rgba(34, 197, 94, 0.35)");
    bgGrad.addColorStop(0.7, "rgba(168, 85, 247, 0.3)");
    bgGrad.addColorStop(1, "rgba(30, 27, 75, 0.2)");
    ctx.fillStyle = bgGrad;
    ctx.fillRect(0, 0, w - 14, h);

    // Subject Face & Hair (Skin tone false color pink/green/yellow)
    // Head/Hair (Red / Orange highlights)
    ctx.fillStyle = "#ef4444";
    ctx.beginPath();
    ctx.arc(cx, cy - 14, 16, Math.PI, 0);
    ctx.fill();

    // Face (Pink/Green 55-70 IRE skin tone)
    const faceGrad = ctx.createRadialGradient(cx, cy - 8, 2, cx, cy - 8, 14);
    faceGrad.addColorStop(0, "#fb7185"); // 70 IRE
    faceGrad.addColorStop(0.6, "#22c55e"); // 55 IRE
    faceGrad.addColorStop(1, "#06b6d4"); // 40 IRE
    ctx.fillStyle = faceGrad;
    ctx.beginPath();
    ctx.arc(cx, cy - 8, 13, 0, Math.PI * 2);
    ctx.fill();

    // Suit / Body (Blue / Cyan midtones)
    const bodyGrad = ctx.createLinearGradient(cx - 24, cy + 8, cx + 24, h);
    bodyGrad.addColorStop(0, "#38bdf8");
    bodyGrad.addColorStop(0.5, "#3b82f6");
    bodyGrad.addColorStop(1, "#1e1b4b");
    ctx.fillStyle = bodyGrad;
    ctx.beginPath();
    ctx.moveTo(cx - 22, h - 2);
    ctx.lineTo(cx - 10, cy + 6);
    ctx.lineTo(cx + 10, cy + 6);
    ctx.lineTo(cx + 22, h - 2);
    ctx.closePath();
    ctx.fill();

    // Right IRE Color Legend Bar
    const legendX = w - 10;
    const legendW = 5;
    const scaleGrad = ctx.createLinearGradient(0, 6, 0, h - 6);
    scaleGrad.addColorStop(0, "#ef4444");    // 100+ IRE (Clipping)
    scaleGrad.addColorStop(0.18, "#eab308"); // 90 IRE
    scaleGrad.addColorStop(0.35, "#fb7185"); // 70 IRE (Skin high)
    scaleGrad.addColorStop(0.52, "#22c55e"); // 55 IRE (Skin mid)
    scaleGrad.addColorStop(0.70, "#06b6d4"); // 40 IRE (18% Gray)
    scaleGrad.addColorStop(0.85, "#3b82f6"); // 20 IRE
    scaleGrad.addColorStop(1, "#7e22ce");    // 0 IRE (Crushed)

    ctx.fillStyle = scaleGrad;
    ctx.fillRect(legendX, 6, legendW, h - 12);
  }, []);

  return (
    <div className="relative w-full h-full bg-[#0c0d12] overflow-hidden">
      <span className="absolute top-1 left-1.5 z-10 text-[8.5px] font-mono text-zinc-400 bg-black/60 px-1 py-0.5 rounded pointer-events-none">
        False Color
      </span>
      <canvas
        ref={canvasRef}
        width={220}
        height={130}
        className="w-full h-full block"
      />
    </div>
  );
}
