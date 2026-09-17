"use client";

import React, { useMemo } from "react";
import {
	computeFrameBasedStyle,
	resolveGalleryAnimation,
	type FrameBasedAnimationName,
} from "./css-keyframes";

/**
 * AnimationOverlay
 *
 * Wraps a text/caption rendering tree and applies frame-based animation
 * styles from `details.animations`. Animations are computed from the
 * current playhead position, making them fully scrub-compatible:
 * dragging the playhead shows the exact animation state at every frame.
 */

export interface AnimationClip {
	display: { from: number; to: number };
	details: Record<string, unknown>;
}

export interface AnimationOverlayProps {
	clip: AnimationClip;
	/** Current playhead in ms (relative to the timeline, not relative to the clip). */
	playheadMs: number;
	/** Optional animation duration in ms, otherwise we infer from clip length. */
	animDurationMs?: number;
	children: React.ReactNode;
	/**
	 * If true, the overlay returns a wrapping <div> with the style applied.
	 * If false (default), it returns children untouched and exposes
	 * `getStyle()` for the parent to merge into its own style.
	 */
	wrap?: boolean;
	className?: string;
}

/**
 * Pure helper: figure out the inline style for a clip + playhead.
 * Uses frame-based interpolation so animations are fully scrub-compatible.
 * Exported so the consumer (text.tsx / caption.tsx) can apply it without
 * needing a wrapper DOM node.
 */
export const getAnimationOverlayStyle = (
	clip: AnimationClip,
	playheadMs: number,
	animDurationMs?: number,
): React.CSSProperties => {
	const animations = (clip.details as any).animations as
		| {
				in?: { name?: string; direction?: "normal" | "reverse" };
				out?: { name?: string };
				loop?: { name?: string };
		  }
		| undefined;
	if (!animations) return {};

	const clipStart = clip.display.from;
	const clipEnd = clip.display.to;
	const clipDuration = Math.max(0, clipEnd - clipStart);
	const rel = Math.max(0, playheadMs - clipStart);

	// Pick the active phase. We do not run in + out simultaneously; the
	// earlier one wins if the clip is very short. Loops run whenever the
	// clip is on-screen, with the same priority as in/out (in > loop > out).
	let phase: "in" | "out" | "loop" | null = null;
	let animName: string | null = null;
	if (animations.in?.name && rel <= clipDuration * 0.5) {
		phase = "in";
		animName = animations.in.name;
	} else if (animations.loop?.name) {
		phase = "loop";
		animName = animations.loop.name;
	} else if (animations.out?.name && rel >= clipDuration * 0.5) {
		phase = "out";
		animName = animations.out.name;
	}
	if (!phase || !animName) return {};

	// Resolve the animation name to a frame-based animation
	const resolved = resolveGalleryAnimation(animName);
	if (!resolved) return {};

	// Read per-clip animation duration from details (set by gallery)
	const clipAnimDurationMs = (clip.details as any).animDurationMs as number | undefined;
	const effectiveDuration = animDurationMs ?? clipAnimDurationMs;

	// Read motion control params from clip details (set by gallery sliders)
	const impactLevel = ((clip.details as any).impactIntensity as number) ?? 0.5;
	const motionVariable = ((clip.details as any).motionVariability as number) ?? 0.5;

	// Determine direction (reverse for "out" variants)
	const isReverse =
		phase === "in" && (animations.in as any)?.direction === "reverse"
			? true
			: phase === "out"
				? true
				: false;

	// ── Compute progress based on phase ──────────────────────────────
	if (phase === "loop") {
		// Loops: use a repeating cycle based on effectiveDuration or default 1.2s
		const loopDurationMs = effectiveDuration ?? 1200;
		const loopProgress = (rel % loopDurationMs) / loopDurationMs;
		return { ...computeFrameBasedStyle(resolved, loopProgress, false, impactLevel, motionVariable), willChange: "transform, opacity" };
	}

	// In / Out: compute progress from playhead position within the
	// animation window. Fast default (280ms) for Reels/Shorts feel.
	const defaultDur = Math.max(120, effectiveDuration ?? 280);

	if (phase === "in") {
		// Progress: 0 at clip start → 1 when animation completes
		const progress = Math.min(1, rel / defaultDur);
		return { ...computeFrameBasedStyle(resolved, progress, isReverse, impactLevel, motionVariable), willChange: "transform, opacity" };
	}

	// phase === "out": animate from current position to end of clip
	const remainingMs = clipDuration - rel;
	const outDur = Math.max(defaultDur, remainingMs);
	// Progress: 0 when out starts → 1 at clip end
	const outProgress = Math.max(0, 1 - remainingMs / outDur);
	return { ...computeFrameBasedStyle(resolved, outProgress, isReverse, impactLevel, motionVariable), willChange: "transform, opacity" };
};

export const AnimationOverlay: React.FC<AnimationOverlayProps> = ({
	clip,
	playheadMs,
	animDurationMs,
	children,
	wrap = false,
	className,
}) => {
	const style = useMemo(
		() => getAnimationOverlayStyle(clip, playheadMs, animDurationMs),
		[
			clip.display.from,
			clip.display.to,
			(clip.details as any).animations,
			(clip.details as any).animDurationMs,
			(clip.details as any).impactIntensity,
			(clip.details as any).motionVariability,
			playheadMs,
			animDurationMs,
		],
	);
	if (!wrap) {
		return <>{children}</>;
	}
	return (
		<div className={className} style={style}>
			{children}
		</div>
	);
};

export default AnimationOverlay;
