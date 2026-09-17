/**
 * audio/audio-engine.ts
 *
 * Single AudioWorklet + shared clock for zero-drift audio playback.
 *
 * Problems solved:
 *   - Multiple <audio> elements drift apart on segment handoff
 *   - Audio and video go out of sync during long playback
 *   - Segment boundaries cause audio glitches
 *
 * Solution:
 *   - Extract PCM once per asset → store in OPFS as Float32Array
 *   - AudioWorkletNode reads from shared buffer, syncs to global clock
 *   - Single AudioContext drives all audio — no drift possible
 *   - Playback controlled by a single global playhead time
 *
 * The AudioWorklet reads PCM data from SharedArrayBuffer and mixes
 * all active audio clips at the current playhead position.  The main
 * thread sends seek/play/pause messages, and the worklet handles all
 * sample-accurate timing.
 */

import { opfsStorage } from "../render/preview-cache/opfs-storage";
import { dbg } from "../utils/debug-logger";
import {
  compileClipEffects,
  type AppliedEffectLike,
  type EffectCompileError,
} from "./graph/clip-effects";
import type { CompiledAudioChain } from "./graph/types";

// ---- Types ----

export interface AudioAsset {
  id: string;
  buffer: AudioBuffer;
  /** Float32Array samples stored in OPFS for persistence */
  opfsPath: string;
  duration: number;
  sampleRate: number;
}

export interface AudioClip {
  assetId: string;
  /** Timeline position where this clip starts (ms) */
  startMs: number;
  /** Timeline position where this clip ends (ms) */
  endMs: number;
  /** Source trim offset (ms) */
  trimFromMs: number;
  /** Volume multiplier (0-1) */
  volume: number;
  /** Whether this clip is muted */
  muted: boolean;
}

export interface AudioEngineState {
  playing: boolean;
  currentTimeMs: number;
  duration: number;
  clips: AudioClip[];
  volume: number;
  muted: boolean;
}

// ---- AudioWorklet Processor ----

const WORKLET_PROCESSOR_CODE = `
/**
 * AudioWorkletProcessor for mixing audio clips.
 *
 * Receives PCM data from main thread and mixes all active clips
 * at the current playhead position.  Uses SharedArrayBuffer for
 * zero-copy communication when available.
 */

class MixProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.playheadMs = 0;
    this.clips = [];
    this.buffers = new Map();
    this.volume = 1;
    this.muted = false;
    this.playing = false;
    this.sampleRate = sampleRate;

    this.port.onmessage = (e) => {
      const { type, ...data } = e.data;
      switch (type) {
        case 'seek':
          this.playheadMs = data.timeMs;
          break;
        case 'clips':
          this.clips = data.clips;
          break;
        case 'buffer':
          this.buffers.set(data.assetId, data.samples);
          break;
        case 'volume':
          this.volume = data.volume;
          this.muted = data.muted;
          break;
        case 'play':
          this.playing = true;
          break;
        case 'pause':
          this.playing = false;
          break;
      }
    };
  }

  process(inputs, outputs, parameters) {
    const output = outputs[0];
    if (!output || output.length === 0) return true;

    const channelCount = output.length;
    const frameCount = output[0].length;

    // Clear output buffers.
    for (let ch = 0; ch < channelCount; ch++) {
      output[ch].fill(0);
    }

    if (!this.playing || this.muted) {
      this.playheadMs += (frameCount / this.sampleRate) * 1000;
      return true;
    }

    const stepMs = (frameCount / this.sampleRate) * 1000;
    const startMs = this.playheadMs;
    const endMs = startMs + stepMs;

    // Mix each active clip.
    for (const clip of this.clips) {
      if (clip.muted) continue;
      if (clip.endMs <= startMs || clip.startMs >= endMs) continue;

      const buffer = this.buffers.get(clip.assetId);
      if (!buffer) continue;

      // Calculate the overlap between the clip and this render quantum.
      const clipStart = Math.max(startMs, clip.startMs);
      const clipEnd = Math.min(endMs, clip.endMs);
      const clipStartInFrame = (clipStart - startMs) / stepMs;
      const clipEndInFrame = (clipEnd - startMs) / stepMs;

      // Source position in the audio buffer.
      const srcStartMs = clip.trimFromMs + (clipStart - clip.startMs);
      const srcStartSample = Math.floor((srcStartMs / 1000) * this.sampleRate);

      const framesToMix = Math.ceil((clipEndInFrame - clipStartInFrame) * frameCount);
      const startFrame = Math.floor(clipStartInFrame * frameCount);

      for (let i = 0; i < framesToMix && (startFrame + i) < frameCount; i++) {
        const srcSample = srcStartSample + i;
        if (srcSample >= buffer.length) break;

        for (let ch = 0; ch < channelCount; ch++) {
          const srcChannel = buffer[ch % buffer.length] || buffer[0];
          output[ch][startFrame + i] += srcChannel[srcSample] * clip.volume * this.volume;
        }
      }
    }

    this.playheadMs = endMs;
    return true;
  }
}

registerProcessor('mix-processor', MixProcessor);
`;

