/**
 * render/export/audio-renderer.ts — Offline audio mixing
 *
 * Uses OfflineAudioContext for sample-accurate offline rendering
 * of all audio clips in the snapshot.
 *
 * Supports keyframe interpolation for volume and playbackRate.
 * Also supports rendering from SceneIR audio nodes (canonical path).
 */

import type { ExportSnapshot } from "./types";
import type { EvaluatedScene, AudioNode as EvaluatedAudioNode } from "../shared/evaluated-scene";
import type { AudioNode as SceneAudioNode } from "../shared/scene-ir";
import type { AssetProvider } from "../shared/render-context";
import { interpolateKeyframes } from "../shared/preview-evaluation";
import { recordConsumed } from "../shared/export-tracer";
import {
  compileClipEffects,
  computeTailPadding,
  scheduleWithLatency,
} from "../../audio/graph/clip-effects";
import { getAnimatableAutomationParams } from "../../data/audio-effects";
import { resolveEffectLanes } from "../../audio/automation/resolve-automation";
import type { ClipEffectKeyframeTracks } from "../../audio/automation/resolve-automation";

// EXPORT CONTRACT:
//
// Embedded audio exists only during import. After extraction every audio
// waveform is represented as a timeline audio clip, and the originating
// video clip is muted (volume 0).
//
// Therefore export MUST NEVER schedule audio from video clips. Only
// timeline audio clips participate in audio rendering. Treating video
// clips as audio sources here reintroduces duplicate/overlapping audio.
export async function renderAudio(snapshot: ExportSnapshot): Promise<Blob | null> {
  const audioClips = snapshot.clips.filter((c) => c.type === "audio");

  if (audioClips.length === 0) return null;

  const sampleRate = 48000;
  const totalDurationSec = snapshot.durationMs / 1000;
  // Pad render length by effect tails so reverbs/delays ring out past the
  // last clip instead of being chopped mid-decay.
  const tailPadSec = audioClips.reduce(
    (acc, c) => Math.max(acc, computeTailPadding(c.appliedEffects)),
    0
  );
  const totalSamples = Math.ceil((totalDurationSec + tailPadSec) * sampleRate);

  const ctx = new OfflineAudioContext(2, totalSamples, sampleRate);
  const liveChains: { dispose: () => void }[] = [];

  for (const clip of audioClips) {
    const track = snapshot.tracks.find((t) => t.id === clip.trackId);
    if (track?.muted) continue;

    const src = clip.details.src as string;
    if (!src) continue;

    try {
      const response = await fetch(src);
      const arrayBuffer = await response.arrayBuffer();
      const audioBuffer = await ctx.decodeAudioData(arrayBuffer);

      const source = ctx.createBufferSource();
      source.buffer = audioBuffer;

      // Check for playbackRate keyframes
      const keyframes = snapshot.keyframesByClip[clip.id];
      const hasPlaybackRateKeyframes = keyframes?.playbackRate?.keyframes?.length > 0;
      const hasVolumeKeyframes = keyframes?.volume?.keyframes?.length > 0;

      if (hasPlaybackRateKeyframes) {
        // Apply playbackRate keyframes using AudioParam automation
        const playbackRateKeyframes = keyframes.playbackRate.keyframes;
        const startTime = clip.display.from / 1000;

        for (let i = 0; i < playbackRateKeyframes.length; i++) {
          const kf = playbackRateKeyframes[i];
          const time = startTime + kf.time / 1000;
          source.playbackRate.setValueAtTime(Number(kf.value) || 0, time);
        }
        recordConsumed(clip.id, 0, "keyframes", "playbackRate-automation");
      } else {
        source.playbackRate.value = (clip.details.playbackRate as number) ?? 1;
        recordConsumed(clip.id, 0, "keyframes", "playbackRate-static");
      }

      const gain = ctx.createGain();

      if (hasVolumeKeyframes) {
        // Apply volume keyframes using AudioParam automation
        const volumeKeyframes = keyframes.volume.keyframes;
        const startTime = clip.display.from / 1000;

        for (let i = 0; i < volumeKeyframes.length; i++) {
          const kf = volumeKeyframes[i];
          const time = startTime + kf.time / 1000;
          // Volume is 0-100 in clip, convert to 0-1 for gain
          gain.gain.setValueAtTime((Number(kf.value) || 0) / 100, time);
        }
        recordConsumed(clip.id, 0, "keyframes", "volume-automation");
      } else {
        gain.gain.value = ((clip.details.volume as number) ?? 100) / 100;
        recordConsumed(clip.id, 0, "keyframes", "volume-static");
      }

      // ── Effect rack: SAME compiler as preview (compileClipEffects).
      // Per-effect failures degrade to skipping THAT effect only.
      // Automation lanes resolve from the snapshot's canonical
      // `effect.{effectId}.{param}` tracks (contract §4); context time IS
      // timeline time offline, so lanes schedule at absolute clip positions.
      const kfTracks = snapshot.keyframesByClip[clip.id] as unknown as
        | ClipEffectKeyframeTracks
        | undefined;
      const lanesByEffectId = new Map<string, ReturnType<typeof resolveEffectLanes>>();
      for (const fx of clip.appliedEffects ?? []) {
        const modes = getAnimatableAutomationParams(fx.kind);
        const paramKeys = Object.keys(modes);
        if (paramKeys.length === 0) continue;
        const lanes = resolveEffectLanes(kfTracks, fx.id, paramKeys, "audioParam", fx.params as Record<string, unknown>);
        if (lanes.length > 0) lanesByEffectId.set(fx.id, lanes);
      }
      const fxResult = await compileClipEffects(ctx, clip.appliedEffects, {
        sourceBuffer: audioBuffer,
        lanesByEffectId,
        clipStartMs: clip.display.from,
        anchorLocalMs: 0,
        scheduling: "offline",
      });
      for (const err of fxResult.errors) {
        console.warn(`[audio-export] Effect "${err.kind}" skipped on clip ${clip.id}: ${err.message}`);
      }
      let latencySec = 0;
      if (fxResult.chain) {
        gain.connect(fxResult.chain.input);
        fxResult.chain.output.connect(ctx.destination);
        liveChains.push(fxResult.chain);
        latencySec = fxResult.latencySamples / ctx.sampleRate;
      } else {
        gain.connect(ctx.destination);
      }

      const startSec = clip.display.from / 1000;
      const trimOffset = clip.trim.from / 1000;
      // Duration is buffer time; without it the source plays to EOF, bleeding
      // past the clip's display window and overlapping later clips.
      const durationSec = (clip.trim.to - clip.trim.from) / 1000;
      scheduleWithLatency(source, startSec, trimOffset, durationSec, latencySec);
    } catch (e) {
      console.warn(`Failed to load audio for clip ${clip.id}:`, e);
    }
  }

  const rendered = await ctx.startRendering();
  for (const c of liveChains) c.dispose();
  return audioBufferToWav(rendered);
}

