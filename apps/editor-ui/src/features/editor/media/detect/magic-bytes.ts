/**
 * media/detect/magic-bytes.ts
 *
 * Container detection by signature (magic bytes). This is a fast, reliable
 * first-pass classification that does not trust file extensions. Detection is
 * a hint — the deep probe (MediaInfo) is authoritative.
 */

import type { MediaContainerId } from "../types";
import type { MediaKind } from "../kinds";

export type DetectionConfidence = "exact" | "estimated" | "inferred" | "unknown";

export interface ContainerDetection {
  container: MediaContainerId;
  confidence: DetectionConfidence;
  signature?: string;
  /**
   * The kind the FILE NAME suggested, when the name was what decided the
   * container.
   *
   * Optional because magic-byte detection cannot supply it: a signature tells
   * you the container, not whether it holds pictures or samples. Callers derive
   * the timeline track family from the kind, so this is load-bearing for the
   * containers that hold both — `.m4a` and an audio-only `.mkv` are the same
   * container as their video counterparts.
   */
  kind?: MediaKind;
}

const hasBytes = (bytes: Uint8Array, offset: number, expected: number[]): boolean => {
  if (offset < 0 || offset + expected.length > bytes.length) return false;
  for (let i = 0; i < expected.length; i++) {
    if (bytes[offset + i] !== expected[i]) return false;
  }
  return true;
};

const asciiAt = (bytes: Uint8Array, offset: number, length: number): string => {
  let out = "";
  for (let i = 0; i < length; i++) {
    const b = bytes[offset + i];
    if (b === undefined) break;
    if (b < 32 || b > 126) break;
    out += String.fromCharCode(b);
  }
  return out;
};

/** ASF/WMV/WMA GUID: 30 26 B2 75 8E 66 CF 11 A6 D9 00 AA 00 62 CE 6C */
const ASF_GUID = [0x30, 0x26, 0xb2, 0x75, 0x8e, 0x66, 0xcf, 0x11, 0xa6, 0xd9, 0x00, 0xaa, 0x00, 0x62, 0xce, 0x6c];

const MPEG_TS_SYNC = 0x47;

function looksLikeMpegTs(bytes: Uint8Array): boolean {
  const maxProbe = Math.min(188 * 8, bytes.length - 188);
  for (let start = 0; start <= maxProbe; start++) {
    if (bytes[start] !== MPEG_TS_SYNC) continue;
    const pos = start + 188;
    if (pos >= bytes.length || bytes[pos] !== MPEG_TS_SYNC) continue;
    if (pos + 188 < bytes.length && bytes[pos + 188] === MPEG_TS_SYNC) {
      return true;
    }
  }
  return false;
}

function looksLikeApng(bytes: Uint8Array): boolean {
  if (!hasBytes(bytes, 0, [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])) return false;
  const searchLen = Math.min(bytes.length, 64);
  for (let i = 8; i <= searchLen - 4; i++) {
    if (asciiAt(bytes, i, 4) === "acTL") return true;
  }
  return false;
}

/**
 * WebM markers live in the printable EBML DocType string, which begins only
 * after the 0x1A45DFA3 magic and a few size bytes — so scan the printable
 * window instead of assuming ASCII starts at offset 0.
 */
function hasWebmMarker(bytes: Uint8Array): boolean {
  const limit = Math.min(bytes.length, 128);
  for (let i = 4; i <= limit - 4; i++) {
    const b = bytes[i];
    if (b === undefined) break;
    if (b < 32 || b > 126) continue;
    if (asciiAt(bytes, i, 4) === "webm") return true;
  }
  return false;
}

/**
 * Detect the container from raw leading bytes of a file.
 * Pass at least the first 4 KB for best results.
 */
