"use client";

import * as React from "react";
import { dot, makePremiumIcon } from "./premium-chrome-core";

/**
 * Premium replacements for the generic / emoji-feeling chrome glyphs.
 * The names below are re-exported under their Lucide names by premium-lucide.tsx.
 */

/** Non-emoji, curved four-point sparkle used for AI / stylize surfaces. */
export const PremiumSparkles = makePremiumIcon(
  "PremiumSparkles",
  <>
    <path d="M12 2.4c.68 4.52 2.08 5.92 6.6 6.6-4.52.68-5.92 2.08-6.6 6.6-.68-4.52-2.08-5.92-6.6-6.6 4.52-.68 5.92-2.08 6.6-6.6Z" />
    <path d="M18.5 3.3c.3 1.8.98 2.48 2.78 2.78-1.8.3-2.48.98-2.78 2.78-.3-1.8-.98-2.48-2.78-2.78 1.8-.3 2.48-.98 2.78-2.78Z" opacity={0.55} />
  </>,
  "solid"
);

/** Precision intelligence: a generation glint coupled to a measurement reticle. */
export const PremiumWand = makePremiumIcon(
  "PremiumWand",
  <>
    <path d="M10.8 3.2c.38 2.44 1.16 3.22 3.6 3.6-2.44.38-3.22 1.16-3.6 3.6-.38-2.44-1.16-3.22-3.6-3.6 2.44-.38 3.22-1.16 3.6-3.6Z" fill="currentColor" stroke="none" />
    <circle cx="16.4" cy="16.4" r="3.6" />
    <path d="M16.4 12.4v1.1M16.4 19.3v1.1M12.4 16.4h1.1M19.3 16.4h1.1" />
  </>
);

export const PremiumZap = makePremiumIcon(
  "PremiumZap",
  <path d="M13.4 2.4 4.8 13.6h6.3l-1 8 8.9-11.6h-6.4l.8-7.6Z" />,
  "solid"
);

export const PremiumStar = makePremiumIcon(
  "PremiumStar",
  <path d="M12 3.4 14.65 9l6.05.85-4.4 4.35 1.05 6.1L12 17.35 6.65 20.3l1.05-6.1-4.4-4.35L9.35 9 12 3.4Z" />
);

/** Signal trace — replaces the health-monitor Activity metaphor in audio panels. */
export const PremiumActivity = makePremiumIcon(
  "PremiumActivity",
  <path d="M3 12.6h3.4l2-5.2 2.6 8.4 2.3-9.2 2.1 6.2 1.7-3h3.9" />
);

export const PremiumAlertCircle = makePremiumIcon(
  "PremiumAlertCircle",
  <>
    <circle cx="12" cy="12" r="8.6" />
    <path d="M12 7.6v5.2" />
    {dot(12, 16.3, 0.95)}
  </>
);

export const PremiumAlertTriangle = makePremiumIcon(
  "PremiumAlertTriangle",
  <>
    <path d="M12 3.8 21 19.4H3L12 3.8Z" />
    <path d="M12 9.2v4.6" />
    {dot(12, 16.7, 0.95)}
  </>
);

export const PremiumPackage = makePremiumIcon(
  "PremiumPackage",
  <>
    <path d="m12 3 8.2 4.4v9.2L12 21l-8.2-4.4V7.4L12 3Z" />
    <path d="M3.8 7.4 12 11.8l8.2-4.4M12 11.8V21" />
  </>
);

export const PremiumMessageSquare = makePremiumIcon(
  "PremiumMessageSquare",
  <>
    <path d="M5.4 4.8h13.2a1.8 1.8 0 0 1 1.8 1.8v8.2a1.8 1.8 0 0 1-1.8 1.8h-8.5L5.4 20v-3.4H5.4a1.8 1.8 0 0 1-1.8-1.8V6.6a1.8 1.8 0 0 1 1.8-1.8Z" />
    <path d="M7.8 10h8.4M7.8 13.2h5.6" />
  </>
);

export const PremiumMessagesSquare = makePremiumIcon(
  "PremiumMessagesSquare",
  <>
    <path d="M3.6 5.2h11a1.6 1.6 0 0 1 1.6 1.6v7.6a1.6 1.6 0 0 1-1.6 1.6H8.4L4.8 19v-2.6a1.6 1.6 0 0 1-1.2-1.6V6.8a1.6 1.6 0 0 1 0-1.6Z" />
    <path d="M18.4 8.6h2a1.6 1.6 0 0 1 1.6 1.6v7.6a1.6 1.6 0 0 1-1.6 1.6H19V21l-3-2.4" />
  </>
);

export const PremiumHome = makePremiumIcon(
  "PremiumHome",
  <>
    <path d="m3.6 11 8.4-7 8.4 7" />
    <path d="M5.8 9.6v9.2a1.6 1.6 0 0 0 1.6 1.6h9.2a1.6 1.6 0 0 0 1.6-1.6V9.6" />
    <path d="M9.8 20.4v-5.6h4.4v5.6" />
  </>
);

