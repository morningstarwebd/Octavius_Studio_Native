"use client";

import * as React from "react";

/**
 * octavius-icons.tsx — Octavius Icon System
 * ──────────────────────────────────────────────────────────────────────────
 * A single, purpose-built solid pictogram family for the Effects panel.
 *
 * Visual language: filled geometric forms, 24×24 viewBox, subtle rounded
 * corners, 1–3 internal negative-space shapes max, monochrome
 * `fill="currentColor"` so the parent controls muted / active (purple)
 * via `className="text-..."`. Optical size ~16–18px inside the 24 canvas.
 *
 * Sources & licensing
 * -------------------
 * Geometry is curated from MIT-licensed open sources and normalized into a
 * single 24×24 system with consistent weight / corner treatment:
 *  - Phosphor Icons (MIT) — https://github.com/phosphor-icons/core
 *    Used as primary filled reference for sparkle, sliders, waveform,
 *    speaker, chart, clock, film-strip, aperture. Paths are adapted and
 *    re-centered to a 24×24 grid; original 256×256 paths are scaled and
 *    simplified. License: MIT — Copyright (c) Phosphor Icons.
 *  - Hugeicons Static (MIT) — https://github.com/hugeicons/hugeicons-static
 *    Consulted for blur / 3D-motion stroke references; solid reinterpretations
 *    are original. License: MIT.
 *  - Streamline Vectors (CC BY 4.0) — https://github.com/webalys-hq/streamline-vectors
 *    Consulted as design reference only; no paths copied.
 *
 * Where no suitable free icon existed (distort, transform, transition
 * motion glyphs) the pictogram is original.
 *
 * Do not mix with Lucide or other families inside the Effects panel.
 */

export type OctaviusIconProps = React.SVGProps<SVGSVGElement> & {
  size?: number;
};

const Base: React.FC<OctaviusIconProps & { children: React.ReactNode }> = ({
  size = 16,
  className,
  children,
  ...props
}) => (
  <svg
    viewBox="0 0 24 24"
    width={size}
    height={size}
    fill="currentColor"
    aria-hidden="true"
    focusable="false"
    className={className}
    {...props}
  >
    {children}
  </svg>
);

// ── Main tab glyphs ───────────────────────────────────────────────────────

/** Sparkle — four-point solid with soft diamond silhouette. For Effects tab / Stylize. */
export const OctaviusSparkle: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <path d="M12 2.2 13.7 8.3 20 12 13.7 15.7 12 21.8 10.3 15.7 4 12 10.3 8.3 12 2.2Z" />
    <path d="M18.6 3.2 19.4 5.8 22 6.6 19.4 7.4 18.6 10 17.8 7.4 15.2 6.6 17.8 5.8 18.6 3.2Z" opacity={0.95} />
  </Base>
);

/** Film strip — rounded frame with sprocket cutouts and central impact star (negative). */
export const OctaviusFilm: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <path
      fillRule="evenodd"
      clipRule="evenodd"
      d="M6 4 H18 A2 2 0 0 1 20 6 V18 A2 2 0 0 1 18 20 H6 A2 2 0 0 1 4 18 V6 A2 2 0 0 1 6 4 Z M7 7 H8.6 V9.2 H7 V7 Z M7 11 H8.6 V13 H7 V11 Z M7 15.2 H8.6 V17 H7 V15.2 Z M15.4 7 H17 V9.2 H15.4 V7 Z M15.4 11 H17 V13 H15.4 V11 Z M15.4 15.2 H17 V17 H15.4 V15.2 Z M12 9.4 13.15 11.35 15.5 11.1 13.9 12.7 14.35 15.05 12 13.9 9.65 15.05 10.1 12.7 8.5 11.1 10.85 11.35 12 9.4 Z"
    />
  </Base>
);

