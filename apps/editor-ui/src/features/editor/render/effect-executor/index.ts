// Split module entry point (mechanical restructure — public API unchanged).
/**
 * effect-executor.ts
 * ─────────────────────────────────────────────────────────────
 * Executes video effects using WebGL shaders.
 * Manages effect pass compilation and execution.
 * Now uses ColorGradingEngine for Lumetri effects.
 */
export {
	EffectExecutor,
	getEffectShader,
	compileEffectParams,
	createEffectExecutor,
} from "./part_01";
export type { EffectExecutionContext } from "./part_01";
