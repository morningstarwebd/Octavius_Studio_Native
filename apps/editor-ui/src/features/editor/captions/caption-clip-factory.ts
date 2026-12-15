/**
 * Caption clip construction shared by auto-caption and caption-file import.
 *
 * One place defines the caption clip contract (display/trim/transform/details),
 * so every caption source produces clips with the same shape. Pure: no store,
 * no dispatch, no ids of its own.
 */

import type { Clip } from "../engine/engine-core";

export interface CaptionClipStyle {
	fontSize: number;
	fontFamily: string;
	fontUrl: string;
}

export interface CaptionWordDetail {
	word: string;
	start: number;
	end: number;
	is_keyword?: boolean;
	is_power?: boolean;
	alignment?: string;
	timingConfidence?: number | null;
}

export interface CreateCaptionClipArgs {
	id: string;
	trackId: string;
	name: string;
	from: number;
	to: number;
	text: string;
	words: CaptionWordDetail[];
	style: CaptionClipStyle;
	/** Uniform caption scale applied to both axes. */
	scale: number;
	metadata?: Record<string, unknown>;
	/** Source-specific details merged over the shared defaults. */
	extraDetails?: Record<string, unknown>;
}

/** The caption look shared by generated and imported captions. */
export function createCaptionClip(args: CreateCaptionClipArgs): Clip {
	const { from, to } = args;
	return {
		id: args.id,
		type: "caption",
		trackId: args.trackId,
		name: args.name,
		display: { from, to },
		trim: { from: 0, to: to - from },
		transform: {
			x: 0,
			y: 0,
			scaleX: args.scale,
			scaleY: args.scale,
			rotate: 0,
			opacity: 1,
			flipX: false,
			flipY: false,
			anchorX: 0.5,
			anchorY: 0.5,
		},
		details: {
			text: args.text,
			fontSize: args.style.fontSize,
			fontFamily: args.style.fontFamily,
			fontUrl: args.style.fontUrl,
			textAlign: "center",
			words: args.words,
			appearedColor: "#FFFFFF",
			activeColor: "#A0D83E",
			activeFillColor: "transparent",
			color: "#FFFFFF",
			// TXT-028: canonical stroke (was legacy borderWidth/borderColor).
			effects: {
				stroke: {
					enabled: true,
					layers: [{ color: "#000000", width: 2, opacity: 1 }],
				},
			},
			...args.extraDetails,
		},
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
		...(args.metadata ? { metadata: args.metadata } : {}),
	};
}
