"use client";

/**
 * Front-end pre-roll for a recording. The native session knows nothing about
 * countdown: the encoder is launched when the last tick fires, so cancelling
 * before then means no session ever existed.
 */

import { useEffect, useRef, useState } from "react";

export function useRecordingCountdown() {
	const [countdownRemaining, setCountdownRemaining] = useState<number | null>(null);
	const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

	useEffect(
		() => () => {
			if (timer.current) clearTimeout(timer.current);
		},
		[],
	);

	const cancelCountdown = () => {
		if (timer.current) {
			clearTimeout(timer.current);
			timer.current = null;
		}
		setCountdownRemaining(null);
	};

	const startCountdown = (seconds: number, onComplete: () => void) => {
		cancelCountdown();
		let remaining = seconds;
		setCountdownRemaining(remaining);
		const tick = () => {
			remaining -= 1;
			if (remaining <= 0) {
				timer.current = null;
				setCountdownRemaining(null);
				onComplete();
				return;
			}
			setCountdownRemaining(remaining);
			timer.current = setTimeout(tick, 1000);
		};
		timer.current = setTimeout(tick, 1000);
	};

	return { countdownRemaining, cancelCountdown, startCountdown };
}
