/**
 * css-keyframes.ts
 *
 * Frame-based animation system for text and caption clips.
 * Animations are computed from the current playhead position, making
 * them fully scrub-compatible: dragging the playhead shows the exact
 * animation state at every frame.
 *
 * The old CSS @keyframes are kept for the gallery preview tiles only.
 * The actual caption rendering uses computeFrameBasedStyle() which
 * returns inline { opacity, transform, clipPath } from progress math.
 */

export type AnimationPhase = "in" | "out" | "loop";

/**
 * Map a "phase" + "preset name" to a CSS keyframe name registered below.
 * Returns null when the preset is not handled here (e.g. legacy 30 complex
 * animations live in player/animated and run in a different system).
 */
export const getKeyframeFor = (
	phase: AnimationPhase,
	presetName: string,
): string | null => {
	if (phase === "loop") {
		return LOOP_PRESET_TO_KEYFRAME[presetName] ?? null;
	}
	// in / out: same keyframe, the overlay picks the direction
	// (animation-direction normal for in, reverse for out).
	return INOUT_PRESET_TO_KEYFRAME[presetName] ?? null;
};

// -------------------------------------------------------------------------
// In / Out presets. The same keyframe is used for both directions the
// overlay runs it forwards for in and reverse for out, so the clip
// naturally returns to its resting state outside the in/out window.
// -------------------------------------------------------------------------
const INOUT_PRESET_TO_KEYFRAME: Record<string, string> = {
	fadeIn: "anim-fade",
	fadeOut: "anim-fade",
	scaleIn: "anim-pop",
	scaleOut: "anim-pop",
	slideInRight: "anim-slide-right",
	slideOutRight: "anim-slide-right",
	slideInLeft: "anim-slide-left",
	slideOutLeft: "anim-slide-left",
	slideInTop: "anim-slide-top",
	slideInBottom: "anim-slide-bottom",
	slideOutTop: "anim-slide-top",
	slideOutBottom: "anim-slide-bottom",
	typeWriterIn: "anim-typewriter",
	typeWriterOut: "anim-typewriter",
	// Extra convenience aliases for the subtitle tab:
	popIn: "anim-pop-bounce",
	popOut: "anim-pop-bounce",
	handwritingIn: "anim-handwriting",
	handwritingOut: "anim-handwriting",
	rotateIn: "anim-rotate",
	rotateOut: "anim-rotate",
	flipIn: "anim-flip",
	flipOut: "anim-flip",
	shakeHorizontalIn: "anim-shake-x",
	shakeHorizontalOut: "anim-shake-x",
	shakeVerticalIn: "anim-shake-y",
	shakeVerticalOut: "anim-shake-y",

	// Unified animation gallery (no In/Out split, direction is chosen
	// by the gallery). The overlay still picks the keyframe, then
	// applies the per-clip direction ("reverse" for "out" variants).
	slideUp: "anim-slide-bottom",
	slideDown: "anim-slide-top",
	slideLeft: "anim-slide-right",
	slideRight: "anim-slide-left",
	popUp: "anim-pop-bounce",
	popDown: "anim-pop-bounce",
	zoomIn: "anim-pop",
	zoomOut: "anim-pop",
	typewriter: "anim-typewriter",
	rotation: "anim-rotate",
	flipEntry: "anim-flip",
};

// -------------------------------------------------------------------------
// Loop presets. These run continuously while the clip is on-screen.
// -------------------------------------------------------------------------
const LOOP_PRESET_TO_KEYFRAME: Record<string, string> = {
	pulseAnimationLoop: "anim-pulse-loop",
	waveAnimationLoop: "anim-wave-loop",
	heartbeatAnimationLoop: "anim-heartbeat-loop",
	spinAnimationLoop: "anim-spin-loop",
	shakyLettersTextAnimationLoop: "anim-shake-loop",
	// Unified animation gallery: continuous animations.
	spin: "anim-spin-loop",
	flip: "anim-flip-loop",
};

