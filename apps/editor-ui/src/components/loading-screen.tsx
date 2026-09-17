"use client";

import React from "react";

export default function LoadingScreen() {
  return (
    <div
      className="fixed inset-0 flex flex-col items-center justify-center select-none"
      style={{ backgroundColor: "#0B0B0E" }}
    >
      <div className="flex items-center gap-3">
        <div
          className="w-5 h-5 rounded-full border-2 border-t-transparent animate-spin"
          style={{ borderColor: "rgba(197,174,255,0.3)", borderTopColor: "rgba(197,174,255,0.8)" }}
        />
        <span
          className="text-[13px] tracking-wide"
          style={{ color: "rgba(234,234,234,0.7)" }}
        >
          Loading...
        </span>
      </div>
    </div>
  );
}
