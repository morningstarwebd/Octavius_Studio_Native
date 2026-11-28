"use client";

import * as React from "react";
import { CUT, Glyph, LINE, type OctaviusIconProps } from "./octavius-icon-core";

/**
 * Class C — technical visualizations.
 *
 * These are NOT decorative stand-ins. Each glyph draws the same primitive the
 * real scope draws (trace, graticule, channel columns, distribution), so the
 * header glyph and the canvas below it speak one visual language.
 */

/** Waveform monitor — trace crossing a graticule. */
export const OctaviusWaveformScope: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="3" y="5" width="18" height="14" rx="2" fill="none" stroke="currentColor" strokeWidth={1.3} opacity={0.55} />
    <path d="M8.2 5v14M12 5v14M15.8 5v14" {...LINE} strokeWidth={0.9} opacity={0.25} />
    <path d="M4.4 15.6h2.4l1.6-5.2 2 7.2 2.2-9 2 6.4 1.7-3.2h3.3" {...LINE} strokeWidth={1.35} />
  </Glyph>
);

/** Vectorscope — circular graticule with a target vector. */
export const OctaviusVectorscope: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <circle cx="12" cy="12" r="8.8" fill="none" stroke="currentColor" strokeWidth={1.3} opacity={0.7} />
    <circle cx="12" cy="12" r="4.4" fill="none" stroke="currentColor" strokeWidth={1.1} opacity={0.35} />
    <path d="M12 3.2v17.6M3.2 12h17.6" {...LINE} strokeWidth={1} opacity={0.35} />
    <path d="M12 12 17.2 6.8" {...LINE} strokeWidth={1.8} />
    <circle cx="17.2" cy="6.8" r="1.3" />
  </Glyph>
);

/** RGB parade — three aligned channel columns. */
export const OctaviusParadeScope: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="3" y="5" width="18" height="14" rx="2" fill="none" stroke="currentColor" strokeWidth={1.3} opacity={0.55} />
    <path d="M5.2 16.4V9.2M7.2 16.4V7.4" {...LINE} strokeWidth={1.5} opacity={0.85} />
    <path d="M10.6 16.4V8M12.6 16.4v-5" {...LINE} strokeWidth={1.5} opacity={0.6} />
    <path d="M16 16.4V7M18 16.4v-6" {...LINE} strokeWidth={1.5} opacity={0.4} />
  </Glyph>
);

/** Histogram — luminance distribution across a frame. */
export const OctaviusHistogramScope: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="3" y="5" width="18" height="14" rx="2" fill="none" stroke="currentColor" strokeWidth={1.3} opacity={0.55} />
    <rect x="5" y="11" width="2" height="5.2" rx="0.7" opacity={0.4} />
    <rect x="8" y="8.6" width="2" height="7.6" rx="0.7" opacity={0.7} />
    <rect x="11" y="6.4" width="2" height="9.8" rx="0.7" />
    <rect x="14" y="9.4" width="2" height="6.8" rx="0.7" opacity={0.7} />
    <rect x="17" y="12" width="2" height="4.2" rx="0.7" opacity={0.4} />
  </Glyph>
);

/** Spectrum analyser — frequency bands with one active peak. */
export const OctaviusSpectrum: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path d="M3.4 18.6h17.2" {...LINE} strokeWidth={1.2} opacity={0.45} />
    {[
      [5, 13.4], [8, 10.6], [11, 15], [14, 6.4], [17, 11.8], [20, 14],
    ].map(([cx, top]) => (
      <rect key={cx} x={cx - 0.9} y={top} width="1.8" height={18.6 - top} rx="0.9" opacity={cx === 14 ? 1 : 0.55} />
    ))}
  </Glyph>
);

/** Snapshot — frame capture with an aperture core. Premium replacement for a camera glyph in the scope rail. */
export const OctaviusSnapshot: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path d="M8.6 6.4 10 4.2h4l1.4 2.2" {...LINE} strokeWidth={1.45} />
    <rect x="3" y="6.4" width="18" height="12.6" rx="2.4" fill="none" stroke="currentColor" strokeWidth={1.5} />
    <circle cx="12" cy="12.8" r="3.4" fill="none" stroke="currentColor" strokeWidth={1.5} />
    <circle cx="12" cy="12.8" r="1.2" />
  </Glyph>
);

/** Scope alert — signal trace terminating in an alarm node. Premium replacement for a notification bell in the scope rail. */
export const OctaviusScopeAlert: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path d="M3.2 13h3.2l1.8-4.4 2.4 7.6 2.2-6.8 1.8 3.6h2.4" {...LINE} strokeWidth={1.4} />
    <circle cx="19" cy="6.4" r="2.25" fill="none" stroke="currentColor" strokeWidth={1.35} />
    <path d="M19 5.3v1.35M19 8.05h.01" {...LINE} strokeWidth={1.35} />
  </Glyph>
);

/** Layer stack — ordered effect layers, used by the composition/stack rails. */
export const OctaviusLayerStack: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path {...CUT} d="M12 2.8 21 7.2 12 11.6 3 7.2 12 2.8Zm-8.4 7.2L12 14l8.4-4v4.4L12 18.4 3.6 14.4V10Z" />
    <path d="M3.6 16.6 12 20.8l8.4-4.2" fill="none" stroke="currentColor" strokeWidth={1.3} opacity={0.55} />
  </Glyph>
);
