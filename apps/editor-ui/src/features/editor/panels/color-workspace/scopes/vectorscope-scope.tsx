"use client";

import React, { useRef, useEffect } from "react";
import { SlidersHorizontal } from "lucide-react";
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

    // Pitch black background
    ctx.fillStyle = "#07080c";
    ctx.fillRect(0, 0, w, h);

    const cx = w / 2;
    const cy = h / 2;
    const radius = Math.min(w, h) * 0.44;

    // Outer Circle & 75% Circle
    ctx.strokeStyle = "rgba(255, 255, 255, 0.14)";
    ctx.lineWidth = 0.8;
    ctx.beginPath();
    ctx.arc(cx, cy, radius, 0, Math.PI * 2);
    ctx.stroke();

    ctx.beginPath();
    ctx.arc(cx, cy, radius * 0.75, 0, Math.PI * 2);
    ctx.stroke();

    // Crosshairs & Diagonal Angle lines
    ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
    ctx.lineWidth = 0.5;
    ctx.beginPath();
    ctx.moveTo(cx - radius, cy);
    ctx.lineTo(cx + radius, cy);
    ctx.moveTo(cx, cy - radius);
    ctx.lineTo(cx, cy + radius);

    // Diagonal radial lines
    for (let a = 45; a < 360; a += 90) {
      const rad = (a * Math.PI) / 180;
      ctx.moveTo(cx, cy);
      ctx.lineTo(cx + Math.cos(rad) * radius, cy + Math.sin(rad) * radius);
    }
    ctx.stroke();

    // Skin tone line (~122 degrees, Northwest)
    ctx.save();
    ctx.strokeStyle = "rgba(255, 185, 130, 0.45)";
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

    ctx.font = "7px monospace";
    targets.forEach((t) => {
      const rad = (t.angle * Math.PI) / 180;
      const tx = cx + Math.cos(rad) * radius * 0.75;
      const ty = cy - Math.sin(rad) * radius * 0.75;

      ctx.strokeStyle = "rgba(255, 214, 10, 0.5)";
      ctx.strokeRect(tx - 3, ty - 3, 6, 6);

      ctx.fillStyle = "rgba(255, 255, 255, 0.55)";
      ctx.fillText(t.name, tx + 4, ty + 2.5);
    });

    // Central Radiant Golden Bloom matching reference image
    const bloomGrad = ctx.createRadialGradient(cx, cy, 1, cx, cy, radius * 0.28);
    bloomGrad.addColorStop(0, "rgba(255, 255, 255, 0.95)");
    bloomGrad.addColorStop(0.2, "rgba(254, 240, 138, 0.85)");
    bloomGrad.addColorStop(0.5, "rgba(245, 158, 11, 0.55)");
    bloomGrad.addColorStop(1, "rgba(245, 158, 11, 0)");
    ctx.fillStyle = bloomGrad;
    ctx.beginPath();
    ctx.arc(cx, cy, radius * 0.28, 0, Math.PI * 2);
    ctx.fill();

    // Render vectorscope UV point cloud
    const count = data.vectorscopeLength;
    if (count > 0) {
      for (let i = 0; i < count; i += 1) {
        const u = data.vectorscopeU[i];
        const v = data.vectorscopeV[i];
        const px = cx + u * radius * 1.7;
        const py = cy - v * radius * 1.7;

        const dist = Math.sqrt(u * u + v * v);
        ctx.fillStyle = dist < 0.15 ? "rgba(254, 243, 199, 0.65)" : "rgba(245, 158, 11, 0.4)";
        ctx.fillRect(px, py, 1.2, 1.2);
      }
    }
  }, [data]);

  return (
    <div className="flex flex-col w-full h-full bg-[#0a0b10] border border-[#1b1c24] rounded-[2px] overflow-hidden select-none">
      {/* Header bar matching reference image */}
      <div className="h-4.5 px-1.5 bg-[#12131a] border-b border-[#1b1c24] flex items-center justify-between text-zinc-300 flex-shrink-0">
        <span className="text-[8px] font-semibold tracking-wide text-zinc-200">
          Vectorscope
        </span>
        <button className="text-zinc-500 hover:text-zinc-200 p-0.5 transition-colors" title="Vectorscope Settings">
          <SlidersHorizontal className="w-2.5 h-2.5" />
        </button>
      </div>

      {/* Canvas */}
      <div className="flex-1 w-full h-full relative overflow-hidden bg-[#07080c]">
        <canvas
          ref={canvasRef}
          width={240}
          height={130}
          className="w-full h-full block"
        />
      </div>
    </div>
  );
}
