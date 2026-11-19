"use client";

import React, { useRef, useEffect } from "react";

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

    ctx.fillStyle = "#0c0d12";
    ctx.fillRect(0, 0, w, h);

    const pad = 10;
    const cw = w - pad * 2;
    const ch = h - pad * 2;

    // Grid lines
    ctx.strokeStyle = "rgba(255, 255, 255, 0.06)";
    ctx.lineWidth = 0.5;
    for (let i = 0; i <= 4; i++) {
      const y = pad + (i / 4) * ch;
      ctx.beginPath();
      ctx.moveTo(pad, y);
      ctx.lineTo(w - pad, y);
      ctx.stroke();

      const x = pad + (i / 4) * cw;
      ctx.beginPath();
      ctx.moveTo(x, pad);
      ctx.lineTo(x, h - pad);
      ctx.stroke();
    }

    // Horseshoe outline (Spectral locus approximation)
    ctx.save();
    ctx.beginPath();
    const locus = [
      [0.174, 0.005], [0.150, 0.020], [0.100, 0.100], [0.050, 0.300],
      [0.020, 0.500], [0.080, 0.700], [0.180, 0.780], [0.300, 0.750],
      [0.450, 0.520], [0.550, 0.420], [0.650, 0.330], [0.700, 0.280],
      [0.550, 0.200], [0.350, 0.100], [0.200, 0.020]
    ];
    locus.forEach(([lx, ly], idx) => {
      const px = pad + lx * cw * 1.1;
      const py = h - pad - ly * ch * 1.1;
      if (idx === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    });
    ctx.closePath();

    const grad = ctx.createLinearGradient(pad, h - pad, w - pad, pad);
    grad.addColorStop(0, "#2563eb");
    grad.addColorStop(0.25, "#06b6d4");
    grad.addColorStop(0.5, "#22c55e");
    grad.addColorStop(0.75, "#eab308");
    grad.addColorStop(1, "#ef4444");

    ctx.fillStyle = grad;
    ctx.globalAlpha = 0.85;
    ctx.fill();
    ctx.strokeStyle = "#ffffff";
    ctx.lineWidth = 1;
    ctx.stroke();
    ctx.restore();

    // Rec.709 Triangle
    ctx.strokeStyle = "rgba(255, 255, 255, 0.9)";
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    const r709_R = [pad + 0.64 * cw * 1.1, h - pad - 0.33 * ch * 1.1];
    const r709_G = [pad + 0.30 * cw * 1.1, h - pad - 0.60 * ch * 1.1];
    const r709_B = [pad + 0.15 * cw * 1.1, h - pad - 0.06 * ch * 1.1];
    ctx.moveTo(r709_R[0], r709_R[1]);
    ctx.lineTo(r709_G[0], r709_G[1]);
    ctx.lineTo(r709_B[0], r709_B[1]);
    ctx.closePath();
    ctx.stroke();

    // D65 White point
    const wp = [pad + 0.3127 * cw * 1.1, h - pad - 0.3290 * ch * 1.1];
    ctx.fillStyle = "#ffffff";
    ctx.beginPath();
    ctx.arc(wp[0], wp[1], 2, 0, Math.PI * 2);
    ctx.fill();
  }, []);

  return (
    <div className="relative w-full h-full bg-[#0c0d12] overflow-hidden">
      <span className="absolute top-1 left-1.5 z-10 text-[8.5px] font-mono text-zinc-400 bg-black/60 px-1 py-0.5 rounded pointer-events-none">
        CIE 1931 (Gamut)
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