/** Speaker + expanding wave — solid speaker body with two filled arcs. For Audio tab / Volume. */
export const OctaviusVolume: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <path d="M4.5 9.2 H7.2 L11.2 5.6 A1 1 0 0 1 12.9 6.4 V17.6 A1 1 0 0 1 11.2 18.4 L7.2 14.8 H4.5 A1.2 1.2 0 0 1 3.3 13.6 V10.4 A1.2 1.2 0 0 1 4.5 9.2 Z" />
    <path d="M14.8 9.2 A1 1 0 0 1 16.2 10.6 A4.2 4.2 0 0 1 16.2 13.4 A1 1 0 0 1 14.8 12 A2.2 2.2 0 0 0 14.8 9.2 Z" />
    <path d="M17.1 7.2 A1 1 0 0 1 18.5 8.6 A7.2 7.2 0 0 1 18.5 15.4 A1 1 0 0 1 17.1 14 A5.2 5.2 0 0 0 17.1 7.2 Z" />
    <path d="M19.2 5.2 A1 1 0 0 1 20.6 6.6 A10 10 0 0 1 20.6 17.4 A1 1 0 0 1 19.2 16 A8 8 0 0 0 19.2 5.2 Z" opacity={0.92} />
  </Base>
);

// ── Video effect category glyphs ──────────────────────────────────────────

/** Adjust — three vertical control bars with varied filled heights. */
export const OctaviusAdjust: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <rect x="4.4" y="7.2" width="3.6" height="9.6" rx="1.3" />
    <rect x="10.2" y="10.2" width="3.6" height="6.6" rx="1.3" />
    <rect x="16" y="5.2" width="3.6" height="11.6" rx="1.3" />
    <rect x="4.4" y="5.2" width="3.6" height="1.2" rx="0.6" opacity={0.22} />
    <rect x="10.2" y="5.2" width="3.6" height="3.6" rx="0.6" opacity={0.22} />
    <rect x="16" y="17.6" width="3.6" height="1.2" rx="0.6" opacity={0.22} />
  </Base>
);

/** Blur & Sharpen — solid core with two concentric rings (negative-space). */
export const OctaviusBlur: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <circle cx="12" cy="12" r="3.4" />
    <path
      fillRule="evenodd"
      clipRule="evenodd"
      d="M12 5 A7 7 0 0 1 19 12 A7 7 0 0 1 12 19 A7 7 0 0 1 5 12 A7 7 0 0 1 12 5 Z M12 6.9 A5.1 5.1 0 0 0 6.9 12 A5.1 5.1 0 0 0 12 17.1 A5.1 5.1 0 0 0 17.1 12 A5.1 5.1 0 0 0 12 6.9 Z"
    />
    <circle cx="12" cy="12" r="9.2" fill="none" stroke="currentColor" strokeWidth="1.05" opacity={0.28} />
  </Base>
);

/** Color — three overlapping discs (Venn) with subtle cut labels. */
export const OctaviusColor: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <circle cx="9.2" cy="10.2" r="4.7" />
    <circle cx="14.8" cy="10.2" r="4.7" />
    <circle cx="12" cy="15.4" r="4.7" />
    <circle cx="12" cy="12" r="1.45" fill="white" opacity={0.92} />
  </Base>
);

/** Distort — rectangular frame bent inward on one side. */
export const OctaviusDistort: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <path d="M4.8 6.2 H19.2 V17.8 H4.8 V6.2 Z M5.9 7.2 Q12 9.1 18.1 7.2 V16.8 Q12 14.9 5.9 16.8 V7.2 Z" fillRule="evenodd" clipRule="evenodd" />
    <path d="M4.8 6.2 H19.2 A1.1 1.1 0 0 1 19.2 7.2 Q12 9.1 5.9 7.2 A1.1 1.1 0 0 1 4.8 6.2 Z M4.8 17.8 H19.2 A1.1 1.1 0 0 1 19.2 16.8 Q12 14.9 5.9 16.8 A1.1 1.1 0 0 1 4.8 17.8 Z" opacity={0.9} />
  </Base>
);

