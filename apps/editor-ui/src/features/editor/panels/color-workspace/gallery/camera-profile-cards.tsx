"use client";

import React, { useEffect, useRef, useState } from "react";
import { cn } from "@/lib/utils";
import { captureFrameForScopes } from "../../video-scopes/compute-scopes";

export interface CameraProfileDef {
  id: string;
  name: string;
  badge: string;
  filter: string;
  lutName: string;
}

export const CAMERA_PROFILES: CameraProfileDef[] = [
  {
    id: "arri",
    name: "ARRI LogC",
    badge: "LogC3",
    filter: "contrast(0.7) brightness(1.15) saturate(0.75)",
    lutName: "ARRI LogC to Rec709",
  },
  {
    id: "red",
    name: "RED IPP2",
    badge: "IPP2",
    filter: "contrast(1.25) saturate(1.2) sepia(0.15)",
    lutName: "RED IPP2 Medium",
  },
  {
    id: "sony",
    name: "Sony S-Log3",
    badge: "S-Gamut3",
    filter: "contrast(0.85) brightness(1.05) saturate(0.9) hue-rotate(5deg)",
    lutName: "Sony S-Log3 to Rec709",
  },
  {
    id: "rec709",
    name: "Rec.709",
    badge: "Rec.709",
    filter: "none",
    lutName: "Rec.709 Standard",
  },
];

interface CameraProfileProps {
  activeProfile: string;
  onSelect: (id: string) => void;
}

export function CameraProfileCards({ activeProfile, onSelect }: CameraProfileProps) {
  const [videoFrame, setVideoFrame] = useState<ImageData | null>(null);
  const canvasRefs = useRef<Record<string, HTMLCanvasElement | null>>({});

  // Capture real video frame from active preview monitor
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
      timer = setTimeout(poll, 600);
    };

    poll();
    return () => {
      running = false;
      clearTimeout(timer);
    };
  }, []);

  // Render camera profile preview on each card's canvas
  useEffect(() => {
    CAMERA_PROFILES.forEach((p) => {
      const canvas = canvasRefs.current[p.id];
      if (!canvas) return;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;

      const w = canvas.width;
      const h = canvas.height;

      if (videoFrame) {
        // Draw real sampled video frame with camera profile curve
        const tempCanvas = document.createElement("canvas");
        tempCanvas.width = videoFrame.width;
        tempCanvas.height = videoFrame.height;
        const tempCtx = tempCanvas.getContext("2d");
        if (tempCtx) {
          tempCtx.putImageData(videoFrame, 0, 0);
          ctx.save();
          ctx.filter = p.filter;
          ctx.drawImage(tempCanvas, 0, 0, w, h);
          ctx.restore();
        }
      } else {
        // Draw photographic desert highway sunset frame matching reference
        ctx.save();
        ctx.filter = p.filter;

        // Sky gradient
        const skyGrad = ctx.createLinearGradient(0, 0, 0, h * 0.7);
        skyGrad.addColorStop(0, "#831843");
        skyGrad.addColorStop(0.35, "#c2410c");
        skyGrad.addColorStop(0.7, "#fbbf24");
        skyGrad.addColorStop(1, "#fef08a");
        ctx.fillStyle = skyGrad;
        ctx.fillRect(0, 0, w, h * 0.7);

        // Sun disc on horizon
        ctx.fillStyle = "#ffffff";
        ctx.beginPath();
        ctx.arc(w * 0.5, h * 0.62, 5, 0, Math.PI * 2);
        ctx.fill();

        // Mountain ridge silhouettes
        ctx.fillStyle = "#431407";
        ctx.beginPath();
        ctx.moveTo(0, h * 0.7);
        ctx.lineTo(w * 0.25, h * 0.55);
        ctx.lineTo(w * 0.5, h * 0.65);
        ctx.lineTo(w * 0.75, h * 0.52);
        ctx.lineTo(w, h * 0.68);
        ctx.lineTo(w, h);
        ctx.lineTo(0, h);
        ctx.closePath();
        ctx.fill();

        // Desert highway ground
        const groundGrad = ctx.createLinearGradient(0, h * 0.68, 0, h);
        groundGrad.addColorStop(0, "#292524");
        groundGrad.addColorStop(1, "#0c0a09");
        ctx.fillStyle = groundGrad;
        ctx.beginPath();
        ctx.moveTo(0, h * 0.68);
        ctx.lineTo(w, h * 0.68);
        ctx.lineTo(w, h);
        ctx.lineTo(0, h);
        ctx.closePath();
        ctx.fill();

        // Highway perspective
        ctx.fillStyle = "#1c1917";
        ctx.beginPath();
        ctx.moveTo(w * 0.48, h * 0.68);
        ctx.lineTo(w * 0.52, h * 0.68);
        ctx.lineTo(w * 0.65, h);
        ctx.lineTo(w * 0.35, h);
        ctx.closePath();
        ctx.fill();

        ctx.restore();
      }
    });
  }, [videoFrame]);

  return (
    <div className="grid grid-cols-4 gap-1 px-2 pt-0.5 pb-2">
      {CAMERA_PROFILES.map((p) => {
        const isSelected = activeProfile === p.id;
        return (
          <button
            key={p.id}
            onClick={() => onSelect(p.id)}
            className={cn(
              "group flex flex-col rounded-[3px] border overflow-hidden transition-colors text-left bg-[#13141b]",
              isSelected
                ? "border-[#9333ea] ring-1 ring-[#9333ea]/70 shadow-sm shadow-purple-950/40"
                : "border-[#252835] hover:border-zinc-500"
            )}
          >
            {/* 16:9 Canvas preview */}
            <div className="h-9 w-full relative bg-[#090a0d] overflow-hidden flex items-center justify-center">
              <canvas
                ref={(el) => {
                  canvasRefs.current[p.id] = el;
                }}
                width={120}
                height={68}
                className="w-full h-full object-cover block"
              />
            </div>

            {/* Title & Badge Footer matching reference */}
            <div className="px-1 py-0.5 bg-[#0e0f14] text-center border-t border-[#1e202c] flex flex-col items-center">
              <span className="text-[7.5px] font-semibold text-zinc-200 truncate block leading-tight">
                {p.name}
              </span>
              <span className="text-[6.5px] font-medium text-zinc-400 group-hover:text-purple-400 transition-colors">
                {p.badge}
              </span>
            </div>
          </button>
        );
      })}
    </div>
  );
}