// ---- Audio Engine ----

export class ConformedAudioEngine {
  private audioContext: AudioContext | null = null;
  private worklet: AudioWorkletNode | null = null;
  private assets: Map<string, AudioAsset> = new Map();
  private clips: AudioClip[] = [];
  private volume = 1;
  private muted = false;
  private playing = false;
  private currentTimeMs = 0;
  private duration = 0;
  private initPromise: Promise<void> | null = null;
  private workletBlobUrl: string | null = null;

  // ── Effect rack (preview) ────────────────────────────────────────────────
  // Master-insert chain between the mix worklet and the destination, compiled
  // by the SAME compileClipEffects() the export renderer uses. Failure
  // fallback contract: a failed recompile keeps the LAST VALID chain (or the
  // direct worklet→destination path) — audio NEVER goes silent because an
  // effect failed to build. Errors are surfaced via onFxError().
  private masterChain: CompiledAudioChain | null = null;
  private currentRack: AppliedEffectLike[] | null = null;
  private rackSeq = 0;
  private fxErrorListeners = new Set<(errors: EffectCompileError[]) => void>();

  // Status listeners
  private stateListeners = new Set<(state: AudioEngineState) => void>();

  /**
   * Initialize the audio engine.  Creates AudioContext and loads
   * the AudioWorklet processor.
   */
  async init(): Promise<void> {
    if (this.initPromise) return this.initPromise;
    this.initPromise = this._init();
    return this.initPromise;
  }

  private async _init(): Promise<void> {
    if (typeof AudioContext === "undefined") {
      dbg("audio", "AudioContext not available");
      return;
    }

    try {
      this.audioContext = new AudioContext({
        latencyHint: "interactive",
        sampleRate: 48000,
      });

      // Create worklet processor from inline code.
      const blob = new Blob([WORKLET_PROCESSOR_CODE], {
        type: "application/javascript",
      });
      this.workletBlobUrl = URL.createObjectURL(blob);

      await this.audioContext.audioWorklet.addModule(this.workletBlobUrl);

      this.worklet = new AudioWorkletNode(this.audioContext, "mix-processor", {
        numberOfInputs: 0,
        numberOfOutputs: 1,
        outputChannelCount: [2],
      });

      // Connect to destination.
      this.worklet.connect(this.audioContext.destination);

      dbg("audio", "ConformedAudioEngine initialized", {
        sampleRate: this.audioContext.sampleRate,
        state: this.audioContext.state,
      });
    } catch (error) {
      dbg("audio", "Failed to initialize audio engine", {
        error: error instanceof Error ? error.message : String(error),
      });
    }
  }

  /**
   * Load an audio asset.  Decodes the audio data and stores it
   * in memory and OPFS for persistence.
   */
  async loadAsset(
    assetId: string,
    arrayBuffer: ArrayBuffer,
  ): Promise<void> {
    if (!this.audioContext) {
      await this.init();
    }
    if (!this.audioContext) {
      throw new Error("AudioContext not available");
    }

    // Decode the audio data.
    const audioBuffer = await this.audioContext.decodeAudioData(arrayBuffer);

    // Store in memory.
    const opfsPath = `audio-${assetId}.pcm`;
    const asset: AudioAsset = {
      id: assetId,
      buffer: audioBuffer,
      opfsPath,
      duration: audioBuffer.duration * 1000,
      sampleRate: audioBuffer.sampleRate,
    };
    this.assets.set(assetId, asset);

    // Store Float32Array in OPFS for persistence.
    const samples = audioBuffer.getChannelData(0);
    const blob = new Blob([samples.buffer], { type: "application/octet-stream" });
    await opfsStorage.writeBlob(opfsPath, blob, "audio");

    // Send buffer to worklet.
    this.sendBufferToWorklet(assetId, audioBuffer);

    dbg("audio", "loadAsset", {
      assetId,
      duration: asset.duration.toFixed(0),
      sampleRate: asset.sampleRate,
    });
  }

