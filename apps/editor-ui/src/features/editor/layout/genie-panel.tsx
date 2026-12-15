import React, { useRef, useEffect, useState } from "react";
import { useRafThrottle } from "@/hooks/use-raf-throttle";
import { useIsRevealing } from "../panel-visibility-context";
import { registerPanelRef } from "../panels/panel-animation-layer";

export const GENIE_STYLE = `
.genie-layout-animating [data-panel],
.genie-layout-animating [data-slot="resizable-panel"] {
  transition: flex-basis var(--genie-layout-duration, 620ms) cubic-bezier(0.32, 0.72, 0, 1),
              flex-grow var(--genie-layout-duration, 620ms) cubic-bezier(0.32, 0.72, 0, 1),
              flex var(--genie-layout-duration, 620ms) cubic-bezier(0.32, 0.72, 0, 1),
              width var(--genie-layout-duration, 620ms) cubic-bezier(0.32, 0.72, 0, 1),
              height var(--genie-layout-duration, 620ms) cubic-bezier(0.32, 0.72, 0, 1) !important;
}
.genie-layout-animating .genie-panel-shell {
  transition: flex-basis var(--genie-layout-duration, 620ms) cubic-bezier(0.32, 0.72, 0, 1);
}
.genie-dock-pulse {
  --genie-pulse-scale: 1.02;
  animation: genie-dock-pulse 140ms cubic-bezier(0.16, 1, 0.3, 1);
}
@keyframes genie-dock-pulse {
  0% { transform: scale(1); filter: brightness(1); }
  40% { transform: scale(var(--genie-pulse-scale, 1.02)); filter: brightness(1.12); }
  100% { transform: scale(1); filter: brightness(1); }
}
.panel-expand-group {
  --peg-delay: 0ms;
  transition:
    opacity 180ms cubic-bezier(0.16, 1, 0.3, 1) var(--peg-delay),
    transform 180ms cubic-bezier(0.16, 1, 0.3, 1) var(--peg-delay),
    clip-path 200ms cubic-bezier(0.16, 1, 0.3, 1) var(--peg-delay);
  will-change: opacity, transform;
}
.panel-content-hidden .panel-expand-group {
  opacity: 0;
  transform: translateY(-8px);
}
.panel-expand-list {
  clip-path: inset(0 0 0 0);
}
.panel-content-hidden .panel-expand-group.panel-expand-list {
  clip-path: inset(0 0 65% 0);
}
@media (prefers-reduced-motion: reduce) {
  .panel-expand-group { transition: none !important; }
  .panel-content-hidden .panel-expand-group { opacity: 1; transform: none; clip-path: none; }
}
`;

export type GeniePanelType =
  | "projectPanel"
  | "effectControls"
  | "preview"
  | "sourceMonitor"
  | "audioMeters"
  | "keyframePanel"
  | "timeline"
  | "videoScopes"
  | "rotoscopePanel"
  | "audioLab";

export function GeniePanel({
  panel,
  children,
  className,
}: {
  panel: GeniePanelType;
  children: React.ReactNode;
  className?: string;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const revealing = useIsRevealing(panel);
  useEffect(() => {
    registerPanelRef(panel, ref.current);
    return () => registerPanelRef(panel, null);
  }, [panel]);

  return (
    <div
      ref={ref}
      data-genie-panel={panel}
      className={className}
      style={
        revealing
          ? { opacity: 0, pointerEvents: "none", transition: "opacity 140ms ease-out" }
          : { opacity: 1, transition: "opacity 140ms ease-out" }
      }
    >
      {children}
    </div>
  );
}

export function useMinSizePx(minPx: number): number {
  const [pct, setPct] = useState(() => {
    if (typeof window === "undefined") return 18;
    return Math.min(40, (minPx / window.innerWidth) * 100);
  });

  const update = useRafThrottle(() =>
    setPct(Math.min(40, (minPx / window.innerWidth) * 100)),
  );

  useEffect(() => {
    update();
    window.addEventListener("resize", update);
    return () => {
      window.removeEventListener("resize", update);
      update.cancel(); // AUDIT FIX: drop a queued frame on cleanup
    };
  }, [minPx, update]);

  return pct;
}