function audioBufferToWav(buffer: AudioBuffer): Blob {
  const numChannels = buffer.numberOfChannels;
  const sampleRate = buffer.sampleRate;
  const bitDepth = 16;

  const samples = interleave(buffer);

  const dataLength = samples.length * 2;
  const headerLength = 44;
  const arrayBuffer = new ArrayBuffer(headerLength + dataLength);
  const view = new DataView(arrayBuffer);

  writeWavHeader(view, numChannels, sampleRate, bitDepth, dataLength);

  let offset = 44;
  for (let i = 0; i < samples.length; i++) {
    const s = Math.max(-1, Math.min(1, samples[i]));
    view.setInt16(offset, s < 0 ? s * 0x8000 : s * 0x7fff, true);
    offset += 2;
  }

  return new Blob([arrayBuffer], { type: "audio/wav" });
}

function interleave(buffer: AudioBuffer): Float32Array {
  const numChannels = buffer.numberOfChannels;
  const length = buffer.length;
  const result = new Float32Array(length * numChannels);

  for (let ch = 0; ch < numChannels; ch++) {
    const channelData = buffer.getChannelData(ch);
    for (let i = 0; i < length; i++) {
      result[i * numChannels + ch] = channelData[i];
    }
  }

  return result;
}

function writeWavHeader(
  view: DataView,
  numChannels: number,
  sampleRate: number,
  bitDepth: number,
  dataLength: number
): void {
  const byteRate = sampleRate * numChannels * (bitDepth / 8);
  const blockAlign = numChannels * (bitDepth / 8);

  // "RIFF" chunk
  writeString(view, 0, "RIFF");
  view.setUint32(4, 36 + dataLength, true);
  writeString(view, 8, "WAVE");

  // "fmt " sub-chunk
  writeString(view, 12, "fmt ");
  view.setUint32(16, 16, true); // sub-chunk size
  view.setUint16(20, 1, true); // PCM format
  view.setUint16(22, numChannels, true);
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, byteRate, true);
  view.setUint16(32, blockAlign, true);
  view.setUint16(34, bitDepth, true);

  // "data" sub-chunk
  writeString(view, 36, "data");
  view.setUint32(40, dataLength, true);
}

function writeString(view: DataView, offset: number, str: string): void {
  for (let i = 0; i < str.length; i++) {
    view.setUint8(offset + i, str.charCodeAt(i));
  }
}

// ─── Canonical Path: Render from EvaluatedScene ────────────────────────────