const KEYFRAMES_CSS = `
@keyframes anim-fade {
  from { opacity: 0; }
  to   { opacity: 1; }
}
@keyframes anim-pop {
  from { opacity: 0; transform: scale(0); }
  to   { opacity: 1; transform: scale(1); }
}
@keyframes anim-pop-bounce {
  0%   { opacity: 0; transform: scale(0.3); }
  60%  { opacity: 1; transform: scale(1.1); }
  80%  { transform: scale(0.95); }
  100% { opacity: 1; transform: scale(1); }
}
@keyframes anim-slide-right {
  from { opacity: 0; transform: translateX(-900px); }
  to   { opacity: 1; transform: translateX(0); }
}
@keyframes anim-slide-left {
  from { opacity: 0; transform: translateX(900px); }
  to   { opacity: 1; transform: translateX(0); }
}
@keyframes anim-slide-top {
  from { opacity: 0; transform: translateY(900px); }
  to   { opacity: 1; transform: translateY(0); }
}
@keyframes anim-slide-bottom {
  from { opacity: 0; transform: translateY(-900px); }
  to   { opacity: 1; transform: translateY(0); }
}
@keyframes anim-typewriter {
  from {
    clip-path: inset(0 100% 0 0);
    opacity: 1;
  }
  to {
    clip-path: inset(0 0 0 0);
    opacity: 1;
  }
}
/* Handwriting: each character slides up + fades in. Per-character
 * staggering is done in HandwritingText via animationDelay. */
@keyframes anim-handwriting {
  from {
    opacity: 0;
    transform: translateY(8px) rotate(-4deg);
  }
  to {
    opacity: 1;
    transform: translateY(0) rotate(0);
  }
}
@keyframes anim-pulse-loop {
  0%   { transform: scale(1); }
  50%  { transform: scale(1.08); }
  100% { transform: scale(1); }
}
@keyframes anim-wave-loop {
  0%, 100% { transform: translateY(0); }
  25%      { transform: translateY(-6px); }
  75%      { transform: translateY(6px); }
}
@keyframes anim-heartbeat-loop {
  0%, 100% { transform: scale(1); }
  20%      { transform: scale(1.12); }
  40%      { transform: scale(1); }
  60%      { transform: scale(1.08); }
  80%      { transform: scale(1); }
}
@keyframes anim-spin-loop {
  from { transform: rotate(0deg); }
  to   { transform: rotate(360deg); }
}
@keyframes anim-shake-loop {
  0%, 100% { transform: translateX(0); }
  20%      { transform: translateX(-2px); }
  40%      { transform: translateX(2px); }
  60%      { transform: translateX(-1.5px); }
  80%      { transform: translateX(1.5px); }
}
@keyframes anim-rotate {
  from { opacity: 0; transform: rotate(-180deg) scale(0.6); }
  to   { opacity: 1; transform: rotate(0deg)   scale(1); }
}
@keyframes anim-flip {
  from { opacity: 0; transform: rotateY(-90deg); }
  to   { opacity: 1; transform: rotateY(0deg); }
}
@keyframes anim-shake-x {
  0%   { transform: translateX(0); }
  20%  { transform: translateX(-6px); }
  40%  { transform: translateX(6px); }
  60%  { transform: translateX(-4px); }
  80%  { transform: translateX(4px); }
  100% { transform: translateX(0); }
}
@keyframes anim-shake-y {
  0%   { transform: translateY(0); }
  20%  { transform: translateY(-6px); }
  40%  { transform: translateY(6px); }
  60%  { transform: translateY(-4px); }
  80%  { transform: translateY(4px); }
  100% { transform: translateY(0); }
}
@keyframes anim-flip-loop {
  0%   { transform: rotateY(0deg); }
  50%  { transform: rotateY(180deg); }
  100% { transform: rotateY(360deg); }
}
`;

let injected = false;
const STYLE_ID = "video-editor-anim-keyframes";

/**
 * Inject the global keyframes into <head>. Idempotent and SSR-safe
 * (no-op when document is missing).
 */
export const ensureKeyframesInjected = (): void => {
	if (typeof document === "undefined") return;
	if (injected) return;
	if (document.getElementById(STYLE_ID)) {
		injected = true;
		return;
	}
	const style = document.createElement("style");
	style.id = STYLE_ID;
	style.appendChild(document.createTextNode(KEYFRAMES_CSS));
	document.head.appendChild(style);
	injected = true;
};

