"use client";

import React, { useRef, useEffect } from "react";
import type { ScopeData } from "../../video-scopes/compute-scopes";

interface VectorscopeScopeProps {
  data: ScopeData;
}

export function VectorscopeScope({ data }: VectorscopeScopeProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;
    if (w < 1 || h < 1) return;

    ctx.fillStyle = "#0c0d12";
    ctx.fillRect(0, 0, w, h);

    const cx = w / 2;
    const cy = h / 2;
    const radius = Math.min(w, h) * 0.42;

    // Outer Circle & 75% Circle
    ctx.strokeStyle = "rgba(255, 255, 255, 0.12)";
    ctx.lineWidth = 0.8;
    ctx.beginPath();
    ctx.arc(cx, cy, radius, 0, Math.PI * 2);
    ctx.stroke();

    ctx.beginPath();
    ctx.arc(cx, cy, radius * 0.75, 0, Math.PI * 2);
    ctx.stroke();

    // Center Crosshair
    ctx.beginPath();
    ctx.moveTo(cx - 6, cy);
    ctx.lineTo(cx + 6, cy);
    ctx.moveTo(cx, cy - 6);
    ctx.lineTo(cx, cy + 6);
    ctx.stroke();

    // Skin tone line (~122 degrees, Northwest)
    ctx.save();
    ctx.strokeStyle = "rgba(255, 200, 150, 0.4)";
    ctx.setLineDash([2, 3]);
    ctx.beginPath();
    const skinAngle = (122 * Math.PI) / 180;
    ctx.moveTo(cx, cy);
    ctx.lineTo(cx - Math.sin(skinAngle) * radius * 0.95, cy + Math.cos(skinAngle) * radius * 0.95);
    ctx.stroke();
    ctx.restore();

    // Target boxes: R, Mg, B, Cy, G, Yl
    const targets = [
      { name: "R", angle: 104, color: "#ff453a" },
      { name: "Mg", angle: 61, color: "#bf5af2" },
      { name: "B", angle: 347, color: "#0a84ff" },
      { name: "Cy", angle: 284, color: "#64d2ff" },
      { name: "G", angle: 241, color: "#30d158" },
      { name: "Yl", angle: 167, color: "#ffd60a" },
    ];

    ctx.font = "7.5px monospace";
    targets.forEach((t) => {
      const rad = (t.angle * Math.PI) / 180;
      const tx = cx + Math.cos(rad) * radius * 0.75;
      const ty = cy - Math.sin(rad) * radius * 0.75;

      ctx.strokeStyle = "rgba(255, 214, 10, 0.6)";
      ctx.strokeRect(tx - 3, ty - 3, 6, 6);

      ctx.fillStyle = "rgba(255, 255, 255, 0.6)";
      ctx.fillText(t.name, tx + 4, ty + 2);
    });

    // Render vectorscope cloud
    const count = data.vectorscopeLength;
    if (count > 0) {
      ctx.fillStyle = "rgba(255, 225, 120, 0.35)";
      for (let i = 0; i < count; i += 2) {
        const u = data.vectorscopeU[i];
        const v = data.vectorscopeV[i];
        const px = cx + u * radius * 1.6;
        const py = cy - v * radius * 1.6;
        ctx.fillRect(px, py, 1.2, 1.2);
      }
    }
  }, [data]);

  return (
    <div className="relative w-full h-full bg-[#0c0d12] overflow-hidden">
      <span className="absolute top-1 left-1.5 z-10 text-[8.5px] font-mono text-zinc-400 bg-black/60 px-1 py-0.5 rounded pointer-events-none">
        Vectorscope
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