  /**
   * Load an asset from OPFS (persistence across sessions).
   */
  async loadAssetFromOPFS(
    assetId: string,
    sampleRate: number,
    length: number,
    channels: number,
  ): Promise<void> {
    const opfsPath = `audio-${assetId}.pcm`;
    const blob = await opfsStorage.readBlob(opfsPath, "audio");
    if (!blob) {
      dbg("audio", "loadAssetFromOPFS: not found", { assetId });
      return;
    }

    const arrayBuffer = await blob.arrayBuffer();
    const samples = new Float32Array(arrayBuffer);

    // Reconstruct AudioBuffer from raw samples.
    if (!this.audioContext) await this.init();
    if (!this.audioContext) throw new Error("AudioContext not available");

    const audioBuffer = this.audioContext.createBuffer(
      channels,
      length,
      sampleRate,
    );
    // Copy samples to first channel (mono → stereo duplication).
    const channelData = audioBuffer.getChannelData(0);
    channelData.set(samples);
    if (channels > 1) {
      const ch2 = audioBuffer.getChannelData(1);
      ch2.set(samples);
    }

    const asset: AudioAsset = {
      id: assetId,
      buffer: audioBuffer,
      opfsPath,
      duration: (length / sampleRate) * 1000,
      sampleRate,
    };
    this.assets.set(assetId, asset);
    this.sendBufferToWorklet(assetId, audioBuffer);

    dbg("audio", "loadAssetFromOPFS", { assetId, duration: asset.duration.toFixed(0) });
  }

  private sendBufferToWorklet(assetId: string, buffer: AudioBuffer): void {
    if (!this.worklet) return;

    // Transfer channel data to worklet.
    const channels: Float32Array[] = [];
    for (let ch = 0; ch < buffer.numberOfChannels; ch++) {
      channels.push(new Float32Array(buffer.getChannelData(ch)));
    }

    this.worklet.port.postMessage({
      type: "buffer",
      assetId,
      samples: channels,
    });
  }

  /**
   * Set the audio clips that should be playing.
   */
  setClips(clips: AudioClip[]): void {
    this.clips = clips;
    this.worklet?.port.postMessage({ type: "clips", clips });
    this.emitState();
  }

  /**
   * Set the global playhead position.
   */
  setPlayhead(timeMs: number): void {
    this.currentTimeMs = timeMs;
    this.worklet?.port.postMessage({ type: "seek", timeMs });
    this.emitState();
  }

  /**
   * Set the global volume.
   */
  setVolume(volume: number): void {
    this.volume = volume;
    this.worklet?.port.postMessage({
      type: "volume",
      volume,
      muted: this.muted,
    });
    this.emitState();
  }

  /**
   * Set the mute state.
   */
  setMuted(muted: boolean): void {
    this.muted = muted;
    this.worklet?.port.postMessage({
      type: "volume",
      volume: this.volume,
      muted,
    });
    this.emitState();
  }

