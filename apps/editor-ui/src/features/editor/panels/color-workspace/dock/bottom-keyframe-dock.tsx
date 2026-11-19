"use client";

import React from "react";
import { KeyframeTree } from "./keyframe-tree";
import { SplineGraphCanvas } from "./spline-graph-canvas";
import { AnimationCurveCard } from "./animation-curve-card";
import { GradeStackCard } from "./grade-stack-card";

export function BottomKeyframeDock() {
  return (
    <div className="h-[125px] flex items-stretch bg-[#0c0d12] border-t border-[#20222a] overflow-hidden flex-shrink-0">
      {/* 1. Keyframes Hierarchy Tree */}
      <KeyframeTree />

      {/* 2. Keyframe Spline Timeline & Bezier Curves Editor */}
      <SplineGraphCanvas />

      {/* 3. Animation Curve Ease Graph */}
      <AnimationCurveCard />

      {/* 4. Grade Stack (Compositing) */}
      <GradeStackCard />
    </div>
  );
}
