export type AnimationEntry =
	| "none"
	| "fadeIn"
	| "slideUp"
	| "scalePop"
	| "bounce"
	| "pulseGlow"
	| "wordReveal"
	| "karaoke"
	| "typeIn"
	| "slideUpImpact"
	| "staggeredLineReveal"
	| "softFocus";

export type WordBehaviorMode =
	| "plain"
	| "keywordHighlight"
	| "currentWord"
	| "bubbleHighlight"
	| "blurInactive"
	| "splitBlocks"
	| "doubleLine"
	| "singleWordPunch"
	| "retroPixel"
	| "glass"
	| "travellingPill"
	| "stackedLines";

export type TemplateCategory =
	| "neon"
	| "bold"
	| "minimal"
	| "cinematic"
	| "viral"
	| "creator"
	| "retro"
	| "glass";

// Gradient fill for power / keyword words (wordBehavior.activeTypography).
// Mirrors the clip-details `wordGradients` shape both renderers consume:
// Rust reads `stops` (position 0..1) or colorA/colorB; the TS preview reads
// the precomputed `gradient` CSS string when present, else colorA/colorB.
// `angle` follows the CSS convention (0 = to top, 90 = to right, 180 = to
// bottom), shared by the TS preview and the Rust text rasterizer.
export interface ActiveWordGradient {
	type?: "linear" | "radial";
	angle?: number;
	colorA?: string;
	colorB?: string;
	stops?: Array<{ color: string; position: number }>;
	gradient?: string;
}

// Per-word typography applied to power / keyword words. `fontSize` is a
// multiplier relative to `typography.fontSize` (1.08 == 8% larger); when a
// field is omitted the power word inherits the base `typography`.
export interface ActiveTypography {
	fontFamily?: string;
	fontWeight?: number | string;
	fontSize?: number;
	fontStyle?: "normal" | "italic";
	textTransform?: "none" | "uppercase" | "lowercase" | "capitalize";
	gradient?: ActiveWordGradient;
}

export interface CaptionTemplate {
	id: string;
	name: string;
	category: TemplateCategory;

	typography: {
		fontFamily: string;
		fontWeight?: number | string;
		fontSize?: number;
		lineHeight?: number;
		letterSpacing?: number;
		textTransform?: "none" | "uppercase" | "lowercase";
		fontStyle?: "normal" | "italic";
	};

	layout?: {
		align?: "left" | "center" | "right";
		containerPaddingX?: number;
		containerPaddingY?: number;
		borderRadius?: number;
		maxWidth?: string;
		lineGap?: number;
		// TXT-004: honoured by the applier (was hardcoded to 0.8).
		boxOpacity?: number;
	};

	colors: {
		text?: string;
		background?: string;
		highlight?: string;
		secondary?: string;
		muted?: string;
		glow?: string;
	};

	// TXT-004: effect kinds may be authored as a single shorthand object
	// (back-compatible, expanded to one layer by the applier) OR as an
	// explicit `layers` array — the same multi-layer form the Effects
	// panel authors and the Rust renderer paints (shadow/glow/stroke/
	// outline are each independent layer stacks there). When `layers` is
	// present and non-empty it wins; the shorthand fields are ignored.
	effects?: {
		shadow?: {
			x: number;
			y: number;
			blur?: number;
			color: string;
			opacity?: number;
			layers?: Array<{
				x: number;
				y: number;
				blur?: number;
				color: string;
				opacity?: number;
			}>;
		};
		glow?: {
			radius: number;
			color: string;
			intensity?: number;
			/** Layer opacity 0..1 (default 1). Soft halos at low opacity need
			 *  this — intensity alone only scales the radius. */
			opacity?: number;
			layers?: Array<{
				radius?: number;
				blur?: number;
				color: string;
				intensity?: number;
				opacity?: number;
				spread?: number;
			}>;
		};
		stroke?: {
			width: number;
			color: string;
			opacity?: number;
			layers?: Array<{
				width: number;
				color: string;
				opacity?: number;
			}>;
		};
		outline?: {
			width: number;
			color: string;
			opacity?: number;
			layers?: Array<{
				width: number;
				color: string;
				opacity?: number;
			}>;
		};
		blur?: {
			amount: number;
			activeWordOnly?: boolean;
		};
		backdropBlur?: number;
	};

	wordBehavior?: {
		mode: WordBehaviorMode;
		activeWordColor?: string;
		inactiveWordOpacity?: number;
		highlightBackground?: string;
		// Layout mode. When set to "break", the renderer splits the
		// caption into 3 lines with the power word centered and the
		// surrounding regular words distributed above / below it.
		layoutMode?: "straight" | "break";
		// Only used when layoutMode === "break".
		//   "centre" ? all three lines share the same center axis.
		//   "splash" ? top / bottom rows are offset horizontally.
		breakMode?: "splash" | "centre";
		// In break mode, regular (non-power) rows are rendered at
		// baseFontSize * breakRowScale. Defaults to 0.6 when unset.
		breakRowScale?: number;
		isolatePower?: boolean;
		balance?: boolean;
		// Per-word typography for power / keyword words. Expanded at apply
		// time into the per-word override maps (wordFontFamilies / wordWeights
		// / wordFontStyles / wordSizes) so both the Preview renderer and the
		// native export consume it through the existing, well-tested paths.
		activeTypography?: ActiveTypography;
	};

	animation: {
		entry: AnimationEntry;
		easing?: string;
		durationMs?: number;
		perWordStaggerMs?: number;
	};
}
