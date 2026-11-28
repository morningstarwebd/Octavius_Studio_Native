"use client";

import * as React from "react";
import { CUT, Glyph, LINE, type OctaviusIconProps } from "./octavius-icon-core";

/* Class B — creative / video effect pictograms. Solid family, 3..21 optical inset. */

/** Stylize — curved four-point sparkle with a satellite glint. */
export const OctaviusSparkle: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path d="M12 2.4c.68 4.52 2.08 5.92 6.6 6.6-4.52.68-5.92 2.08-6.6 6.6-.68-4.52-2.08-5.92-6.6-6.6 4.52-.68 5.92-2.08 6.6-6.6Z" />
    <path d="M18.5 3.3c.3 1.8.98 2.48 2.78 2.78-1.8.3-2.48.98-2.78 2.78-.3-1.8-.98-2.48-2.78-2.78 1.8-.3 2.48-.98 2.78-2.78Z" opacity={0.55} />
  </Glyph>
);

/** Film / media — sprocketed frame with a play cut-out. */
export const OctaviusFilm: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path {...CUT} d="M6.3 3.6h11.4a2.7 2.7 0 0 1 2.7 2.7v11.4a2.7 2.7 0 0 1-2.7 2.7H6.3a2.7 2.7 0 0 1-2.7-2.7V6.3a2.7 2.7 0 0 1 2.7-2.7Zm.6 3a1 1 0 0 0-1 1v1.1a1 1 0 0 0 1 1h.9a1 1 0 0 0 1-1V7.6a1 1 0 0 0-1-1H6.9Zm9.6 0a1 1 0 0 0-1 1v1.1a1 1 0 0 0 1 1h.9a1 1 0 0 0 1-1V7.6a1 1 0 0 0-1-1h-.9ZM6.9 13.2a1 1 0 0 0-1 1v1.1a1 1 0 0 0 1 1h.9a1 1 0 0 0 1-1v-1.1a1 1 0 0 0-1-1H6.9Zm9.6 0a1 1 0 0 0-1 1v1.1a1 1 0 0 0 1 1h.9a1 1 0 0 0 1-1v-1.1a1 1 0 0 0-1-1h-.9ZM10.3 9.4v5.2L14.6 12l-4.3-2.6Z" />
  </Glyph>
);

/** Adjust — three precision faders with contrasting cap positions. */
export const OctaviusAdjust: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="5.2" y="4.8" width="1.6" height="14.4" rx="0.8" opacity={0.3} />
    <rect x="11.2" y="4.8" width="1.6" height="14.4" rx="0.8" opacity={0.3} />
    <rect x="17.2" y="4.8" width="1.6" height="14.4" rx="0.8" opacity={0.3} />
    <rect x="3.6" y="8.2" width="4.8" height="3.4" rx="1.3" />
    <rect x="9.6" y="12.6" width="4.8" height="3.4" rx="1.3" />
    <rect x="15.6" y="6" width="4.8" height="3.4" rx="1.3" />
  </Glyph>
);

/** Blur & sharpen — concentric focus rings with a solid core. */
export const OctaviusBlur: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <circle cx="12" cy="12" r="9.3" opacity={0.24} />
    <path {...CUT} d="M12 4.9a7.1 7.1 0 1 0 0 14.2 7.1 7.1 0 0 0 0-14.2Zm0 2.1a5 5 0 1 1 0 10 5 5 0 0 1 0-10Z" />
    <circle cx="12" cy="12" r="2.7" />
  </Glyph>
);

/** Color correction — three overlapping channel rings with a shared node. */
export const OctaviusColor: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <circle cx="9" cy="9.4" r="4.5" fill="none" stroke="currentColor" strokeWidth={1.6} />
    <circle cx="15" cy="9.4" r="4.5" fill="none" stroke="currentColor" strokeWidth={1.6} opacity={0.7} />
    <circle cx="12" cy="15" r="4.5" fill="none" stroke="currentColor" strokeWidth={1.6} opacity={0.5} />
    <circle cx="12" cy="11.8" r="1.45" />
  </Glyph>
);

/** Distort — a frame pinched by opposing lens forces. */
export const OctaviusDistort: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path {...CUT} d="M5.4 3.8h13.2a1.6 1.6 0 0 1 1.6 1.6v13.2a1.6 1.6 0 0 1-1.6 1.6H5.4a1.6 1.6 0 0 1-1.6-1.6V5.4a1.6 1.6 0 0 1 1.6-1.6Zm1 2v12.4c3.1-1.8 6.9-1.8 10 0V5.8c-3.1 1.8-6.9 1.8-10 0Z" />
  </Glyph>
);

/** Lights & glows — emitter with radial light arms. */
export const OctaviusLights: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <circle cx="12" cy="12" r="3.3" />
    {[0, 45, 90, 135, 180, 225, 270, 315].map((angle, i) => (
      <rect
        key={angle}
        x="11.15"
        y="2.6"
        width="1.7"
        height="4.8"
        rx="0.85"
        transform={`rotate(${angle} 12 12)`}
        opacity={i % 2 === 0 ? 0.85 : 0.5}
      />
    ))}
  </Glyph>
);

/** Motion — three displaced solid frames reading as a movement trail. */
export const OctaviusMotion: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="3.1" y="4.6" width="8.4" height="6.2" rx="1.5" opacity={0.32} />
    <rect x="7.8" y="8.9" width="8.4" height="6.2" rx="1.5" opacity={0.62} />
    <rect x="12.5" y="13.2" width="8.4" height="6.2" rx="1.5" />
  </Glyph>
);