export function detectContainer(bytes: Uint8Array): ContainerDetection {
  if (!bytes || bytes.length === 0) {
    return { container: "unknown", confidence: "unknown" };
  }

  // ISO Base Media (MP4/MOV/M4V/M4A/3GP/AVIF/HEIF)
  //
  // The major brand is the only thing that separates this family, and it was
  // read but then thrown away for everything outside MOV and the M4* set — so a
  // 3GPP, AVIF or HEIC file with a correct content and a wrong or absent name
  // was reported as `mp4`. Every brand that matters now resolves.
  if (asciiAt(bytes, 4, 4) === "ftyp") {
    const brand = asciiAt(bytes, 8, 4);
    if (brand === "qt  ") {
      return { container: "mov", confidence: "exact", signature: "ftyp/qt  " };
    }
    if (brand.startsWith("3gp") || brand.startsWith("3g2") || brand === "3gp4" || brand === "3g2a") {
      return { container: "3gp", confidence: "exact", signature: `ftyp/${brand}` };
    }
    if (brand === "avif" || brand === "avis") {
      return { container: "avif", confidence: "exact", signature: `ftyp/${brand}` };
    }
    if (brand === "heic" || brand === "heix" || brand === "mif1" || brand === "msf1") {
      return { container: "heic", confidence: "exact", signature: `ftyp/${brand}` };
    }
    if (["M4V", "M4A", "M4P", "M4B", "m4v ", "m4a "].includes(brand)) {
      return { container: "mp4", confidence: "exact", signature: brand };
    }
    return { container: "mp4", confidence: "exact", signature: `ftyp/${brand}` };
  }

  // JPEG XL is a raw codestream, not an ISO-BMFF container.
  if (hasBytes(bytes, 0, [0xff, 0x0a]) || hasBytes(bytes, 0, [0x00, 0x00, 0x00, 0x0c, 0x4a, 0x58, 0x4c, 0x20])) {
    return { container: "jxl", confidence: "exact", signature: "jxl" };
  }

  // RIFF family: WAV / AVI / WebP
  if (asciiAt(bytes, 0, 4) === "RIFF") {
    const type = asciiAt(bytes, 8, 4);
    if (type === "WAVE") return { container: "wav", confidence: "exact", signature: "RIFF/WAVE" };
    if (type === "AVI ") return { container: "avi", confidence: "exact", signature: "RIFF/AVI" };
    if (type === "WEBP") return { container: "webp", confidence: "exact", signature: "RIFF/WEBP" };
    return { container: "unknown", confidence: "inferred", signature: "RIFF" };
  }

  // Matroska family (MKV / WebM)
  if (hasBytes(bytes, 0, [0x1a, 0x45, 0xdf, 0xa3])) {
    if (hasWebmMarker(bytes)) return { container: "webm", confidence: "exact", signature: "matroska/webm" };
    return { container: "mkv", confidence: "exact", signature: "matroska" };
  }

  // Ogg
  //
  // Theora names itself in the first packet header, which is what separates an
  // `.ogv` from a Vorbis or Opus `.ogg`. Reporting every `OggS` as `ogg` meant
  // an Ogg video was classified as audio and routed to an audio track, where it
  // has no audio to play.
  if (asciiAt(bytes, 0, 4) === "OggS") {
    if (hasBytes(bytes, 0, [0x80, 0x74, 0x68, 0x65, 0x6f, 0x72, 0x61])) {
      return { container: "ogv", confidence: "exact", signature: "OggS/theora" };
    }
    return { container: "ogg", confidence: "exact", signature: "OggS" };
  }

  // GIF
  if (asciiAt(bytes, 0, 4) === "GIF8") {
    return { container: "gif", confidence: "exact", signature: "GIF8" };
  }

  // PNG / APNG
  if (hasBytes(bytes, 0, [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])) {
    if (looksLikeApng(bytes)) return { container: "apng", confidence: "exact", signature: "PNG/acTL" };
    return { container: "png", confidence: "exact", signature: "PNG" };
  }

  // JPEG
  if (hasBytes(bytes, 0, [0xff, 0xd8, 0xff])) {
    return { container: "jpeg", confidence: "exact", signature: "FFD8FF" };
  }

  // BMP
  if (asciiAt(bytes, 0, 2) === "BM") {
    return { container: "bmp", confidence: "exact", signature: "BM" };
  }

  // TIFF
  if (hasBytes(bytes, 0, [0x49, 0x49, 0x2a, 0x00]) || hasBytes(bytes, 0, [0x4d, 0x4d, 0x00, 0x2a])) {
    return { container: "tiff", confidence: "exact", signature: "TIFF" };
  }

  // FLV
  if (asciiAt(bytes, 0, 3) === "FLV") {
    return { container: "flv", confidence: "exact", signature: "FLV" };
  }

  // CAF
  if (asciiAt(bytes, 0, 4) === "caff") {
    return { container: "caf", confidence: "exact", signature: "caff" };
  }

  // AIFF / AIFC
  if (asciiAt(bytes, 0, 4) === "FORM") {
    const type = asciiAt(bytes, 8, 4);
    if (type === "AIFF") return { container: "aiff", confidence: "exact", signature: "FORM/AIFF" };
    if (type === "AIFC") return { container: "aifc", confidence: "exact", signature: "FORM/AIFC" };
  }

  // FLAC
  if (asciiAt(bytes, 0, 4) === "fLaC") {
    return { container: "flac", confidence: "exact", signature: "fLaC" };
  }

  // ID3 (MP3 or AAC in ID3)
  if (asciiAt(bytes, 0, 3) === "ID3") {
    return { container: "mp3", confidence: "inferred", signature: "ID3" };
  }

  // ADTS AAC: FF F1 / FF F9. Must precede the MP3 frame-sync heuristic,
  // which the ADTS sync word also satisfies.
  if (hasBytes(bytes, 0, [0xff, 0xf1]) || hasBytes(bytes, 0, [0xff, 0xf9])) {
    return { container: "aac", confidence: "exact", signature: "ADTS" };
  }

  // MPEG audio frame sync (MP3): FF Ex with layer bits set
  if (bytes[0] === 0xff && (bytes[1] & 0xe0) === 0xe0 && (bytes[1] & 0x18) !== 0x08) {
    return { container: "mp3", confidence: "estimated", signature: "0xFFEx" };
  }

  // AC3 / EAC3
  if (hasBytes(bytes, 0, [0x0b, 0x77])) {
    return { container: "ac3", confidence: "exact", signature: "0B77" };
  }

  // MPEG Program Stream / Elementary
  if (hasBytes(bytes, 0, [0x00, 0x00, 0x01, 0xba])) {
    return { container: "mpeg", confidence: "exact", signature: "MPEG-PS" };
  }
  if (hasBytes(bytes, 0, [0x00, 0x00, 0x01, 0xb3])) {
    return { container: "mpeg", confidence: "exact", signature: "MPEG-V" };
  }

  // MPEG Transport Stream
  if (bytes[0] === MPEG_TS_SYNC && looksLikeMpegTs(bytes)) {
    return { container: "mpeg-ts", confidence: "exact", signature: "0x47TS" };
  }

  // MXF
  if (hasBytes(bytes, 0, [0x06, 0x0e, 0x2b, 0x34])) {
    return { container: "mxf", confidence: "exact", signature: "MXF" };
  }

  // ASF / WMV / WMA
  if (hasBytes(bytes, 0, ASF_GUID)) {
    return { container: "asf", confidence: "exact", signature: "ASF-GUID" };
  }

  // DV (DIF) — first block header 1F 07 00 at offset 0
  if (hasBytes(bytes, 0, [0x1f, 0x07, 0x00])) {
    return { container: "dv", confidence: "exact", signature: "DIF" };
  }

  return { container: "unknown", confidence: "unknown" };
}

/** Extract the first chunk of bytes needed for detection. */
export function readHeader(bytes: Uint8Array, size = 4096): Uint8Array {
  return bytes.subarray(0, Math.min(size, bytes.length));
}