  /**
   * Set the master effect rack (the active clip's appliedEffects).
   * Compiles through compileClipEffects — identical to the export path.
   *
   * Fallback contract (never silence):
   *   - success → swap in the new chain, dispose the old one
   *   - total failure → keep the previous valid chain and report errors
   *   - null/empty rack → direct worklet→destination
   */
  async setPreviewRack(effects: AppliedEffectLike[] | null): Promise<void> {
    this.currentRack = effects;
    const seq = ++this.rackSeq;
    if (!this.audioContext || !this.worklet) await this.init();
    if (!this.audioContext || !this.worklet) return;

    const dest = this.audioContext.destination;
    let next: CompiledAudioChain | null = null;
    let errors: EffectCompileError[] = [];

    if (effects && effects.length > 0) {
      try {
        const fx = await compileClipEffects(this.audioContext, effects);
        next = fx.chain;
        errors = fx.errors;
        if (fx.errors.length) dbg("audio", "rack partial failures", { errors: fx.errors });
      } catch (e) {
        // Total compile failure — keep last valid chain, never silence.
        dbg("audio", "rack compile failed; keeping previous state", {
          error: e instanceof Error ? e.message : String(e),
        });
        this.emitFxErrors([
          { kind: "rack", effectId: "rack", message: e instanceof Error ? e.message : String(e) },
        ]);
        return;
      }
    }

    // A newer setPreviewRack call superseded this one — drop our result.
    if (seq !== this.rackSeq) {
      next?.dispose();
      return;
    }

    try { this.worklet.disconnect(); } catch { /* first wiring */ }
    this.masterChain?.dispose();
    this.masterChain = next;
    if (next) {
      this.worklet.connect(next.input);
      next.output.connect(dest);
    } else {
      this.worklet.connect(dest);
    }
    if (errors.length) this.emitFxErrors(errors);
  }

  /** Subscribe to effect-compile problems for UI surfacing. */
  onFxError(listener: (errors: EffectCompileError[]) => void): () => void {
    this.fxErrorListeners.add(listener);
    return () => this.fxErrorListeners.delete(listener);
  }

  private emitFxErrors(errors: EffectCompileError[]): void {
    for (const l of this.fxErrorListeners) {
      try { l(errors); } catch (e) { console.error("[audio] fx error listener", e); }
    }
  }

  /**
   * Start playback.
   */
  play(): void {
    if (this.audioContext?.state === "suspended") {
      this.audioContext.resume();
    }
    this.playing = true;
    this.worklet?.port.postMessage({ type: "play" });
    this.emitState();
  }

  /**
   * Pause playback.
   */
  pause(): void {
    this.playing = false;
    this.worklet?.port.postMessage({ type: "pause" });
    this.emitState();
  }

  /**
   * Get current state.
   */
  getState(): AudioEngineState {
    return {
      playing: this.playing,
      currentTimeMs: this.currentTimeMs,
      duration: this.duration,
      clips: this.clips,
      volume: this.volume,
      muted: this.muted,
    };
  }

  /**
   * Subscribe to state changes.
   */
  onStateChange(listener: (state: AudioEngineState) => void): () => void {
    this.stateListeners.add(listener);
    return () => this.stateListeners.delete(listener);
  }

  private emitState(): void {
    const state = this.getState();
    for (const l of this.stateListeners) {
      try { l(state); } catch (e) { console.error("[audio] state listener", e); }
    }
  }

  /**
   * Set the total timeline duration.
   */
  setDuration(durationMs: number): void {
    this.duration = durationMs;
    this.emitState();
  }

  /**
   * Get all loaded asset IDs.
   */
  getLoadedAssets(): string[] {
    return Array.from(this.assets.keys());
  }

  /**
   * Check if an asset is loaded.
   */
  isAssetLoaded(assetId: string): boolean {
    return this.assets.has(assetId);
  }

  /**
   * Unload an asset.
   */
  async unloadAsset(assetId: string): Promise<void> {
    this.assets.delete(assetId);
    dbg("audio", "unloadAsset", { assetId });
  }

  /**
   * Destroy the engine and release resources.
   */
  async destroy(): Promise<void> {
    this.pause();
    this.masterChain?.dispose();
    this.masterChain = null;
    this.currentRack = null;
    this.fxErrorListeners.clear();
    this.worklet?.disconnect();
    this.worklet = null;

    if (this.workletBlobUrl) {
      URL.revokeObjectURL(this.workletBlobUrl);
      this.workletBlobUrl = null;
    }

    if (this.audioContext) {
      await this.audioContext.close();
      this.audioContext = null;
    }

    this.assets.clear();
    this.clips = [];
    this.stateListeners.clear();
    this.initPromise = null;

    dbg("audio", "destroyed");
  }
}

// ---- Singleton ----

let instance: ConformedAudioEngine | null = null;

export function getAudioEngine(): ConformedAudioEngine {
  if (!instance) {
    instance = new ConformedAudioEngine();
  }
  return instance;
}

export function destroyAudioEngine(): void {
  instance?.destroy();
  instance = null;
}
