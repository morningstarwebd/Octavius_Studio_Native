/**
 * TXT-028 — load-time merge migration for legacy saved-clips effects.
 *
 * Pure per-clip details transform applied by loadProjectFromStorage.
 * Converts the established legacy/shorthand carries (TXT-026 F1-F3) to
 * canonical layered effects with MERGE semantics: unknown fields,
 * layer order, per-layer enabled state and unrelated kinds are
 * preserved verbatim; canonical data is authoritative when present.
 * Idempotent via marker `__effectsMigratedV1`, set only when a change
 * was made; unchanged details are returned by reference.
 *
 * Rulings (TXT-027 approval record):
 *  D1 fractional stroke widths (<1) convert with the clip's CURRENT
 *     fontSize at migration time (compatibility interpretation, not
 *     recovery of the historical pixel width). Scoped to shorthand
 *     sources and the TXT-020 writer signature (canonical width 0.06 on
 *     generatedCaption clips) — panel-authored canonical sub-1 widths
 *     (slider step 0.5) are untouched.
 *  D2 per-word glow `radius` is preserved untouched (no invented mapping).
 *  D3 when canonical stroke layers exist, the legacy D13 carrier
 *     (borderWidth/borderColor) is neutralised with the established
 *     canonical-writer sentinels (0 / "transparent").
 *  F4 boxShadow is preserved untouched (dual-role carrier: glyph legacy
 *     in TS, box shadow in Rust — ambiguous, recorded in TXT-026).
 */

export interface LegacyMigrationContext {
	clipType?: string;
	/** Clip carries header-generation metadata (TXT-020 signature scope). */
	generatedCaption?: boolean;
}

type Details = Record<string, any>;

const isObj = (v: unknown): v is Record<string, any> =>
	typeof v === "object" && v !== null && !Array.isArray(v);

const numOr = (v: unknown, fallback: number): number =>
	typeof v === "number" && Number.isFinite(v) ? v : fallback;

const strOr = (v: unknown, fallback: string): string =>
	typeof v === "string" && v !== "" ? v : fallback;

const round4 = (n: number) => Math.round(n * 10000) / 10000;

