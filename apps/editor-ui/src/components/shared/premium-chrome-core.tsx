"use client";

import * as React from "react";
import type { LucideIcon, LucideProps } from "lucide-react";

/**
 * Premium chrome glyph factory.
 *
 * Drop-in compatible with LucideIcon so it can shadow specific lucide exports
 * without touching call sites. Every glyph uses one geometry contract:
 * 24×24 viewBox, 3..21 optical inset, 1.6px round strokes, solid accents use
 * evenodd cut-outs (never fill="white"), and currentColor throughout.
 */
export const makePremiumIcon = (
  displayName: string,
  node: React.ReactNode,
  mode: "line" | "solid" = "line"
): LucideIcon => {
  const Component = React.forwardRef<SVGSVGElement, LucideProps>(
    ({ size = 24, color = "currentColor", strokeWidth = 1.6, className, style, ...rest }, ref) => (
      <svg
        ref={ref}
        xmlns="http://www.w3.org/2000/svg"
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill={mode === "solid" ? "currentColor" : "none"}
        stroke={mode === "line" ? "currentColor" : undefined}
        strokeWidth={mode === "line" ? strokeWidth : undefined}
        strokeLinecap="round"
        strokeLinejoin="round"
        color={color}
        className={className}
        style={style}
        aria-hidden="true"
        focusable="false"
        {...rest}
      >
        {node}
      </svg>
    )
  );
  Component.displayName = displayName;
  return Component as LucideIcon;
};

/** Shared dot used by menu / status glyphs. */
export const dot = (cx: number, cy: number, r = 1.05, opacity = 1) => (
  <circle key={`${cx}-${cy}`} cx={cx} cy={cy} r={r} fill="currentColor" stroke="none" opacity={opacity} />
);
