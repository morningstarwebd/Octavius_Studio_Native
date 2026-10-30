/**
 * Damped harmonic oscillator used for cursor and camera smoothing.
 *
 * Implemented from the standard closed-form solution of
 *   m·x'' + c·x' + k·x = 0
 * with the three damping regimes. This is physics, not upstream expression.
 */

import type { CursorSpringTuning } from "./types";

export interface SpringState {
	value: number;
	velocity: number;
	initialized: boolean;
}

export interface SpringConfig {
	stiffness: number;
	damping: number;
	mass: number;
	restDelta?: number;
	restSpeed?: number;
}

export function createSpringState(initialValue = 0): SpringState {
	return { value: initialValue, velocity: 0, initialized: false };
}

export function resetSpringState(
	state: SpringState,
	initialValue?: number,
): void {
	if (typeof initialValue === "number") state.value = initialValue;
	state.velocity = 0;
	state.initialized = false;
}

export function clampDeltaMs(deltaMs: number, fallbackMs = 1000 / 60): number {
	if (!Number.isFinite(deltaMs) || deltaMs <= 0) return fallbackMs;
	return Math.min(80, Math.max(1, deltaMs));
}

function clampMultiplier(value: number | undefined): number {
	if (typeof value !== "number" || !Number.isFinite(value)) return 1;
	return Math.min(3, Math.max(0.25, value));
}

function tune(config: SpringConfig, tuning?: CursorSpringTuning): SpringConfig {
	return {
		...config,
		stiffness: config.stiffness * clampMultiplier(tuning?.stiffnessMultiplier),
		damping: config.damping * clampMultiplier(tuning?.dampingMultiplier),
		mass: config.mass * clampMultiplier(tuning?.massMultiplier),
	};
}

function positionAt(
	t: number,
	target: number,
	initialDelta: number,
	initialVelocity: number,
	dampingRatio: number,
	angularFreq: number,
): number {
	if (dampingRatio < 1) {
		const dampedFreq = angularFreq * Math.sqrt(1 - dampingRatio * dampingRatio);
		const envelope = Math.exp(-dampingRatio * angularFreq * t);
		return (
			target -
			envelope *
				(((initialVelocity + dampingRatio * angularFreq * initialDelta) /
					dampedFreq) *
					Math.sin(dampedFreq * t) +
					initialDelta * Math.cos(dampedFreq * t))
		);
	}

	if (dampingRatio === 1) {
		return (
			target -
			Math.exp(-angularFreq * t) *
				(initialDelta + (initialVelocity + angularFreq * initialDelta) * t)
		);
	}

	const dampedFreq = angularFreq * Math.sqrt(dampingRatio * dampingRatio - 1);
	const envelope = Math.exp(-dampingRatio * angularFreq * t);
	const freqT = Math.min(dampedFreq * t, 300);
	return (
		target -
		(envelope *
			((initialVelocity + dampingRatio * angularFreq * initialDelta) *
				Math.sinh(freqT) +
				dampedFreq * initialDelta * Math.cosh(freqT))) /
			dampedFreq
	);
}

export function stepSpringValue(
	state: SpringState,
	target: number,
	deltaMs: number,
	config: SpringConfig,
): number {
	const safeDeltaMs = clampDeltaMs(deltaMs);

	if (!state.initialized || !Number.isFinite(state.value)) {
		state.value = target;
		state.velocity = 0;
		state.initialized = true;
		return state.value;
	}

	const restDelta = config.restDelta ?? 0.0005;
	const restSpeed = config.restSpeed ?? 0.02;

	if (
		Math.abs(target - state.value) <= restDelta &&
		Math.abs(state.velocity) <= restSpeed
	) {
		state.value = target;
		state.velocity = 0;
		return state.value;
	}

	const angularFreq = Math.sqrt(config.stiffness / config.mass);
	const dampingRatio =
		config.damping / (2 * Math.sqrt(config.stiffness * config.mass));
	const initialDelta = target - state.value;
	const initialVelocity = -state.velocity;
	const tSec = safeDeltaMs / 1000;

	const current = positionAt(
		tSec,
		target,
		initialDelta,
		initialVelocity,
		dampingRatio,
		angularFreq,
	);

	// A moving target can push a non-oscillating spring past the new target.
	// Clamping removes the jelly-like reversal without slowing the approach.
	if (dampingRatio >= 1) {
		const crossed =
			(state.value <= target && current > target) ||
			(state.value >= target && current < target);
		if (crossed) {
			state.value = target;
			state.velocity = 0;
			return state.value;
		}
	}

	const epsilon = 0.0001;
	const ahead = positionAt(
		tSec + epsilon,
		target,
		initialDelta,
		initialVelocity,
		dampingRatio,
		angularFreq,
	);
	const analyticalVelocity = (ahead - current) / epsilon;

	if (
		Math.abs(analyticalVelocity) <= restSpeed &&
		Math.abs(target - current) <= restDelta
	) {
		state.value = target;
		state.velocity = 0;
	} else {
		state.value = current;
		state.velocity = analyticalVelocity;
	}

	return state.value;
}

export function getCursorSpringConfig(
	smoothingFactor: number,
	tuning?: CursorSpringTuning,
): SpringConfig {
	const clamped = Math.min(2, Math.max(0, smoothingFactor));

	if (clamped <= 0) {
		return tune(
			{
				stiffness: 1000,
				damping: 100,
				mass: 1,
				restDelta: 0.0001,
				restSpeed: 0.001,
			},
			tuning,
		);
	}

	if (clamped <= 0.5) {
		const normalized = clamped / 0.5;
		return tune(
			{
				stiffness: (760 - normalized * 420) * 1.12,
				damping: 34 + normalized * 24,
				mass: 0.85 + normalized * 0.55,
				restDelta: 0.0002,
				restSpeed: 0.01,
			},
			tuning,
		);
	}

	const normalized = (clamped - 0.5) / 1.5;
	return tune(
		{
			stiffness: (340 - normalized * 180) * 1.12,
			damping: 58 + normalized * 22,
			mass: 1.35 + normalized * 0.45,
			restDelta: 0.0002,
			restSpeed: 0.01,
		},
		tuning,
	);
}

export function getZoomSpringConfig(
	smoothnessFactor = 0.5,
	tuning?: CursorSpringTuning,
): SpringConfig {
	const clamped = Math.max(0, Math.min(1, smoothnessFactor));
	if (clamped <= 0) {
		return tune(
			{
				stiffness: 1000,
				damping: 100,
				mass: 1,
				restDelta: 0.0001,
				restSpeed: 0.001,
			},
			tuning,
		);
	}
	const scaled = clamped * 2;
	return tune(
		{
			stiffness: 100 / scaled,
			damping: 21,
			mass: scaled,
			restDelta: 0.0005,
			restSpeed: 0.015,
		},
		tuning,
	);
}
