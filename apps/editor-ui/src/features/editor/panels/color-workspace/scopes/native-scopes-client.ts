/**
 * native-scopes-client.ts
 *
 * Bridge client over `octavius_compute_scopes` native command.
 * Fetches pre-computed Rec.709 ScopeData directly from Rust engine without
 * transferring heavy base64 video frame buffers to JavaScript.
 */

import { invokeNative } from "../../../bridge/native-invoke";
import type { ScopeData } from "../../video-scopes/compute-scopes";

export interface NativeScopeResponse {
  sequence: number;
  revision: number;
  waveform: number[];
  rgbParade: [number[], number[], number[]];
  histogram: [number[], number[], number[], number[]];
  vectorscopeU: number[];
  vectorscopeV: number[];
  vectorscopeLength: number;
}

export async function fetchNativeScopes(): Promise<{
  data: ScopeData | null;
  sequence: number | null;
}> {
  try {
    const p = invokeNative<NativeScopeResponse>("octavius_compute_scopes", undefined, {
      timeoutMs: 500, // Bound so it never hangs UI
    });
    if (!p) return { data: null, sequence: null };
    const res = await p;
    if (!res || !res.waveform || res.waveform.length === 0) {
      return { data: null, sequence: null };
    }

    const scopeData: ScopeData = {
      waveform: new Uint16Array(res.waveform),
      rgbParade: [
        new Uint16Array(res.rgbParade[0]),
        new Uint16Array(res.rgbParade[1]),
        new Uint16Array(res.rgbParade[2]),
      ],
      histogram: [
        new Uint32Array(res.histogram[0]),
        new Uint32Array(res.histogram[1]),
        new Uint32Array(res.histogram[2]),
        new Uint32Array(res.histogram[3]),
      ],
      vectorscopeU: new Float32Array(res.vectorscopeU),
      vectorscopeV: new Float32Array(res.vectorscopeV),
      vectorscopeLength: res.vectorscopeLength,
    };

    return { data: scopeData, sequence: res.sequence };
  } catch {
    return { data: null, sequence: null };
  }
}
