// Part 2 of the split module (mechanical; logic unchanged).
import type { FrameBasedAnimationName } from "./gallery-keyframes";
import { flow, impact, lerp, spring, variableMotion } from "./gallery-keyframes";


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
