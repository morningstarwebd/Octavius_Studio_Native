// Split module entry point (mechanical restructure — public API unchanged).
/**
 * Audio tool suite — exposes the production audio DSP library
 * (data/audio-effects.ts: 22 production kinds) that was previously
 * unreachable by the agent, plus fades, loudness normalization and a
 * real ducking recipe built on the keyframe engine.
 */
export { buildAudioTools } from "./part_02";
