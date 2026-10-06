/**
 * media/detect/accept.ts
 *
 * The `accept` attribute used by every file picker in the editor.
 *
 * This was previously the literal string `"video/*,image/*,audio/*"` copied
 * into five different components. Two problems with that:
 *
 * 1. **It is a copy.** Adding a format meant finding all five sites, and the
 *    sites had already drifted: the AI tool default and the media toolbar were
 *    not guaranteed to agree with the project panel.
 * 2. **MIME wildcards are not enough.** A `video/*` filter matches by MIME
 *    type, and several formats in the registry are typed `application/*` by
 *    every OS and browser — `.mxf` is `application/mxf`, `.f4v` is variously
 *    `video/mp4` or `application/mp4`, `.bwf` is `audio/wav` but `.pcm` is
 *    `audio/L16` on some platforms and `audio/x-pcm` on others. Those files were
 *    invisible in the OS file dialog even though the editor opens them.
 *
 * So the value is the union of the three wildcards and an explicit extension
 * list covering the whole registry. The wildcards stay because they are what
 * makes a *newly installed codec* selectable without a code change; the
 * extension list is what makes today's registry complete.
 *
 * This affects only what the OS dialog offers. It is not a decode gate: the
 * native decoder decides what actually opens, by content.
 */

import { allSupportedExtensions, MEDIA_EXTENSIONS } from "./extension-tables";

/**
 * Every media extension, dotted, de-duplicated.
 *
 * Dotted because that is the form `accept` and the `File System Access API`
 * both want. The wildcards are kept alongside it because they are what makes a
 * format selectable without a code change.
 */
const DOTTED_MEDIA_EXTENSIONS: string[] = Array.from(
  new Set(
    [...MEDIA_EXTENSIONS.video, ...MEDIA_EXTENSIONS.audio, ...MEDIA_EXTENSIONS.image].map(
      (ext) => `.${ext}`,
    ),
  ),
);

/** The `accept` value. Wildcards first so an OS-native filter keeps priority. */
export const MEDIA_ACCEPT = [
  "video/*",
  "image/*",
  "audio/*",
  ...DOTTED_MEDIA_EXTENSIONS,
].join(",");

/** Explicit per-format accept map, for pickers that need one description each. */
export const MEDIA_ACCEPT_BY_KIND = {
  video: `video/*,${MEDIA_EXTENSIONS.video.join(",")}`,
  image: `image/*,${MEDIA_EXTENSIONS.image.join(",")}`,
  audio: `audio/*,${MEDIA_EXTENSIONS.audio.join(",")}`,
} as const;

export type MediaAcceptKind = keyof typeof MEDIA_ACCEPT_BY_KIND;

/**
 * Resolve an explicit MIME + extension accept map from the registry.
 *
 * Used by the AI pickers, which hand a structured accept to a helper rather
 * than a raw string, and which previously hardcoded `{ "video/mp4": [".mp4"] }`
 * — which offered exactly one format when the editor supports dozens.
 */
export function acceptMapFor(kinds: readonly MediaAcceptKind[]): Record<string, string[]> {
  const out: Record<string, string[]> = {};
  for (const kind of kinds) {
    const mimeWildcard =
      kind === "video" ? "video/*" : kind === "image" ? "image/*" : "audio/*";
    out[mimeWildcard] = [...MEDIA_EXTENSIONS[kind]];
  }
  return out;
}

/** How many formats the editor offers, for a diagnostics readout. */
export function supportedFormatCount(): number {
  return allSupportedExtensions().length;
}