/**
 * media/decode/decode-session.ts
 *
 * Reserved seam (interface-only). A DecodeSession abstracts one active decode
 * of a media asset so consumers don't care whether the backend is the browser
 * element, a WebCodecs pipeline, the native runtime, or a transcode proxy.
 *
 * Not implemented in this phase — persistence/registration are. Everything
 * that needs a session today uses the browser <video>/<audio>/<img> path
 * directly. When WebCodecs or native decode lands, it plugs in here without
 * touching the import pipeline.
 */

import type { DecodeStrategy } from "../types";
import type { AssetRef } from "../types";

export type DecodeSessionKind = "video" | "audio" | "image";

export interface DecodeSession {
  readonly kind: DecodeSessionKind;
  readonly strategy: DecodeStrategy;
  /** Content identity of the underlying media, when known. */
  readonly assetRef?: AssetRef;
  /** Release all backing resources (object URLs, decoders, handles). */
  close(): Promise<void>;
}