export const PremiumUser = makePremiumIcon(
  "PremiumUser",
  <>
    <circle cx="12" cy="8.4" r="3.6" />
    <path d="M5 20.4c.6-3.7 3.3-5.6 7-5.6s6.4 1.9 7 5.6" />
  </>
);

export const PremiumCreditCard = makePremiumIcon(
  "PremiumCreditCard",
  <>
    <rect x="3" y="5.4" width="18" height="13.2" rx="2.2" />
    <path d="M3 9.8h18M6.6 15h4" />
  </>
);

export const PremiumBookOpen = makePremiumIcon(
  "PremiumBookOpen",
  <>
    <path d="M12 6.4c-2.2-1.5-4.7-2-8-1.6v13c3.3-.4 5.8.1 8 1.6 2.2-1.5 4.7-2 8-1.6v-13c-3.3-.4-5.8.1-8 1.6Z" />
    <path d="M12 6.4v13" />
  </>
);

export const PremiumPuzzle = makePremiumIcon(
  "PremiumPuzzle",
  <path d="M9.4 4.4h5.2v1.9a2.2 2.2 0 1 0 4.4 0V4.4h1.1a1.6 1.6 0 0 1 1.6 1.6v4.9h-1.9a2.2 2.2 0 1 0 0 4.4h1.9v4.9a1.6 1.6 0 0 1-1.6 1.6h-4.9v-1.9a2.2 2.2 0 1 0-4.4 0v1.9H5.7a1.6 1.6 0 0 1-1.6-1.6v-4.9h1.9a2.2 2.2 0 1 0 0-4.4H4.1V6a1.6 1.6 0 0 1 1.6-1.6h3.7Z" />
);

export const PremiumMoon = makePremiumIcon(
  "PremiumMoon",
  <path d="M20 14.6A8.4 8.4 0 0 1 9.4 4a8.4 8.4 0 1 0 10.6 10.6Z" />
);

export const PremiumSun = makePremiumIcon(
  "PremiumSun",
  <>
    <circle cx="12" cy="12" r="4.2" />
    <path d="M12 2.8v2.4M12 18.8v2.4M2.8 12h2.4M18.8 12h2.4M5.5 5.5l1.7 1.7M16.8 16.8l1.7 1.7M18.5 5.5l-1.7 1.7M7.2 16.8l-1.7 1.7" />
  </>
);

export const PremiumDiamond = makePremiumIcon(
  "PremiumDiamond",
  <path d="m12 3.2 8 8.8-8 8.8-8-8.8 8-8.8Z" />
);

export const PremiumSearch = makePremiumIcon(
  "PremiumSearch",
  <>
    <circle cx="10.6" cy="10.6" r="6.4" />
    <path d="m15.2 15.2 5 5" />
  </>
);

export const PremiumSettings = makePremiumIcon(
  "PremiumSettings",
  <>
    <circle cx="12" cy="12" r="6.3" />
    <circle cx="12" cy="12" r="2.5" />
    <path d="M12 2.9v2M12 19.1v2M2.9 12h2M19.1 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M18.4 5.6 17 7M7 17l-1.4 1.4" />
  </>
);

export const PremiumMoreVertical = makePremiumIcon(
  "PremiumMoreVertical",
  <>{dot(12, 5.2)}{dot(12, 12)}{dot(12, 18.8)}</>
);

export const PremiumMoreHorizontal = makePremiumIcon(
  "PremiumMoreHorizontal",
  <>{dot(5.2, 12)}{dot(12, 12)}{dot(18.8, 12)}</>
);

export const PremiumHelpCircle = makePremiumIcon(
  "PremiumHelpCircle",
  <>
    <circle cx="12" cy="12" r="8.6" />
    <path d="M9.6 9.4a2.5 2.5 0 1 1 3.7 2.2c-.8.45-1.3 1-1.3 2" />
    {dot(12, 16.8, 0.95)}
  </>
);

export const PremiumLaptop = makePremiumIcon(
  "PremiumLaptop",
  <>
    <rect x="4.6" y="5" width="14.8" height="10.4" rx="1.6" />
    <path d="M2.8 18.2h18.4" />
  </>
);

export const PremiumCamera = makePremiumIcon(
  "PremiumCamera",
  <>
    <path d="M8.6 6.4 10 4.2h4l1.4 2.2" />
    <rect x="3" y="6.4" width="18" height="12.6" rx="2.4" />
    <circle cx="12" cy="12.8" r="3.4" />
  </>
);

export const PremiumBellRing = makePremiumIcon(
  "PremiumBellRing",
  <>
    <path d="M6 16.4h12l-1.6-2.2v-4.4a4.4 4.4 0 0 0-8.8 0v4.4L6 16.4Z" />
    <path d="M10.2 19a2 2 0 0 0 3.6 0" />
  </>
);

/** Two-layer compositing glyph — replaces the ambiguous overlapping-circle Blend. */
export const PremiumBlend = makePremiumIcon(
  "PremiumBlend",
  <>
    <rect x="4" y="4" width="10" height="10" rx="2" />
    <rect x="10" y="10" width="10" height="10" rx="2" />
    <circle cx="14" cy="14" r="1.4" />
  </>
);
