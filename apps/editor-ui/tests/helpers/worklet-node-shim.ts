/**
 * tests/helpers/worklet-node-shim.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * Loads the REAL AudioWorkletProcessor sources (audio/dsp/processors.ts) into
 * plain Node by shimming the three worklet globals they use:
 *
 *   - AudioWorkletProcessor (base class with a fake message port)
 *   - sampleRate (fixed 48 kHz, matching the contract fixtures)
 *   - registerProcessor (collector)
 *
 * This lets Phase 0–1 tests drive `processor.process()` block-by-block exactly
 * as the audio thread would (128-frame blocks, k-rate parameter arrays),
 * without a browser.
 */
import { AUDIO_DSP_PROCESSOR_SOURCE } from "../../src/features/editor/audio/dsp/processors";

export const NODE_SR = 48000;
export const BLOCK = 128;

export interface LoadedProcessors {
  get(name: string): new () => any;
}

let cached: LoadedProcessors | null = null;

export function loadDspProcessors(): LoadedProcessors {
  if (cached) return cached;
  const registry = new Map<string, new () => any>();

  class AudioWorkletProcessor {
    port: {
      onmessage: ((e: { data: any }) => void) | null;
      messages: any[];
      postMessage: (d: any) => void;
    };
    constructor() {
      const messages: any[] = [];
      this.port = {
        onmessage: null,
        messages,
        postMessage: (d: any) => {
          messages.push(d);
        },
      };
    }
  }

  const registerProcessor = (name: string, cls: new () => any) => {
    registry.set(name, cls);
  };

  const fn = new Function(
    "AudioWorkletProcessor",
    "sampleRate",
    "registerProcessor",
    AUDIO_DSP_PROCESSOR_SOURCE
  );
  fn(AudioWorkletProcessor, NODE_SR, registerProcessor);
  cached = { get: (name) => registry.get(name)! };
  return cached;
}

/** Send params through the message port exactly like node-factory does. */
export function sendParams(inst: any, params: Record<string, unknown>): void {
  inst.port.onmessage?.({ data: params });
}

/** Stereo stereo-interleaved-free buffer pair helpers. */
export function makeIo(frames = BLOCK): { inp: Float32Array[]; out: Float32Array[] } {
  return {
    inp: [new Float32Array(frames), new Float32Array(frames)],
    out: [new Float32Array(frames), new Float32Array(frames)],
  };
}

/** Render N blocks through a processor instance; returns the concatenated outputs. */
export function renderBlocks(
  inst: any,
  blocksL: Float32Array[],
  blocksR: Float32Array[],
  parameters: Record<string, Float32Array> = {}
): { l: Float32Array[]; r: Float32Array[] } {
  const outL: Float32Array[] = [];
  const outR: Float32Array[] = [];
  for (let b = 0; b < blocksL.length; b++) {
    const { inp, out } = makeIo(blocksL[b].length);
    inp[0].set(blocksL[b]);
    inp[1].set(blocksR[b]);
    inst.process([inp], [out], parameters);
    outL.push(out[0]);
    outR.push(out[1] ?? out[0]);
  }
  return { l: outL, r: outR };
}

/** Split a continuous signal into BLOCK-sized chunks. */
export function chunk(signal: Float32Array, size = BLOCK): Float32Array[] {
  const chunks: Float32Array[] = [];
  for (let i = 0; i < signal.length; i += size) {
    chunks.push(signal.slice(i, i + size));
  }
  return chunks;
}