/**
 * Compute the inline animation style for a clip at a given time.
 * Returns a `style` object that the consumer merges into its container.
 *
 * Uses only the longhand `animation*` properties so we never mix the
 * `animation` shorthand with `animationFillMode` (which causes the
 * React "conflicting property" warning).
 */
export const computeAnimationStyle = (params: {
	phase: AnimationPhase;
	presetName: string;
	clipDurationMs: number;
	playheadMs: number;
	animDurationMs?: number;
	direction?: "normal" | "reverse";
}): React.CSSProperties => {
	ensureKeyframesInjected();
	const {
		phase,
		presetName,
		clipDurationMs,
		playheadMs,
		animDurationMs,
		direction = "normal",
	} = params;
	const name = getKeyframeFor(phase, presetName);
	if (!name) return {};

	// Loop: just run forever while the clip is on screen.
	if (phase === "loop") {
		return {
			animationName: name,
			animationDuration: "1.2s",
			animationTimingFunction: "ease-in-out",
			animationIterationCount: "infinite",
			willChange: "transform, opacity",
		};
	}

	// In / out: run during a window that is, by default, 30% of clip
	// length, but no longer than 600ms or shorter than 200ms so the
	// animation is always visible to the user.
	const defaultMs = clipDurationMs * 0.3;
	// In-animation: span the full in-window (clipDuration * 0.5) so the
	// keyframe has time to play. The 200ms floor is a safety net for
	// very short clips; the upper cap is removed (was 600ms) because
	// captions are typically 1-3s and a 600ms entrance looks like a
	// snap. The gallery passes animDurationMs when it wants a custom
	// timing.
	const dur = Math.max(200, animDurationMs ?? Math.min(clipDurationMs * 0.5, 1500));
	if (phase === "out" && clipDurationMs - playheadMs > dur) {
		return {};
	}
	if (phase === "in") {
		return {
			animationName: name,
			animationDuration: `${dur}ms`,
			animationTimingFunction: "ease-out",
			animationFillMode: "both",
			animationDirection: direction,
			animationIterationCount: 1,
			willChange: "transform, opacity",
		};
	}

	// phase === "out": animate from where we are now until the end of
	// the clip. The keyframe is played in reverse so the caption exits
	// gracefully. Using the remaining time as the duration makes the
	// effect fully visible to the user instead of being squashed into
	// the very last frame.
	const remainingMs = Math.max(dur, clipDurationMs - playheadMs);
	return {
		animationName: name,
		animationDuration: `${remainingMs}ms`,
		animationTimingFunction: "ease-in",
		animationFillMode: "both",
		animationDirection: "reverse",
		animationIterationCount: 1,
		willChange: "transform, opacity",
	};
};

// ─── Frame-based animation system ───────────────────────────────────────────
// These functions compute inline styles from the playhead position, making
// animations fully scrub-compatible. The gallery preview tiles still use
// CSS @keyframes (above), but the actual caption rendering uses this system.

/** Snappy ease-out — starts fast, stops sharp. Reels/Shorts feel. */
const easeOut = (t: number): number => 1 - (1 - t) * (1 - t);

/** Overshoot spring — pops past 1.0 then settles. Impactful. */
const spring = (t: number): number => {
	const c4 = (2 * Math.PI) / 3;
	return t === 0 ? 0 : t === 1 ? 1 :
		Math.pow(2, -10 * t) * Math.sin((t * 10 - 0.75) * c4) + 1;
};

/** Impact ease — starts fast, overshoots, snaps back. Braking feel.
 *  @param intensity 0 = no bounce (smooth stop), 1 = hard snap with recoil */
const impact = (t: number, intensity: number = 0.5): number => {
	if (t <= 0) return 0;
	if (t >= 1) return 1;
	const base = 1 - Math.pow(1 - t, 3);
	// Bounce amplitude scales with intensity: 0→0, 0.5→0.08, 1→0.18
	const amp = intensity * intensity * 0.18;
	const bounce = Math.sin(t * Math.PI * 2.5) * amp * (1 - t);
	return base + bounce;
};

