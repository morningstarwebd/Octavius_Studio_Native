"use client";

import * as React from "react";
import { Glyph, LINE, type OctaviusIconProps } from "./octavius-icon-core";

/* Class B — audio effect pictograms. Same solid family, same optical contract. */

/** Volume — speaker body with two wave fronts. */
export const OctaviusVolume: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path d="M4.6 9.4h2.7l4.1-3.5a.9.9 0 0 1 1.5.7v10.4a.9.9 0 0 1-1.5.7L7.3 14.6H4.6a1 1 0 0 1-1-1v-3.2a1 1 0 0 1 1-1Z" />
    <path d="M15.2 9.1a4.2 4.2 0 0 1 0 5.8" {...LINE} />
    <path d="M17.9 6.6a7.8 7.8 0 0 1 0 10.8" {...LINE} opacity={0.55} />
  </Glyph>
);

/** EQ — four frequency bands inside a measurement frame. */
export const OctaviusEQ: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="3.2" y="4.4" width="17.6" height="15.2" rx="2" fill="none" stroke="currentColor" strokeWidth={1.35} opacity={0.35} />
    <rect x="5.6" y="11" width="2.4" height="6" rx="1.2" />
    <rect x="9.6" y="7.4" width="2.4" height="9.6" rx="1.2" />
    <rect x="13.6" y="9.6" width="2.4" height="7.4" rx="1.2" />
    <rect x="17.6" y="6" width="2.4" height="11" rx="1.2" />
  </Glyph>
);

/** Dynamics — waveform compressed inside a limiter frame. */
export const OctaviusDynamics: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="3.4" y="5" width="17.2" height="14" rx="2.2" fill="none" stroke="currentColor" strokeWidth={1.35} opacity={0.55} />
    <path d="M5.8 14.2h2.2l1.5-3.4 1.8 5.2 2-6.4 1.9 4.4 1.6-2.8h2.6" {...LINE} strokeWidth={1.45} />
  </Glyph>
);

/** Repair — damaged waveform with a verified correction patch. */
export const OctaviusRepair: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path d="M3.6 12h2.6l1.6-4 2 8 2-6.4 1.9 4.2 1.6-3h3" {...LINE} strokeWidth={1.4} />
    <rect x="14.2" y="5.4" width="6" height="6" rx="1.5" fill="none" stroke="currentColor" strokeWidth={1.3} />
    <path d="m15.8 8.4 1.2 1.2 2.2-2.3" {...LINE} strokeWidth={1.4} />
  </Glyph>
);

/** Spatial — emitter with four outward direction vectors. */
export const OctaviusSpatial: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <circle cx="12" cy="12" r="2.8" />
    {[0, 90, 180, 270].map((angle) => (
      <path
        key={angle}
        transform={`rotate(${angle} 12 12)`}
        d="M8.6 7.4 12 4.2l3.4 3.2"
        {...LINE}
        opacity={0.8}
      />
    ))}
    {[45, 135, 225, 315].map((angle) => (
      <circle
        key={angle}
        cx="12"
        cy="5"
        r="0.9"
        transform={`rotate(${angle} 12 12)`}
        opacity={0.4}
      />
    ))}
  </Glyph>
);

/** Time & pitch — dial enclosing a pitch trace. */
export const OctaviusTimePitch: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <circle cx="12" cy="12" r="8.6" fill="none" stroke="currentColor" strokeWidth={1.5} opacity={0.75} />
    <path d="M6.8 12.4h1.7l1-2 1.4 4 1.5-5 1.5 4 1.3-2.4h2.6" {...LINE} strokeWidth={1.3} />
    <path d="M12 3.4v2" {...LINE} strokeWidth={1.4} />
  </Glyph>
);

/** Creative — waveform ending in a generation glint. */
export const OctaviusCreative: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path d="M3.4 13.4h2.6l1.5-3.4 2 7 2-5.6 1.8 3.2 1.4-2h2.4" {...LINE} strokeWidth={1.4} />
    <path d="M18.2 3c.3 1.7.9 2.3 2.6 2.6-1.7.3-2.3.9-2.6 2.6-.3-1.7-.9-2.3-2.6-2.6 1.7-.3 2.3-.9 2.6-2.6Z" />
  </Glyph>
);

/** Analysis — measured bands with an swept response curve (distinct from the EQ fader metaphor). */
export const OctaviusAnalysis: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="3.2" y="4.6" width="17.6" height="14.8" rx="2" fill="none" stroke="currentColor" strokeWidth={1.35} opacity={0.55} />
    <rect x="5.8" y="13.2" width="2" height="3.8" rx="0.7" opacity={0.45} />
    <rect x="9.2" y="10.2" width="2" height="6.8" rx="0.7" opacity={0.45} />
    <rect x="12.6" y="8.4" width="2" height="8.6" rx="0.7" opacity={0.45} />
    <rect x="16" y="11.6" width="2" height="5.4" rx="0.7" opacity={0.45} />
    <path d="M5.2 14.6c2.2-4.8 3.3-6.6 4.7-6.6 1.8 0 2.2 5.6 4.2 5.6 1.7 0 2.4-4.2 4.7-4.2" {...LINE} strokeWidth={1.6} />
  </Glyph>
);