/** Time — precision clock with sweep hand. */
export const OctaviusTime: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props} solid={false}>
    <circle cx="12" cy="12" r="8.6" strokeWidth={1.6} opacity={0.85} />
    <path d="M12 6.6V12l3.9 2.3" strokeWidth={1.7} />
    <circle cx="12" cy="12" r="1.3" fill="currentColor" stroke="none" />
  </Glyph>
);

/** Transform — bounding box with four anchored corner handles. */
export const OctaviusTransform: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="5.6" y="5.6" width="12.8" height="12.8" rx="1.5" fill="none" stroke="currentColor" strokeWidth={1.5} opacity={0.75} />
    <rect x="4.2" y="4.2" width="2.5" height="2.5" rx="0.65" />
    <rect x="17.3" y="4.2" width="2.5" height="2.5" rx="0.65" />
    <rect x="4.2" y="17.3" width="2.5" height="2.5" rx="0.65" />
    <rect x="17.3" y="17.3" width="2.5" height="2.5" rx="0.65" />
  </Glyph>
);

/** Channel — three routed signal lanes with tap nodes. */
export const OctaviusChannel: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path d="M4 7h9.4M4 12h15M4 17h7" {...LINE} opacity={0.55} />
    <circle cx="16.2" cy="7" r="2" />
    <circle cx="9.6" cy="12" r="2" />
    <circle cx="14.6" cy="17" r="2" opacity={0.55} />
  </Glyph>
);

/** Perspective — framed plane converging to a vanishing point. */
export const OctaviusPerspective: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path d="M6.4 5.2h11.2l2.8 13.6H3.6L6.4 5.2Z" fill="none" stroke="currentColor" strokeWidth={1.5} strokeLinejoin="round" />
    <path d="M12 5.2v13.6" {...LINE} opacity={0.55} />
    <circle cx="12" cy="12" r="1.8" />
  </Glyph>
);

/** Generate — grid of creation cells with a highlighted origin. */
export const OctaviusGenerate: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="3.6" y="3.6" width="6.2" height="6.2" rx="1.4" opacity={0.35} />
    <rect x="14.2" y="3.6" width="6.2" height="6.2" rx="1.4" opacity={0.55} />
    <rect x="3.6" y="14.2" width="6.2" height="6.2" rx="1.4" opacity={0.55} />
    <rect x="14.2" y="14.2" width="6.2" height="6.2" rx="1.4" />
    <path d="M12 9.4v5.2M9.4 12h5.2" {...LINE} strokeWidth={1.2} />
  </Glyph>
);

/** Keying — a physical key: ring bow, shaft and two cut teeth. */
export const OctaviusKeying: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path {...CUT} d="M7.6 5.8a4.2 4.2 0 1 0 0 8.4 4.2 4.2 0 0 0 0-8.4Zm0 2.1a2.1 2.1 0 1 1 0 4.2 2.1 2.1 0 0 1 0-4.2Z" />
    <path d="M10.6 9.2h9.2v2.2h-2.1v2.1h-2.2v-2.1h-4.9V9.2Z" />
  </Glyph>
);

/** Noise & grain — structured grain field with one dense cluster. */
export const OctaviusGrain: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    {[
      [5, 6], [9, 5], [13, 6], [17, 5], [6, 10], [11, 10], [15, 10],
      [5, 14], [9, 14], [14, 14], [18, 14], [7, 18], [12, 18], [17, 18],
    ].map(([cx, cy], i) => (
      <circle key={`${cx}-${cy}`} cx={cx} cy={cy} r={i % 3 === 0 ? 1.25 : 0.85} opacity={i % 4 === 0 ? 0.9 : 0.45} />
    ))}
  </Glyph>
);

/** Image control — frame with a half-tone exposure sweep. */
export const OctaviusImageControl: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="3.4" y="4.4" width="17.2" height="15.2" rx="2.4" fill="none" stroke="currentColor" strokeWidth={1.5} opacity={0.7} />
    <path d="M12 8a4 4 0 0 1 0 8V8Z" />
    <path d="M12 8a4 4 0 0 0 0 8V8Z" opacity={0.35} />
  </Glyph>
);

/** Utility — configurable dot matrix with one active node. */
export const OctaviusUtility: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    {[6, 12, 18].flatMap((cy) =>
      [6, 12, 18].map((cx) => (
        <circle
          key={`${cx}-${cy}`}
          cx={cx}
          cy={cy}
          r={cx === 12 && cy === 12 ? 2.1 : 1.15}
          opacity={cx === 12 && cy === 12 ? 1 : 0.4}
        />
      ))
    )}
  </Glyph>
);

/** Effects tab — twin line faders with hollow knobs. */
export const OctaviusTabEffects: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props} solid={false}>
    <path d="M4.2 8.6h15.6M4.2 15.4h15.6" strokeWidth={1.35} opacity={0.55} />
    <circle cx="9.2" cy="8.6" r="2.15" strokeWidth={1.45} />
    <circle cx="15" cy="15.4" r="2.15" strokeWidth={1.45} />
    <circle cx="9.2" cy="8.6" r="0.75" fill="currentColor" stroke="none" />
    <circle cx="15" cy="15.4" r="0.75" fill="currentColor" stroke="none" />
  </Glyph>
);