/** Flow ease — slow start, fast burst, sudden snap-stop with impact.
 *  @param intensity 0 = no snap (gradual stop), 1 = hard sudden stop */
const flow = (t: number, intensity: number = 0.5): number => {
	if (t <= 0) return 0;
	if (t >= 1) return 1;
	const u = 1 - t;
	const base = 3 * u * u * t * 0.1 + 3 * u * t * t * 0.7 + t * t * t;
	// Bounce near end scales with intensity
	const amp = intensity * 0.08;
	const bounce = t > 0.7 ? Math.sin((t - 0.7) * Math.PI / 0.3) * amp * (1 - t) : 0;
	return Math.min(1, base + bounce);
};

/** Variable motion ease — speed varies more or less.
 *  @param variability 0 = near-linear (uniform speed), 1 = extreme slow→fast→slow */
const variableMotion = (t: number, variability: number = 0.5): number => {
	if (t <= 0) return 0;
	if (t >= 1) return 1;
	// Power exponent: variability 0 → exponent 1 (linear), variability 1 → exponent 0.25 (extreme S-curve)
	// We use an S-curve with controllable steepness
	const power = 1 - variability * 0.75; // 1.0 → 0.25
	// Apply S-curve: smoothstep with variable steepness
	const s = Math.pow(t, power) * (1 - Math.pow(1 - t, power));
	// Normalize: at t=0.5, s should be ~0.5
	const mid = Math.pow(0.5, power) * (1 - Math.pow(0.5, power));
	return s / (mid * 2);
};

/** Snappy ease-in-out for loops. */
const easeInOut = (t: number): number =>
	t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2;

function lerp(a: number, b: number, t: number): number {
	return a + (b - a) * t;
}

/**
 * Frame-based animation names that map to inline style computations.
 * These correspond to the gallery presets in animation-gallery-panel.tsx.
 */
export type FrameBasedAnimationName =
	| "fadeIn"
	| "slideUp"
	| "slideDown"
	| "slideLeft"
	| "slideRight"
	| "popUp"
	| "popDown"
	| "zoomIn"
	| "zoomOut"
	| "typewriter"
	| "rotation"
	| "flipEntry"
	| "spin"
	| "flip";

/**
 * Compute inline CSS properties for a frame-based animation.
 *
 * @param animName       - The animation preset name
 * @param progress       - 0 = start of animation, 1 = end of animation
 * @param isReverse      - If true, play the animation in reverse (for "out" variants)
 * @param impactLevel    - 0-1, how hard the animation hits at the end (bounce amount)
 * @param motionVariable - 0-1, how much the speed varies (0=uniform, 1=dynamic)
 * @returns Inline CSS properties (opacity, transform, clipPath, etc.)
 */
