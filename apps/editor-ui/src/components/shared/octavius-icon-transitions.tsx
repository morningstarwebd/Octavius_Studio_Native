"use client";

import * as React from "react";
import { CUT, Glyph, LINE, type OctaviusIconProps } from "./octavius-icon-core";

/* Class B — transition pictograms. Each glyph depicts the actual transition geometry. */

/** Dissolve — one frame handing over to another through overlap. */
export const OctaviusDissolve: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="10" y="10" width="10.4" height="10.4" rx="1.8" opacity={0.22} />
    <rect x="3.6" y="3.6" width="10.4" height="10.4" rx="1.8" />
    <rect x="10" y="10" width="10.4" height="10.4" rx="1.8" fill="none" stroke="currentColor" strokeWidth={1.5} />
  </Glyph>
);

/** Iris — frame with a circular opening cut through it. */
export const OctaviusIris: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path {...CUT} d="M6 3.4h12a2.6 2.6 0 0 1 2.6 2.6v12a2.6 2.6 0 0 1-2.6 2.6H6a2.6 2.6 0 0 1-2.6-2.6V6A2.6 2.6 0 0 1 6 3.4Zm6 4.2a4.4 4.4 0 1 0 0 8.8 4.4 4.4 0 0 0 0-8.8Z" />
    <circle cx="12" cy="12" r="2.1" />
  </Glyph>
);

/** Page peel — sheet with a folded corner and a text baseline. */
export const OctaviusPagePeel: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path {...CUT} d="M6 3.8h8v5h5v11.4H6a2.2 2.2 0 0 1-2.2-2.2V6A2.2 2.2 0 0 1 6 3.8Zm8 1.5v2.1h2.1L14 5.3Z" />
    <path d="M14 5.3v2.1h2.1" fill="none" stroke="currentColor" strokeWidth={0.9} opacity={0.6} />
    <path d="M6.4 14h6.2M6.4 17h4" {...LINE} strokeWidth={1.25} opacity={0.55} />
  </Glyph>
);

/** Slide — frame displaced along a directional vector. */
export const OctaviusSlide: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="3.2" y="6.6" width="11.6" height="10.8" rx="1.8" />
    <path d="M15.2 12h5.6m-2.6-2.6L20.8 12l-2.6 2.6" {...LINE} strokeWidth={1.6} />
  </Glyph>
);

/** Wipe — surface progressively covered from one edge. */
export const OctaviusWipe: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="3.4" y="5.4" width="17.2" height="13.2" rx="2" fill="none" stroke="currentColor" strokeWidth={1.4} opacity={0.65} />
    <path d="M5.4 5.4h6.6v13.2H5.4a2 2 0 0 1-2-2V7.4a2 2 0 0 1 2-2Z" />
    <path d="M12 5.4v13.2" fill="none" stroke="currentColor" strokeWidth={1.15} />
  </Glyph>
);

/** Zoom — frame expanding out of four corner anchors. */
export const OctaviusZoom: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path d="M3.6 8V5.6a2 2 0 0 1 2-2H8M16 3.6h2.4a2 2 0 0 1 2 2V8M20.4 16v2.4a2 2 0 0 1-2 2H16M8 20.4H5.6a2 2 0 0 1-2-2V16" {...LINE} opacity={0.7} />
    <rect x="7.2" y="7.2" width="9.6" height="9.6" rx="1.3" />
  </Glyph>
);

/** Immersive video — viewport with a nested focal field. */
export const OctaviusImmersive: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <rect x="3.2" y="4.8" width="17.6" height="14.4" rx="3.4" />
    <rect x="7.4" y="8.6" width="9.2" height="6.8" rx="3.4" fill="none" stroke="currentColor" strokeWidth={1.3} opacity={0.55} />
    <circle cx="12" cy="12" r="1.7" />
  </Glyph>
);

/** Compositing — two layers with a defined intersection. Premium replacement for a generic "blend" glyph. */
export const OctaviusCompose: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props}>
    <path {...CUT} d="M7.2 3.8h9a3.4 3.4 0 0 1 3.4 3.4v9a3.4 3.4 0 0 1-3.4 3.4H7.2A3.4 3.4 0 0 1 3.8 16.2v-9A3.4 3.4 0 0 1 7.2 3.8Zm2 4.2a3.8 3.8 0 1 0 0 7.6 3.8 3.8 0 0 0 0-7.6Z" opacity={0.9} />
    <circle cx="14.6" cy="14.6" r="3.8" fill="none" stroke="currentColor" strokeWidth={1.5} />
    <circle cx="14.6" cy="14.6" r="1.1" />
  </Glyph>
);

/** Transitions tab — two frames exchanging across a seam. */
export const OctaviusTabTransitions: React.FC<OctaviusIconProps> = (props) => (
  <Glyph {...props} solid={false}>
    <rect x="3.2" y="5.6" width="9" height="9" rx="1.6" strokeWidth={1.4} />
    <rect x="11.8" y="9.4" width="9" height="9" rx="1.6" strokeWidth={1.4} opacity={0.65} />
    <path d="M9.6 12.6 11.4 10.8m0 3.8L9.6 12.6" strokeWidth={1.35} />
  </Glyph>
);