export function migrateLegacyClipDetails(
	details: Details,
	ctx: LegacyMigrationContext = {},
): Details {
	if (!isObj(details)) return details;
	if (details.__effectsMigratedV1 === true) return details;

	const fontSize =
		typeof details.fontSize === "number" &&
		Number.isFinite(details.fontSize) &&
		details.fontSize > 0
			? details.fontSize
			: null;
	// D1: fraction conversion (only when a usable base exists; otherwise
	// the authored value is preserved verbatim).
	const fractionToPx = (w: number): number =>
		fontSize !== null && w < 1 && w >= 0 ? round4(w * fontSize) : w;

	const fx = isObj(details.effects) ? details.effects : undefined;
	let effects: Record<string, any> | undefined;
	let changed = false;

	const ensureEffects = () => {
		if (!effects) effects = { ...(fx ?? {}) };
		return effects;
	};
	const out: Details = { ...details };

	const legacyStrokeCarrierPresent =
		(typeof details.borderWidth === "number" && details.borderWidth > 0) ||
		(typeof details.borderColor === "string" &&
			details.borderColor !== "" &&
			details.borderColor !== "transparent");
	const neutraliseLegacyStroke = () => {
		if (details.borderWidth !== 0 || details.borderColor !== "transparent") {
			out.borderWidth = 0;
			out.borderColor = "transparent";
			changed = true;
		}
	};

	// ── Stroke (F1 shorthand / F2 legacy / D3 both-present) ─────────────
	const strokeKind = fx?.stroke;
	const canonicalStrokeLayers =
		isObj(strokeKind) && Array.isArray(strokeKind.layers) && strokeKind.layers.length > 0
			? strokeKind.layers
			: null;
	if (canonicalStrokeLayers) {
		// TXT-020 signature only: canonical width exactly 0.06 on a
		// generated caption converts (fraction authored, stored canonical).
		if (ctx.generatedCaption) {
			let converted = false;
			const layers = canonicalStrokeLayers.map((l: any) => {
				if (isObj(l) && l.width === 0.06 && fontSize !== null) {
					converted = true;
					return { ...l, width: fractionToPx(0.06) };
				}
				return l;
			});
			if (converted) {
				ensureEffects().stroke = { ...strokeKind, layers };
				changed = true;
			}
		}
		// D3: canonical present -> legacy carrier neutralised.
		if (legacyStrokeCarrierPresent) neutraliseLegacyStroke();
	} else if (isObj(strokeKind) && typeof strokeKind.width === "number") {
		// F1 shorthand single-object stroke. Consumed shorthand keys
		// (width/color/opacity) move into the layer; unknown kind-level
		// fields are preserved.
		const width = fractionToPx(strokeKind.width);
		const layer = { ...strokeKind, width };
		const { width: _w, color: _c, opacity: _o, ...kindRest } = strokeKind;
		ensureEffects().stroke = {
			...kindRest,
			enabled: strokeKind.enabled === false ? false : width > 0,
			layers: [layer],
		};
		changed = true;
		if (legacyStrokeCarrierPresent) neutraliseLegacyStroke();
	} else if (
		typeof details.borderWidth === "number" &&
		details.borderWidth > 0
	) {
		// F2 legacy-only carrier.
		if (details.borderColor === "transparent") {
			neutraliseLegacyStroke();
		} else {
			ensureEffects().stroke = {
				enabled: true,
				layers: [
					{
						color: strOr(details.borderColor, "#000000"),
						width: details.borderWidth,
						opacity: 1,
					},
				],
			};
			changed = true;
			neutraliseLegacyStroke();
		}
	}

	// ── Glow (F1 shorthand / F3 legacy top-level) ───────────────────────
	const glowKind = fx?.glow;
	const glowCanonical =
		isObj(glowKind) && Array.isArray(glowKind.layers) ? glowKind : null;
	if (glowCanonical) {
		if (details.glow != null) {
			out.glow = null;
			changed = true;
		}
	} else if (
		isObj(glowKind) &&
		(typeof glowKind.radius === "number" ||
			typeof glowKind.blur === "number" ||
			typeof glowKind.color === "string")
	) {
		const layer = {
			color: strOr(glowKind.color, "#FFFFFF"),
			blur: numOr(glowKind.blur, numOr(glowKind.radius, 18)),
			intensity: numOr(glowKind.intensity, 1),
			spread: numOr(glowKind.spread, 0),
			opacity: numOr(glowKind.opacity, numOr(glowKind.amount, 1)),
		};
		// Consumed shorthand keys do not remain at kind level; unknown
		// kind fields are preserved.
		const {
			radius: _r,
			blur: _b,
			color: _gc,
			intensity: _gi,
			spread: _gs,
			opacity: _go,
			amount: _ga,
			...kindRest
		} = glowKind;
		ensureEffects().glow = {
			...kindRest,
			enabled: glowKind.enabled === false ? false : true,
			layers: [layer],
		};
		changed = true;
		if (details.glow != null) {
			out.glow = null;
		}
	} else if (isObj(details.glow)) {
		const g = details.glow;
		const isCaptionDomain =
			ctx.clipType === "caption" || details.wordBehavior !== undefined;
		const layer = {
			color: strOr(g.color, "#FFFFFF"),
			blur: numOr(g.blur, numOr(g.radius, 18)),
			// Plain-domain legacy glow ignored intensity/spread in both
			// renderers pre-migration; normalise so conversion does not
			// activate them (TXT-027 D-caveat).
			intensity: isCaptionDomain ? numOr(g.intensity, 1) : 1,
			spread: isCaptionDomain ? numOr(g.spread, 0) : 0,
			opacity: numOr(g.opacity, numOr(g.amount, 1)),
		};
		ensureEffects().glow = {
			enabled: g.enabled === false ? false : true,
			layers: [layer],
		};
		out.glow = null;
		changed = true;
	}

	// ── Blur amount (F1): effects.blur{amount} -> details.blur scalar ──
	if (
		isObj(fx?.blur) &&
		typeof fx.blur.amount === "number" &&
		Number.isFinite(fx.blur.amount) &&
		details.blur === undefined
	) {
		out.blur = fx.blur.amount;
		const copy = { ...ensureEffects() };
		delete copy.blur;
		effects = copy;
		changed = true;
	}

	if (!changed) return details;
	if (effects) out.effects = effects;
	out.__effectsMigratedV1 = true;
	return out;
}