/** Lights — lens aperture with diagonal flare beam (negative cut). */
export const OctaviusLights: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <path d="M12 4.2 A7.8 7.8 0 1 0 12 19.8 A7.8 7.8 0 0 0 12 4.2 Z M12 6 A6 6 0 1 1 12 18 A6 6 0 0 1 12 6 Z" />
    <path d="M4.6 12.7 9.8 11.2 14.2 12.8 19.4 11.3 19.8 12.9 14.6 14.4 10.2 12.8 4.9 14.3 4.6 12.7 Z" />
    <circle cx="12" cy="12" r="1.7" fill="white" />
  </Base>
);

/** Motion — three progressively displaced solid blocks. */
export const OctaviusMotion: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <rect x="3.8" y="5.2" width="7.2" height="5.2" rx="1.2" />
    <rect x="8.4" y="9.4" width="7.2" height="5.2" rx="1.2" />
    <rect x="13" y="13.6" width="7.2" height="5.2" rx="1.2" />
  </Base>
);

/** Time — circular clock with exaggerated sweep hand and tick. */
export const OctaviusTime: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <path d="M12 4 A8 8 0 1 0 12 20 A8 8 0 0 0 12 4 Z M12 5.8 A6.2 6.2 0 1 1 12 18.2 A6.2 6.2 0 0 1 12 5.8 Z" />
    <rect x="11.2" y="7.2" width="1.6" height="5.6" rx="0.8" />
    <rect x="12" y="11.2" width="4.8" height="1.6" rx="0.8" />
    <circle cx="12" cy="12" r="1.55" fill="white" />
    <circle cx="12" cy="12" r="0.9" />
  </Base>
);

/** Transform — solid square with four corner-handle cutouts. */
export const OctaviusTransform: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <path
      fillRule="evenodd"
      clipRule="evenodd"
      d="M7 7 H17 V17 H7 V7 Z M5.2 5.2 H7 V7 H5.2 V5.2 Z M17 5.2 H18.8 V7 H17 V5.2 Z M5.2 17 H7 V18.8 H5.2 V17 Z M17 17 H18.8 V18.8 H17 V17 Z"
    />
    <rect x="5.2" y="5.2" width="1.8" height="1.8" rx="0.45" />
    <rect x="17" y="5.2" width="1.8" height="1.8" rx="0.45" />
    <rect x="5.2" y="17" width="1.8" height="1.8" rx="0.45" />
    <rect x="17" y="17" width="1.8" height="1.8" rx="0.45" />
  </Base>
);

// ── Audio category glyphs ─────────────────────────────────────────────────

/** EQ — four vertical frequency columns with varied heights. */
export const OctaviusEQ: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <rect x="4" y="11.2" width="3.2" height="7.6" rx="1" />
    <rect x="8.6" y="6.8" width="3.2" height="12" rx="1" />
    <rect x="13.2" y="9.4" width="3.2" height="9.4" rx="1" />
    <rect x="17.8" y="7.8" width="3.2" height="11" rx="1" />
  </Base>
);

/** Dynamics — compressed waveform inside a bounded frame. */
export const OctaviusDynamics: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <rect x="3.8" y="6.2" width="16.4" height="11.6" rx="1.6" />
    <path d="M6.2 12 H8.1 L9.2 9.2 L10.6 14.8 L12 10.2 L13.4 13.6 L14.8 9.8 L16 12 H17.8" stroke="white" strokeWidth="1.15" strokeLinecap="round" strokeLinejoin="round" fill="none" />
  </Base>
);