/**
 * Render audio from EvaluatedScene.audioGraph (canonical path).
 * This is the preferred entry point for the unified export pipeline.
 */
export async function renderAudioFromScene(scene: EvaluatedScene): Promise<Blob | null> {
  const audioNodes = scene.audioGraph.nodes;
  if (audioNodes.length === 0) return null;

  const sampleRate = 48000;
  // NOTE: SceneIR audio nodes do not carry effect racks yet — when SceneIR
  // grows an appliedEffects field, this path inherits rack rendering by
  // passing node.appliedEffects into compileClipEffects exactly like
  // renderAudio does. Until then this path renders dry.
  const totalDurationSec = (scene.timeMs + 1000) / 1000; // approximate
  const totalSamples = Math.ceil(totalDurationSec * sampleRate);

  const ctx = new OfflineAudioContext(2, totalSamples, sampleRate);

  for (const node of audioNodes) {
    if (!node.src) continue;

    try {
      const response = await fetch(node.src);
      const arrayBuffer = await response.arrayBuffer();
      const audioBuffer = await ctx.decodeAudioData(arrayBuffer);

      const source = ctx.createBufferSource();
      source.buffer = audioBuffer;
      source.playbackRate.value = node.playbackRate;

      const gain = ctx.createGain();
      gain.gain.value = node.volume;

      // Apply fades
      if (node.fadeInMs > 0) {
        gain.gain.setValueAtTime(0, node.startMs / 1000);
        gain.gain.linearRampToValueAtTime(node.volume, (node.startMs + node.fadeInMs) / 1000);
      }

      if (node.fadeOutMs > 0) {
        const fadeOutStart = (node.trimToMs - node.fadeOutMs) / 1000;
        gain.gain.setValueAtTime(node.volume, fadeOutStart);
        gain.gain.linearRampToValueAtTime(0, node.trimToMs / 1000);
      }

      source.connect(gain).connect(ctx.destination);

      const startSec = node.startMs / 1000;
      const trimOffset = node.trimFromMs / 1000;
      const durationSec = (node.trimToMs - node.trimFromMs) / 1000;
      source.start(startSec, trimOffset, durationSec);
    } catch (e) {
      console.warn(`Failed to load audio for node ${node.id}:`, e);
    }
  }

  const rendered = await ctx.startRendering();
  return audioBufferToWav(rendered);
}

// ─── New Pipeline: Render from SceneIR AudioNodes ─────────────────────────

/**
 * Render audio from SceneIR AudioNodes using AssetProvider (canonical path).
 * This is the entry point for the unified export pipeline.
 */
export async function renderAudioFromNodes(
  audioNodes: readonly SceneAudioNode[],
  assetProvider: AssetProvider,
  durationMs: number,
): Promise<Blob | null> {
  if (audioNodes.length === 0) return null;

  const sampleRate = 48000;
  const totalDurationSec = durationMs / 1000;
  // NOTE: SceneIR audio nodes do not carry effect racks yet (see
  // renderAudioFromScene) — this path renders dry until SceneIR grows
  // appliedEffects, then routes through compileClipEffects like renderAudio.
  const totalSamples = Math.ceil(totalDurationSec * sampleRate);

  const ctx = new OfflineAudioContext(2, totalSamples, sampleRate);

  for (const node of audioNodes) {
    if (!node.src) continue;

    try {
      const audioBuffer = await assetProvider.getAudioBuffer(node.src);
      if (!audioBuffer) continue;

      const source = ctx.createBufferSource();
      source.buffer = audioBuffer;
      source.playbackRate.value = node.tracks.playbackRate.staticValue;

      const gain = ctx.createGain();
      gain.gain.value = node.tracks.volume.staticValue;

      // Apply fades
      if (node.fadeInMs > 0) {
        gain.gain.setValueAtTime(0, node.startMs / 1000);
        gain.gain.linearRampToValueAtTime(
          node.tracks.volume.staticValue,
          (node.startMs + node.fadeInMs) / 1000,
        );
      }

      if (node.fadeOutMs > 0) {
        const fadeOutStart = (node.trimToMs - node.fadeOutMs) / 1000;
        gain.gain.setValueAtTime(node.tracks.volume.staticValue, fadeOutStart);
        gain.gain.linearRampToValueAtTime(0, node.trimToMs / 1000);
      }

      source.connect(gain).connect(ctx.destination);

      const startSec = node.startMs / 1000;
      const trimOffset = node.trimFromMs / 1000;
      const durationSec = (node.trimToMs - node.trimFromMs) / 1000;
      source.start(startSec, trimOffset, durationSec);
    } catch (e) {
      console.warn(`Failed to load audio for node ${node.id}:`, e);
    }
  }

  const rendered = await ctx.startRendering();
  return audioBufferToWav(rendered);
}
