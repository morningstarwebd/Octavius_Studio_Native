"use client";

import React, { useState, useEffect, useRef } from "react";
import { Camera, Grid, Maximize2, Search } from "lucide-react";
import { cn } from "@/lib/utils";
import { captureFrameForScopes } from "../../video-scopes/compute-scopes";

export type StillGradeType = "base" | "warm" | "cool" | "cinematic" | "teal_orange" | "moody";

export interface StillDef {
  id: string;
  num: string;
  name: string;
  grade: StillGradeType;
  filter: string;
}

const DEFAULT_STILLS: StillDef[] = [
  { id: "01", num: "01", name: "Base", grade: "base", filter: "none" },
  { id: "02", num: "02", name: "Warm", grade: "warm", filter: "sepia(0.28) saturate(1.25) brightness(1.05)" },
  { id: "03", num: "03", name: "Cool", grade: "cool", filter: "hue-rotate(180deg) saturate(0.85) contrast(1.05)" },
  { id: "04", num: "04", name: "Cinematic", grade: "cinematic", filter: "contrast(1.35) saturate(1.15) brightness(0.95)" },
  { id: "05", num: "05", name: "Teal & Orange", grade: "teal_orange", filter: "contrast(1.2) saturate(1.3) sepia(0.2)" },
  { id: "06", num: "06", name: "Moody", grade: "moody", filter: "contrast(1.3) brightness(0.8) saturate(0.7)" },
];

interface GalleryStillsProps {
  onSelectStill?: (grade: StillGradeType) => void;
}

