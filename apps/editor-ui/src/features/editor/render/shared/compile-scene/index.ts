// Split module entry point (mechanical restructure — public API unchanged).
/**
 * render/shared/compile-scene.ts — Scene compilation
 *
 * Converts EvaluationInput (live Project or frozen ExportSnapshot) into
 * immutable SceneIR. Per-node caching ensures only changed nodes are recompiled.
 */

// ─── Schema Version ───────────────────────────────────────────────────────
export {
	compileScene,
	clearCompileCache,
} from "./part_01";
