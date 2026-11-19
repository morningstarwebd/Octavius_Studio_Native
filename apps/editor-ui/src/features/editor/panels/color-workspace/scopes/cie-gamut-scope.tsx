"use client";

import React, { useRef, useEffect } from "react";
import { ChevronDown } from "lucide-react";

export function CIEGamutScope() {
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

    const padLeft = 18;
    const padBottom = 14;
    const padTop = 6;
    const padRight = 8;
    const plotW = w - padLeft - padRight;
    const plotH = h - padTop - padBottom;

    // Grid lines and Axis tick numbers matching reference
    ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
    ctx.lineWidth = 0.5;
    ctx.font = "6.5px monospace";
    ctx.fillStyle = "rgba(255, 255, 255, 0.35)";

    const yTicks = ["0.8", "0.6", "0.4", "0.2", "0.0"];
    yTicks.forEach((t, i) => {
      const y = padTop + (i / (yTicks.length - 1)) * plotH;
      ctx.beginPath();
      ctx.moveTo(padLeft, y);
      ctx.lineTo(padLeft + plotW, y);
      ctx.stroke();
      ctx.fillText(t, 2, y + 2);
    });

    const xTicks = ["0.0", "0.2", "0.4", "0.6", "0.8"];
    xTicks.forEach((t, i) => {
      const x = padLeft + (i / (xTicks.length - 1)) * plotW;
      ctx.beginPath();
      ctx.moveTo(x, padTop);
      ctx.lineTo(x, padTop + plotH);
      ctx.stroke();
      ctx.fillText(t, x - 4, h - 3);
    });

    // Spectral Locus horseshoe curve
    const locus = [
      [0.174, 0.005], [0.150, 0.020], [0.100, 0.100], [0.050, 0.300],
      [0.020, 0.500], [0.060, 0.680], [0.120, 0.750], [0.180, 0.780],
      [0.280, 0.750], [0.400, 0.600], [0.550, 0.420], [0.650, 0.330],
      [0.700, 0.280], [0.550, 0.200], [0.350, 0.100], [0.200, 0.020],
    ];

    ctx.save();
    ctx.beginPath();
    locus.forEach(([lx, ly], idx) => {
      const px = padLeft + (lx / 0.8) * plotW;
      const py = padTop + plotH - (ly / 0.9) * plotH;
      if (idx === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    });
    ctx.closePath();

    // Outer boundary stroke with spectral colors
    ctx.strokeStyle = "#4ade80";
    ctx.lineWidth = 1.2;
    ctx.stroke();

    // Rec.709 Gamut Triangle with smooth gradient fill
    const r709_R = [padLeft + (0.64 / 0.8) * plotW, padTop + plotH - (0.33 / 0.9) * plotH];
    const r709_G = [padLeft + (0.30 / 0.8) * plotW, padTop + plotH - (0.60 / 0.9) * plotH];
    const r709_B = [padLeft + (0.15 / 0.8) * plotW, padTop + plotH - (0.06 / 0.9) * plotH];

    ctx.beginPath();
    ctx.moveTo(r709_R[0], r709_R[1]);
    ctx.lineTo(r709_G[0], r709_G[1]);
    ctx.lineTo(r709_B[0], r709_B[1]);
    ctx.closePath();

    // Rainbow gradient fill
    const triGrad = ctx.createLinearGradient(r709_B[0], r709_B[1], r709_R[0], r709_G[1]);
    triGrad.addColorStop(0, "rgba(37, 99, 235, 0.85)");
    triGrad.addColorStop(0.3, "rgba(6, 182, 212, 0.85)");
    triGrad.addColorStop(0.6, "rgba(34, 197, 94, 0.85)");
    triGrad.addColorStop(0.85, "rgba(234, 179, 8, 0.85)");
    triGrad.addColorStop(1, "rgba(239, 68, 68, 0.85)");

    ctx.fillStyle = triGrad;
    ctx.fill();

    ctx.strokeStyle = "rgba(255, 255, 255, 0.85)";
    ctx.lineWidth = 1.2;
    ctx.stroke();

    // Red coordinate point on red corner matching reference image
    ctx.fillStyle = "#ef4444";
    ctx.beginPath();
    ctx.arc(r709_R[0], r709_R[1], 3, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = "#ffffff";
    ctx.lineWidth = 1;
    ctx.stroke();

    // White point D65
    const wpX = padLeft + (0.3127 / 0.8) * plotW;
    const wpY = padTop + plotH - (0.3290 / 0.9) * plotH;
    ctx.fillStyle = "#ffffff";
    ctx.beginPath();
    ctx.arc(wpX, wpY, 2.5, 0, Math.PI * 2);
    ctx.fill();

    ctx.restore();
  }, []);

  return (
    <div className="flex flex-col w-full h-full bg-[#0a0b10] border border-[#1b1c24] rounded-[2px] overflow-hidden select-none">
      {/* Header bar matching reference image */}
      <div className="h-4.5 px-1.5 bg-[#12131a] border-b border-[#1b1c24] flex items-center justify-between text-zinc-300 flex-shrink-0">
        <span className="text-[8px] font-semibold tracking-wide text-zinc-200">
          CIE 1931 (Gamut)
        </span>
        <button className="text-zinc-500 hover:text-zinc-200 p-0.5 transition-colors" title="Gamut Options">
          <ChevronDown className="w-2.5 h-2.5" />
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
