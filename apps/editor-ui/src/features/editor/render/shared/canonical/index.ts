// Split module entry point (mechanical restructure — public API unchanged).
/**
 * canonical.ts — Canonical Text Evaluation serializer (TypeScript side).
 *
 * The Canonical Specification (specs/canonical-text-schema/*.schema.json) is the
 * single source of truth for the text-evaluation architecture. This module is the
 * TypeScript evaluator's serializer: it emits Canonical JSON that MUST be key-for-key
 * identical to the Rust serializer (native-export-runtime/crates/evaluation/src/canonical.rs).
 *
 * Contract:
 * - Every visual property exists on EVERY emitted word (inheritance/merging already
 *   applied by the evaluator). Renderers never fall back, merge, or compute.
 * - Unknown editor properties fail validation upstream; they are never silently dropped.
 * - schemaMajor = breaking change, schemaMinor = new field, schemaPatch = docs/tests only.
 */
export {
	SCHEMA_VERSION,
	parseColor,
	serializeCanonicalTypography,
} from "./part_01";
export type {
	CanonicalColor,
	CanonicalGradientStop,
	CanonicalGradient,
	CanonicalStroke,
	CanonicalShadow,
	CanonicalGlow,
	CanonicalBorder,
	CanonicalHighlight,
	CanonicalReveal,
	CanonicalTransform2D,
	CanonicalAnimationKind,
	CanonicalAnimationMeta,
	CanonicalAnimOutput,
	CanonicalBlendMode,
	CanonicalSchemaVersion,
	CanonicalTypography,
	CanonicalWord,
	CanonicalLineMetric,
	CanonicalBounds4,
	CanonicalLayout,
	CanonicalTextFrame,
	CanonicalTypographyInput,
	CanonicalWordInput,
} from "./part_01";
export {
	serializeCanonicalWord,
	serializeCanonicalLayout,
	serializeCanonicalTextFrame,
} from "./part_02";