export const computeFrameBasedStyle = (
	animName: FrameBasedAnimationName | string,
	progress: number,
	isReverse: boolean = false,
	impactLevel: number = 0.5,
	motionVariable: number = 0.5,
): React.CSSProperties => {
	const p = Math.max(0, Math.min(1, progress));
	const t = isReverse ? 1 - p : p;

	// Apply variable motion to the base progress
	const vt = variableMotion(t, motionVariable);

	switch (animName) {
		// ── Fade — smooth reveal ──────────────────────────────────────
		case "fadeIn":
		case "fadeOut":
			return { opacity: impact(vt, impactLevel) };

		// ── Slide — flowing motion with dynamic speed ──────────────────
		case "slideUp":
			return {
				opacity: flow(vt, impactLevel),
				transform: `translateY(${lerp(60, 0, flow(vt, impactLevel))}px)`,
			};
		case "slideDown":
			return {
				opacity: flow(vt, impactLevel),
				transform: `translateY(${lerp(-60, 0, flow(vt, impactLevel))}px)`,
			};
		case "slideLeft":
			return {
				opacity: flow(vt, impactLevel),
				transform: `translateX(${lerp(60, 0, flow(vt, impactLevel))}px)`,
			};
		case "slideRight":
			return {
				opacity: flow(vt, impactLevel),
				transform: `translateX(${lerp(-60, 0, flow(vt, impactLevel))}px)`,
			};

		// ── Pop — punchy scale bounce, Reels-style ───────────────────
		case "popUp":
		case "popDown":
			return {
				opacity: Math.min(1, vt * 5),
				transform: `scale(${lerp(0.8, 1, spring(vt))})`,
			};

		// ── Zoom — camera focus feel, clean snap ─────────────────────
		case "zoomIn":
		case "zoomOut":
			return {
				opacity: impact(vt, impactLevel),
				transform: `scale(${lerp(0.85, 1, spring(vt))})`,
			};

		// ── Typewriter — smooth clip reveal ──────────────────────────
		case "typewriter":
			return {
				opacity: 1,
				clipPath: `inset(0 ${lerp(100, 0, impact(vt, impactLevel))}% 0 0)`,
			};

		// ── Rotation — subtle head tilt, playful not mechanical ──────
		case "rotation":
			return {
				opacity: impact(vt, impactLevel),
				transform: `rotate(${lerp(-12, 0, spring(vt))}deg) scale(${lerp(0.95, 1, spring(vt))})`,
			};

		// ── Flip — 35deg, clean perspective ────────────────────────────
		case "flipEntry":
			return {
				opacity: impact(vt, impactLevel),
				transform: `perspective(600px) rotateY(${lerp(-35, 0, spring(vt))}deg)`,
			};

		// ── Loops — smooth continuous ─────────────────────────────────
		case "spin":
			return {
				transform: `rotate(${t * 360}deg)`,
			};
		case "flip":
			return {
				transform: `perspective(600px) rotateY(${t * 360}deg)`,
			};
		case "pulseAnimationLoop":
			return {
				transform: `scale(${1 + 0.05 * Math.sin(t * Math.PI * 2)})`,
			};
		case "waveAnimationLoop":
			return {
				transform: `translateY(${3 * Math.sin(t * Math.PI * 2)}px)`,
			};
		case "heartbeatAnimationLoop": {
			const beat = t < 0.3 ? Math.sin(t / 0.3 * Math.PI) : t < 0.5 ? 0 : Math.sin((t - 0.5) / 0.3 * Math.PI) * 0.6;
			return { transform: `scale(${1 + beat * 0.08})` };
		}
		case "shakeHorizontalIn":
		case "shakeHorizontalOut": {
			const shakeX = Math.sin(t * Math.PI * 4) * 3 * (1 - t);
			return { transform: `translateX(${shakeX}px)` };
		}
		case "shakeVerticalIn":
		case "shakeVerticalOut": {
			const shakeY = Math.sin(t * Math.PI * 4) * 3 * (1 - t);
			return { transform: `translateY(${shakeY}px)` };
		}

		default:
			return {};
	}
};

/**
 * Resolve the gallery animation key to a FrameBasedAnimationName.
 * The gallery stores presets like "slideUp", "popUp", etc. This maps
 * them to the same names used by computeFrameBasedStyle.
 */
export const resolveGalleryAnimation = (
	name: string,
): FrameBasedAnimationName | null => {
	const known: Record<string, FrameBasedAnimationName> = {
		"fadeIn": "fadeIn", "slideUp": "slideUp", "slideDown": "slideDown",
		"slideLeft": "slideLeft", "slideRight": "slideRight",
		"popUp": "popUp", "popDown": "popDown", "zoomIn": "zoomIn",
		"zoomOut": "zoomOut", "typewriter": "typewriter",
		"rotation": "rotation", "flipEntry": "flipEntry",
		"spin": "spin", "flip": "flip",
		"fadeOut": "fadeIn", "scaleIn": "zoomIn", "scaleOut": "zoomOut",
		"slideInRight": "slideRight", "slideOutRight": "slideRight",
		"slideInLeft": "slideLeft", "slideOutLeft": "slideLeft",
		"slideInTop": "slideUp", "slideOutTop": "slideUp",
		"slideInBottom": "slideDown", "slideOutBottom": "slideDown",
		"typeWriterIn": "typewriter", "typeWriterOut": "typewriter",
		"popIn": "popUp", "popOut": "popDown",
		"rotateIn": "rotation", "rotateOut": "rotation",
		"flipIn": "flipEntry", "flipOut": "flipEntry",
	};
	return known[name] ?? null;
};
