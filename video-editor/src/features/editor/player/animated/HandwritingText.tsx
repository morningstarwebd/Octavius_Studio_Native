"use client";

import React, { useMemo } from "react";

/**
 * HandwritingText
 *
 * Renders the text as a sequence of <span>s with a per-character
 * `animation-delay`, so when the parent applies `anim-handwriting` the
 * characters appear one by one (mimicking handwriting).
 *
 * Only used when the user picks the "handwriting" preset on a text/caption
 * clip. The parent provides the animation style and the duration; we
 * derive the per-char delay from those.
 */
export interface HandwritingTextProps {
	text: string;
	/** Total animation duration in ms (matches animDurationMs on the parent). */
	durationMs: number;
	/** Style for the outer wrapper (positioning, color, font, etc.). */
	style?: React.CSSProperties;
	/** Per-character delay step in ms. Defaults to 35ms. */
	perCharDelayMs?: number;
}

export const HandwritingText: React.FC<HandwritingTextProps> = ({
	text,
	durationMs,
	style,
	perCharDelayMs = 35,
}) => {
	const chars = useMemo(() => Array.from(text), [text]);
	// Total span of the per-char delays should not exceed the duration.
	// We scale the per-char delay if there are many characters.
	const totalChars = Math.max(1, chars.length);
	const step = Math.min(
		perCharDelayMs,
		Math.max(8, (durationMs * 0.7) / totalChars),
	);
	return (
		<span style={style} className="anim-handwriting-wrap">
			{chars.map((ch, i) => (
				<span
					key={i}
					style={{
						display: "inline-block",
						whiteSpace: ch === " " ? "pre" : "normal",
						animation: `anim-handwriting ${durationMs}ms ease-out ${i * step}ms both`,
					}}
				>
					{ch}
				</span>
			))}
		</span>
	);
};

export default HandwritingText;