/** Repair — waveform with a small corrective patch/cut. */
export const OctaviusRepair: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <path d="M4 12 H7.2 L8.6 8.6 L10.2 15.4 L11.8 10 L13.4 13.8 L15 9.4 L16.4 12 H20" stroke="currentColor" strokeWidth="1.35" strokeLinecap="round" strokeLinejoin="round" fill="none" />
    <rect x="10.6" y="6.2" width="5.2" height="5.2" rx="1" fill="white" />
    <path d="M12.2 8.2 H14 V10 H12.2 V8.2 Z M14 10 H15.8 V11.8 H14 V10 Z" fill="currentColor" />
  </Base>
);

/** Spatial — central emitter with multidirectional waves. */
export const OctaviusSpatial: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <circle cx="12" cy="12" r="2.9" />
    <path d="M12 4.2 A1 1 0 0 1 13 5.2 A6 6 0 0 1 13 6.6 A1 1 0 0 1 12 7.6 A1 1 0 0 1 11 6.6 A6 6 0 0 1 11 5.2 A1 1 0 0 1 12 4.2 Z M12 16.4 A1 1 0 0 1 13 17.4 A6 6 0 0 1 13 18.8 A1 1 0 0 1 12 19.8 A1 1 0 0 1 11 18.8 A6 6 0 0 1 11 17.4 A1 1 0 0 1 12 16.4 Z M4.2 12 A1 1 0 0 1 5.2 11 A6 6 0 0 1 6.6 11 A1 1 0 0 1 7.6 12 A1 1 0 0 1 6.6 13 A6 6 0 0 1 5.2 13 A1 1 0 0 1 4.2 12 Z M16.4 12 A1 1 0 0 1 17.4 11 A6 6 0 0 1 18.8 11 A1 1 0 0 1 19.8 12 A1 1 0 0 1 18.8 13 A6 6 0 0 1 17.4 13 A1 1 0 0 1 16.4 12 Z" opacity={0.95} />
    <path d="M6.1 6.1 A1 1 0 0 1 7.2 6.1 A4 4 0 0 1 7.2 7.2 A1 1 0 0 1 6.1 7.2 A1 1 0 0 1 6.1 6.1 Z M16.8 16.8 A1 1 0 0 1 17.9 16.8 A4 4 0 0 1 17.9 17.9 A1 1 0 0 1 16.8 17.9 A1 1 0 0 1 16.8 16.8 Z M17.9 6.1 A1 1 0 0 1 17.9 7.2 A4 4 0 0 1 16.8 7.2 A1 1 0 0 1 16.8 6.1 A1 1 0 0 1 17.9 6.1 Z M6.1 16.8 A1 1 0 0 1 7.2 16.8 A4 4 0 0 1 7.2 17.9 A1 1 0 0 1 6.1 17.9 A1 1 0 0 1 6.1 16.8 Z" opacity={0.7} />
  </Base>
);

/** Time & Pitch — circular dial with waveform inside. */
export const OctaviusTimePitch: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <path d="M12 4 A8 8 0 1 0 12 20 A8 8 0 0 0 12 4 Z M12 6 A6 6 0 1 1 12 18 A6 6 0 0 1 12 6 Z" />
    <path d="M7.2 12.2 H9 L9.9 10.2 L11 13.8 L12.2 11 L13.4 12.8 L14.6 10.6 L15.6 12.2 H16.8" stroke="currentColor" strokeWidth="1.05" strokeLinecap="round" strokeLinejoin="round" fill="none" />
    <rect x="11.1" y="6.2" width="1.8" height="3" rx="0.9" />
  </Base>
);

/** Creative — waveform + sparkle. */
export const OctaviusCreative: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <path d="M4 13.2 H6.8 L8 10.6 L9.6 15.4 L11.2 11.2 L12.8 14 L14.2 10.8 L15.4 13.2 H17.2" stroke="currentColor" strokeWidth="1.25" strokeLinecap="round" strokeLinejoin="round" fill="none" />
    <path d="M17.2 4.2 18 6.6 20.4 7.4 18 8.2 17.2 10.6 16.4 8.2 14 7.4 16.4 6.6 17.2 4.2 Z" />
  </Base>
);

