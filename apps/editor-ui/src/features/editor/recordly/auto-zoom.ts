/**
 * Auto-zoom suggestion engine.
 *
 * Clean-room port of the reference interaction heuristic: telemetry
 * normalisation, dwell detection, post-click classification, click clustering
 * and reserved-span filtering. Output is a list of suggested zoom windows that
 * the UI can accept one by one; nothing here mutates clip data.
 *
 * Implementation lives in the `auto-zoom-detection` and `auto-zoom-suggestions`
 * sibling modules; this file is the public entry point for the domain.
 */

export * from "./auto-zoom-detection";
export * from "./auto-zoom-suggestions";
