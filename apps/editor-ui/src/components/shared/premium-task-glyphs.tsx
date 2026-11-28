"use client";

import * as React from "react";
import { makePremiumIcon } from "./premium-chrome-core";

/**
 * Task-specific intent glyphs.
 *
 * Sparkles / wands / bolts must NOT be the default stand-in for every AI action.
 * Each glyph below depicts the operation it triggers, at 12–16px.
 */

/** AI object selection: a subject silhouette inside a four-corner selection bracket. */
export const ObjectSelectionIcon = makePremiumIcon(
  "ObjectSelectionIcon",
  <>
    <path d="M4 8.2V5.6A1.6 1.6 0 0 1 5.6 4h2.6M15.8 4h2.6A1.6 1.6 0 0 1 20 5.6v2.6M20 15.8v2.6a1.6 1.6 0 0 1-1.6 1.6h-2.6M8.2 20H5.6A1.6 1.6 0 0 1 4 18.4v-2.6" />
    <circle cx="12" cy="9.6" r="2.1" />
    <path d="M8.2 16.4c.7-2.2 2.1-3.2 3.8-3.2s3.1 1 3.8 3.2" />
  </>
);

/** Intelligent mask: a segmentation mesh with an active analysis node. */
export const IntelligentMaskIcon = makePremiumIcon(
  "IntelligentMaskIcon",
  <>
    <path d="M12 3.4 18.4 7v8L12 18.6 5.6 15V7L12 3.4Z" />
    <path d="M12 3.4v15.2M5.6 7l6.4 3.6L18.4 7" opacity={0.5} />
    <circle cx="12" cy="10.6" r="2.1" />
  </>
);

/** Smooth spline: a bezier curve with its control handle, not a magic sparkle. */
export const SmoothCurveIcon = makePremiumIcon(
  "SmoothCurveIcon",
  <>
    <path d="M3.6 17.4c4.2-8.8 7.4-9.4 9.4-5.6 2 3.8 4.8 2.8 7.4-4.6" />
    <path d="M9.4 15.2 11.6 9" opacity={0.55} />
    <circle cx="13" cy="11.8" r="1.7" />
  </>
);

/** Auto colour engine: a three-channel colour dial with an active centre. */
export const AutoColorIcon = makePremiumIcon(
  "AutoColorIcon",
  <>
    <circle cx="12" cy="12" r="8.4" />
    <path d="M12 3.6v3.2M12 17.2v3.2M4.7 7.8l2.8 1.6M16.5 14.6l2.8 1.6M4.7 16.2l2.8-1.6M16.5 9.4l2.8-1.6" opacity={0.7} />
    <circle cx="12" cy="12" r="2.3" />
  </>
);

/** Motion section: two displaced frames joined by a movement vector. */
export const MotionSectionIcon = makePremiumIcon(
  "MotionSectionIcon",
  <>
    <rect x="3.4" y="5.4" width="8" height="8" rx="1.4" />
    <rect x="12.6" y="10.6" width="8" height="8" rx="1.4" />
    <path d="M7.4 9.4h3.2l2-2M10.6 7.4 8.8 7.4M10.6 7.4v1.8" opacity={0.7} />
  </>
);

/** Auto keyframe: a keyframe diamond with an automatic-solve arc. */
export const AutoKeyframeIcon = makePremiumIcon(
  "AutoKeyframeIcon",
  <>
    <path d="m12 3.6 8 8.4-8 8.4-8-8.4 8-8.4Z" />
    <circle cx="12" cy="12" r="2.1" />
    <path d="M12 7.4a4.6 4.6 0 0 1 4.6 4.6" opacity={0.65} />
  </>
);

/** Effect channel: a signal trace passing through a processing node. */
export const ProcessedEffectIcon = makePremiumIcon(
  "ProcessedEffectIcon",
  <>
    <path d="M3 12h3.4l2-4.2 2.8 8.4 2.2-6.2 1.8 3.4H21" />
    <circle cx="17.6" cy="13.4" r="2.1" />
  </>
);

/** Bypass: signal routed around an inactive effect block — not a power/bolt metaphor. */
export const BypassIcon = makePremiumIcon(
  "BypassIcon",
  <>
    <path d="M3.4 12h3.2M17.4 12h3.2" />
    <rect x="6.6" y="9" width="10.8" height="6" rx="1.4" opacity={0.4} />
    <path d="M6.8 12a5.2 5.2 0 0 1 10.4 0" />
    <path d="m14.8 10.2 2.4 1.8-2.4 1.8" />
  </>
);

/** Generative action: a creation node emitting structured cells (not a wand). */
export const GenerativeActionIcon = makePremiumIcon(
  "GenerativeActionIcon",
  <>
    <rect x="3.4" y="3.4" width="7" height="7" rx="1.5" opacity={0.45} />
    <rect x="13.6" y="3.4" width="7" height="7" rx="1.5" opacity={0.7} />
    <rect x="3.4" y="13.6" width="7" height="7" rx="1.5" opacity={0.7} />
    <rect x="13.6" y="13.6" width="7" height="7" rx="1.5" />
  </>
);