/** Analysis — compact histogram / spectrum bars. */
export const OctaviusAnalysis: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <rect x="3.8" y="6.2" width="16.4" height="11.6" rx="1.6" />
    <rect x="6.2" y="11.2" width="2.2" height="4.2" rx="0.6" fill="white" />
    <rect x="9.2" y="9.2" width="2.2" height="6.2" rx="0.6" fill="white" />
    <rect x="12.2" y="7.6" width="2.2" height="7.8" rx="0.6" fill="white" />
    <rect x="15.2" y="10.4" width="2.2" height="5" rx="0.6" fill="white" />
  </Base>
);

// ── Transition family glyphs ──────────────────────────────────────────────

/** Dissolve — two overlapping squares with opacity relationship via negative space. */
export const OctaviusDissolve: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <rect x="4.2" y="4.2" width="9.2" height="9.2" rx="1.4" opacity={0.95} />
    <rect x="10.6" y="10.6" width="9.2" height="9.2" rx="1.4" fill="none" stroke="currentColor" strokeWidth="1.35" />
    <rect x="10.6" y="10.6" width="9.2" height="9.2" rx="1.4" opacity={0.18} />
  </Base>
);

/** Iris — circular aperture opening. */
export const OctaviusIris: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <rect x="4" y="4" width="16" height="16" rx="2.2" />
    <circle cx="12" cy="12" r="4.2" fill="white" />
    <circle cx="12" cy="12" r="1.9" />
  </Base>
);

/** Page Peel — folded corner. */
export const OctaviusPagePeel: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <path d="M6 4 H14.6 L18 7.4 V20 H6 V4 Z" />
    <path d="M14.6 4 V7.4 H18 L14.6 4 Z" fill="white" opacity={0.92} />
    <path d="M14.6 4 V7.4 H18" fill="none" stroke="white" strokeWidth="0.9" strokeLinejoin="round" opacity={0.9} />
  </Base>
);

/** Slide — rectangle with directional displacement arrow built into silhouette. */
export const OctaviusSlide: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <rect x="3.6" y="7.2" width="11.2" height="9.6" rx="1.3" />
    <path d="M14.8 12 H20.2 L18 9.8 L18.9 8.9 L21.8 11.8 L18.9 14.7 L18 13.8 L20.2 11.6 H14.8 V12 Z" />
  </Base>
);

/** Wipe — rectangle being progressively covered from one edge. */
export const OctaviusWipe: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <rect x="4" y="6" width="16" height="12" rx="1.6" fill="none" stroke="currentColor" strokeWidth="1.3" />
    <rect x="4" y="6" width="9.2" height="12" rx="1.6" />
    <rect x="12.2" y="6" width="0.9" height="12" fill="white" opacity={0.92} />
  </Base>
);

/** Zoom — rectangle expanding outward from center. */
export const OctaviusZoom: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <rect x="7.2" y="8.4" width="9.6" height="7.2" rx="1" />
    <path d="M4 5.2 L6.2 5.2 L6.2 7.4 L4 7.4 Z M17.8 5.2 L20 5.2 L20 7.4 L17.8 7.4 Z M4 16.6 L6.2 16.6 L6.2 18.8 L4 18.8 Z M17.8 16.6 L20 16.6 L20 18.8 L17.8 18.8 Z" />
    <path d="M6.2 6.3 L7.6 7.7 M17.8 6.3 L16.4 7.7 M6.2 17.7 L7.6 16.3 M17.8 17.7 L16.4 16.3" stroke="currentColor" strokeWidth="0.95" strokeLinecap="round" opacity={0.95} />
  </Base>
);

/** Immersive — rounded viewport with vignette corners. */
export const OctaviusImmersive: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props}>
    <rect x="3.6" y="5.2" width="16.8" height="13.6" rx="3.2" />
    <rect x="7.2" y="8.4" width="9.6" height="7.2" rx="4" fill="white" opacity={0.92} />
    <circle cx="12" cy="12" r="2.1" />
  </Base>
);

