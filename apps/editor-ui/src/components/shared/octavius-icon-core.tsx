"use client";

import * as React from "react";

/**
 * Octavius Glyph System v2 — geometry foundation.
 *
 * This is the single source of truth for the custom Octavius pictogram family.
 * Every glyph in the family is built from these primitives so that weight,
 * corner treatment, optical inset and theming are identical across panels.
 *
 * Contract (non-negotiable for any new glyph):
 *   • 24×24 viewBox; all artwork lives inside the 3..21 optical square.
 *   • Solid glyphs inherit `currentColor`. Negative space is cut with
 *     `fillRule="evenodd"` — NEVER with fill="white" (that breaks light UI).
 *   • Line glyphs use the shared LINE attrs: 1.5px, round caps and joins.
 *   • Opacity is hierarchy only: 1 / 0.75 / 0.55 / 0.3. Nothing below 0.2.
 *   • Decorative only: aria-hidden + focusable=false on every glyph.
 */

export type OctaviusIconSize = 14 | 16 | 18 | 20 | 24 | 32 | 40;

export interface OctaviusIconProps
  extends Omit<React.SVGProps<SVGSVGElement>, "width" | "height" | "fill"> {
  size?: OctaviusIconSize | number;
}

/** Controlled size scale. Never use arbitrary pixel values in panel chrome. */
export const OCTAVIUS_ICON_SIZE = {
  /** Dense timeline / inline controls. */
  timeline: 14,
  /** Panel rows, category headers, effect cards. */
  panel: 16,
  /** Category glyphs and tab buttons. */
  category: 16,
  /** Workspace-level controls. */
  workspace: 18,
  /** Large tab glyphs. */
  tab: 18,
  /** Empty-state illustrations. */
  empty: 40,
} as const;

type GlyphProps = OctaviusIconProps & {
  children: React.ReactNode;
  /** false = line construction, true (default) = solid construction. */
  solid?: boolean;
};

/** The only <svg> emitter in the family. */
export const Glyph: React.FC<GlyphProps> = ({
  size = OCTAVIUS_ICON_SIZE.panel,
  className,
  solid = true,
  children,
  ...props
}) => (
  <svg
    xmlns="http://www.w3.org/2000/svg"
    viewBox="0 0 24 24"
    width={size}
    height={size}
    fill={solid ? "currentColor" : "none"}
    stroke={solid ? undefined : "currentColor"}
    aria-hidden="true"
    focusable="false"
    className={className}
    {...props}
  >
    {children}
  </svg>
);

/** Shared stroke attributes for line-constructed glyphs. */
export const LINE = {
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.5,
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
} as const;

/** Shared evenodd cut attributes for negative-space geometry. */
export const CUT = {
  fillRule: "evenodd" as const,
  clipRule: "evenodd" as const,
} as const;