export function GalleryStills({ onSelectStill }: GalleryStillsProps) {
  const [stills, setStills] = useState<StillDef[]>(DEFAULT_STILLS);
  const [activeStill, setActiveStill] = useState<string>("01");
  const [videoFrame, setVideoFrame] = useState<ImageData | null>(null);
  const canvasRefs = useRef<Record<string, HTMLCanvasElement | null>>({});

  // Capture real video frame from the active preview monitor
  useEffect(() => {
    let running = true;
    let inflight = false;
    let lastSeq: number | null = null;
    let timer: NodeJS.Timeout;

    const poll = () => {
      if (!running) return;
      if (!inflight) {
        inflight = true;
        void captureFrameForScopes().then(({ image, sequence }) => {
          inflight = false;
          if (!running || !image) return;
          if (sequence !== null && sequence === lastSeq) return;
          lastSeq = sequence;
          setVideoFrame(image);
        });
      }
      timer = setTimeout(poll, 500); // 2 Hz sampling
    };

    poll();
    return () => {
      running = false;
      clearTimeout(timer);
    };
  }, []);

  // Render the video frame with grade filter on each still card's canvas
  useEffect(() => {
    stills.forEach((still) => {
      const canvas = canvasRefs.current[still.id];
      if (!canvas) return;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;

      const w = canvas.width;
      const h = canvas.height;

      if (videoFrame) {
        // Draw real captured video frame with still grade filter
        const tempCanvas = document.createElement("canvas");
        tempCanvas.width = videoFrame.width;
        tempCanvas.height = videoFrame.height;
        const tempCtx = tempCanvas.getContext("2d");
        if (tempCtx) {
          tempCtx.putImageData(videoFrame, 0, 0);
          ctx.save();
          ctx.filter = still.filter;
          ctx.drawImage(tempCanvas, 0, 0, w, h);
          ctx.restore();
        }
      } else {
        // Realistic cinematic video preview slate matching project video footage
        ctx.save();
        ctx.filter = still.filter;

        // Background studio backdrop
        const grad = ctx.createLinearGradient(0, 0, 0, h);
        grad.addColorStop(0, "#181a24");
        grad.addColorStop(0.5, "#2b2d3d");
        grad.addColorStop(1, "#111218");
        ctx.fillStyle = grad;
        ctx.fillRect(0, 0, w, h);

        // Warm key light glow
        const glow = ctx.createRadialGradient(w * 0.5, h * 0.35, 4, w * 0.5, h * 0.35, w * 0.45);
        glow.addColorStop(0, "rgba(251, 191, 36, 0.45)");
        glow.addColorStop(1, "rgba(251, 191, 36, 0)");
        ctx.fillStyle = glow;
        ctx.fillRect(0, 0, w, h);

        // 3D character silhouette head & torso
        ctx.fillStyle = "#334155";
        ctx.beginPath();
        ctx.arc(w * 0.5, h * 0.38, 12, 0, Math.PI * 2);
        ctx.fill();

        // Suit jacket shoulders
        ctx.fillStyle = "#1e293b";
        ctx.beginPath();
        ctx.moveTo(w * 0.28, h);
        ctx.lineTo(w * 0.38, h * 0.54);
        ctx.lineTo(w * 0.62, h * 0.54);
        ctx.lineTo(w * 0.72, h);
        ctx.closePath();
        ctx.fill();

        // White collared shirt & tie
        ctx.fillStyle = "#f8fafc";
        ctx.beginPath();
        ctx.moveTo(w * 0.46, h * 0.54);
        ctx.lineTo(w * 0.54, h * 0.54);
        ctx.lineTo(w * 0.5, h * 0.7);
        ctx.closePath();
        ctx.fill();

        ctx.restore();
      }
    });
  }, [videoFrame, stills]);

  // Grab Still action: captures current frame as a new still in the gallery
  const handleGrabStill = () => {
    const nextIdx = stills.length + 1;
    const numStr = nextIdx < 10 ? `0${nextIdx}` : `${nextIdx}`;
    const newStill: StillDef = {
      id: numStr,
      num: numStr,
      name: `Capture ${numStr}`,
      grade: "base",
      filter: "none",
    };
    setStills([...stills, newStill]);
    setActiveStill(newStill.id);
    onSelectStill?.("base");
  };

  return (
    <div className="flex flex-col gap-1 p-2 bg-[#101115] flex-shrink-0">
      {/* Header: STILLS (count) on left, DOUBLE-CLICK TO APPLY, action icons on right */}
      <div className="flex items-center justify-between text-zinc-400 px-0.5 pb-0.5">
        <span className="text-[8.5px] font-semibold tracking-wider text-zinc-300 uppercase">
          STILLS ({stills.length})
        </span>

        <span className="text-[7px] font-mono text-zinc-500 uppercase tracking-wider">
          DOUBLE - CLICK TO APPLY
        </span>

        <div className="flex items-center gap-1.5 text-zinc-400">
          <button
            onClick={handleGrabStill}
            className="p-0.5 hover:text-purple-400 transition-colors"
            title="Grab Still from Playhead (Ctrl+Alt+G)"
          >
            <Camera className="w-2.5 h-2.5" />
          </button>
          <button className="p-0.5 hover:text-zinc-200 transition-colors" title="Grid Layout">
            <Grid className="w-2.5 h-2.5" />
          </button>
          <button className="p-0.5 hover:text-zinc-200 transition-colors" title="Expand View">
            <Maximize2 className="w-2.5 h-2.5" />
          </button>
        </div>
      </div>

      {/* 3 columns x 2 rows Still Cards */}
      <div className="grid grid-cols-3 gap-1.5">
        {stills.map((still) => {
          const isSelected = activeStill === still.id;
          return (
            <button
              key={still.id}
              onClick={() => {
                setActiveStill(still.id);
                onSelectStill?.(still.grade);
              }}
              onDoubleClick={() => {
                setActiveStill(still.id);
                onSelectStill?.(still.grade);
              }}
              className={cn(
                "group flex flex-col rounded-[3px] bg-[#151722] border overflow-hidden transition-all text-left",
                isSelected
                  ? "border-[#9333ea] ring-1 ring-[#9333ea]/70 shadow-sm shadow-purple-950/40"
                  : "border-[#252838] hover:border-zinc-500"
              )}
            >
              {/* Actual Video Frame Canvas with Still Grade */}
              <div className="h-12 w-full relative bg-[#090a0d] overflow-hidden flex items-center justify-center">
                <canvas
                  ref={(el) => {
                    canvasRefs.current[still.id] = el;
                  }}
                  width={160}
                  height={90}
                  className="w-full h-full object-cover block"
                />
              </div>

              {/* Title footer */}
              <div className="px-1 py-0.5 bg-[#101118] text-center border-t border-[#1d1f2b]">
                <span className="text-[8px] font-medium text-zinc-300 truncate block">
                  {still.num} {still.name}
                </span>
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
}