// ── Shared maps (avoid circular imports — keys are plain strings) ─────────

export const EFFECT_CATEGORY_GLYPHS: Record<string, React.FC<OctaviusIconProps>> = {
  adjust: OctaviusAdjust,
  "blur-sharpen": OctaviusBlur,
  "color-correction": OctaviusColor,
  distort: OctaviusDistort,
  "film-impact-essential": OctaviusFilm,
  "film-impact-lights": OctaviusLights,
  "film-impact-motion": OctaviusMotion,
  stylize: OctaviusSparkle,
  time: OctaviusTime,
  transform: OctaviusTransform,
};

export const AUDIO_CATEGORY_GLYPHS: Record<string, React.FC<OctaviusIconProps>> = {
  volume: OctaviusVolume,
  eq: OctaviusEQ,
  dynamics: OctaviusDynamics,
  cleanup: OctaviusRepair,
  spatial: OctaviusSpatial,
  "time-pitch": OctaviusTimePitch,
  creative: OctaviusCreative,
  analysis: OctaviusAnalysis,
};

export const TRANSITION_CATEGORY_GLYPHS: Record<string, React.FC<OctaviusIconProps>> = {
  dissolve: OctaviusDissolve,
  iris: OctaviusIris,
  "page-peel": OctaviusPagePeel,
  slide: OctaviusSlide,
  wipe: OctaviusWipe,
  zoom: OctaviusZoom,
  "immersive-video": OctaviusImmersive,
  // Film Impact transition families reuse the video effect glyphs
  "film-impact-essentials": OctaviusFilm,
  "film-impact-animation": OctaviusMotion,
  "film-impact-distortions": OctaviusDistort,
  "film-impact-smart-tools": OctaviusLights,
  "film-impact-transformers": OctaviusTransform,
};

// ── Premium tab glyphs — thin line SVG style (antique) ───────────────────

/** Effects tab — ultra-thin antique sliders (minimal, no solid splash). */
export const OctaviusTabEffects: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props} fill="none">
    <path d="M4.8 9 H19.2" stroke="currentColor" strokeWidth="0.95" strokeLinecap="round" opacity={0.9} />
    <path d="M4.8 15 H19.2" stroke="currentColor" strokeWidth="0.95" strokeLinecap="round" opacity={0.9} />
    <circle cx="9.2" cy="9" r="1.85" fill="none" stroke="currentColor" strokeWidth="0.95" />
    <circle cx="14.8" cy="15" r="1.85" fill="none" stroke="currentColor" strokeWidth="0.95" />
  </Base>
);

/** Transitions tab — two overlapping frames with a thin exchange arrow. */
export const OctaviusTabTransitions: React.FC<OctaviusIconProps> = (props) => (
  <Base {...props} fill="none">
    <rect x="3.6" y="6.8" width="8.2" height="8.2" rx="1.4" fill="none" stroke="currentColor" strokeWidth="1.15" />
    <rect x="12.2" y="9" width="8.2" height="8.2" rx="1.4" fill="none" stroke="currentColor" strokeWidth="1.15" opacity={0.9} />
    <path d="M11.8 11.2 H12.6" stroke="currentColor" strokeWidth="1.15" strokeLinecap="round" />
    <path d="M11.8 14.8 H12.6" stroke="currentColor" strokeWidth="1.15" strokeLinecap="round" />
    <path d="M10.2 12.9 L12 11.1 L12 12.2 H14.2 L12.4 14 L12.4 12.9 H10.2 Z" fill="none" stroke="currentColor" strokeWidth="1" strokeLinejoin="round" strokeLinecap="round" opacity={0.95} />
  </Base>
);

export const TAB_GLYPHS = {
  effects: OctaviusTabEffects,
  transitions: OctaviusTabTransitions,
  audio: OctaviusVolume,
} as const;
