/**
 * media/detect/extension-tables.ts
 *
 * The browser-side mirror of the canonical Rust media registry
 * (`ner_decoder::formats`).
 *
 * ## Why a mirror and not a shared module
 *
 * The registry lives in Rust because the native decoder is the authority on what
 * opens. The editor UI still needs the lists in the browser — to classify a
 * dropped file before the native probe answers, to build a file-picker filter,
 * and to show an icon — so the tables are mirrored here.
 *
 * The mirror is pinned by `media-format-parity.test.ts`, which asserts this file
 * and the Rust `formats.rs` declare exactly the same extensions for every
 * family. That test is the contract: adding a format in Rust without adding it
 * here fails CI, rather than failing silently as a format the UI cannot pick but
 * the decoder can open.
 */

export const VIDEO_EXTENSIONS = [
  "mp4", "m4v", "m4b", "mov", "qt", "3gp", "3g2", "avi", "mkv", "mka", "webm",
  "mpeg", "mpg", "mpe", "m1v", "m2v", "m2ts", "mts", "ts", "mxf", "flv", "f4v",
  "wmv", "asf", "vob", "ogv", "ogm", "dv", "dif", "divx", "y4m", "swf",
  // Professional camera containers. Finding one of these in a folder is a
  // strong hint the footage came off a camera card.
  "r3d", "rwm", "cine", "osq", "gxf", "lxf", "idcin", "idf", "apv", "mvc",
  "cmx",
] as const;

export const AUDIO_EXTENSIONS = [
  "mp3", "wav", "bwf", "pcm", "aac", "m4a", "m4b", "flac", "ogg", "oga", "opus",
  "spx", "aiff", "aif", "aifc", "caf", "wma", "ac3", "eac3", "dts", "dtshd",
  "truehd", "ape", "wv", "mpc", "tta", "au", "snd", "ra", "amr", "awb", "mid",
  "midi", "kar", "mxmf",
] as const;

export const IMAGE_EXTENSIONS = [
  "jpg", "jpeg", "jpe", "jfif", "png", "apng", "webp", "bmp", "dib", "gif", "tif",
  "tiff", "avif", "heic", "heif", "jxl", "svg", "ico", "cur", "pcx", "tga", "icb",
  "vda", "vst", "psb", "psd", "pbm", "pgm", "ppm", "pnm", "pam", "exr", "hdr",
  "dds", "qoi", "farbfeld", "ff", "xpm", "xbm", "wbmp", "cut", "rla", "rle",
  // Camera RAW stills. Almost all are a TIFF container under another name, so
  // ffmpeg's TIFF decoder reads them; CR3 is ISO-BMFF based and needs whatever
  // the local ffmpeg build carries.
  "dng", "cr2", "cr3", "nef", "nrw", "arw", "srf", "srm", "rw2", "orf", "raf",
  "pef", "3fr", "fff", "rwl", "dcr", "kdc", "mrw", "erf", "mef", "mos", "x3f",
  "iiq",
] as const;

export const TEXT_EXTENSIONS = [
  "srt", "vtt", "ass", "ssa", "sbv", "sub", "ttml", "dfxp", "stl", "txt", "json",
  "xml", "xmeml", "fcpxml", "prproj", "edl", "otio", "aae", "html", "htm",
] as const;

export const PROJECT_EXTENSIONS = ["octavius", "octaviusproj"] as const;

export const MEDIA_EXTENSIONS = {
  video: VIDEO_EXTENSIONS,
  audio: AUDIO_EXTENSIONS,
  image: IMAGE_EXTENSIONS,
} as const;

const ALL_FAMILIES = [
  VIDEO_EXTENSIONS,
  AUDIO_EXTENSIONS,
  IMAGE_EXTENSIONS,
  TEXT_EXTENSIONS,
  PROJECT_EXTENSIONS,
] as const;

/** Every extension, de-duplicated, in registry order. */
export function allSupportedExtensions(): string[] {
  const out: string[] = [];
  for (const family of ALL_FAMILIES) {
    for (const ext of family) {
      if (!out.includes(ext)) out.push(ext);
    }
  }
  return out;
}

/**
 * Which family an extension belongs to.
 *
 * The registry checks images first: `gif` is the one entry that a user thinks of
 * as motion but is a picture. The answer changes the icon and the default
 * duration only — a GIF is placed on a video track and opens a frame provider
 * exactly like a video clip, so it is editable with every effect.
 */
export function familyForExtension(ext: string): "video" | "audio" | "image" | "text" | "unknown" {
  const normalized = ext.trim().replace(/^\./, "").toLowerCase();
  if ((IMAGE_EXTENSIONS as readonly string[]).includes(normalized)) return "image";
  if ((AUDIO_EXTENSIONS as readonly string[]).includes(normalized)) return "audio";
  if ((VIDEO_EXTENSIONS as readonly string[]).includes(normalized)) return "video";
  if ((TEXT_EXTENSIONS as readonly string[]).includes(normalized)) return "text";
  return "unknown";
}