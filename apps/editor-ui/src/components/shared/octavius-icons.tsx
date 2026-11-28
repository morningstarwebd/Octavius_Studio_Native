"use client";

/**
 * octavius-icons.tsx — Octavius Icon System v2 (public facade).
 *
 * The implementation is split into focused modules that share one geometry
 * foundation (octavius-icon-core.tsx). This file preserves the original
 * import path and every previously exported symbol, so no consumer breaks.
 *
 *   core       → geometry contract, size tokens, <Glyph> emitter
 *   effects    → Class B video-effect pictograms
 *   audio      → Class B audio-effect pictograms
 *   transitions→ Class B transition pictograms
 *   technical  → Class C scope / rail visualizations
 *   registry   → typed canonical registry + category maps
 *
 * Toolbar icons are intentionally out of scope: application chrome keeps the
 * Lucide outline family. Creative, audio, transition and scope surfaces use
 * this family exclusively.
 */

export * from "./octavius-icon-core";
export * from "./octavius-icon-effects";
export * from "./octavius-icon-audio";
export * from "./octavius-icon-transitions";
export * from "./octavius-icon-technical";
export * from "./octavius-icon-registry";
