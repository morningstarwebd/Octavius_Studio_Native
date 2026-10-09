/**
 * Format-support contract.
 *
 * Run with: node --import tsx --test tests/media-format-support.test.ts
 *
 * This file is the guard on the product requirement that every listed media
 * format be editable exactly like an MP4. It covers the PICKER half of the
 * contract: the extension tables that decide what the file dialog offers, and
 * the classification that sends a file to the right track family. The decode
 * half is native — it is pinned in Rust by `ner_decoder::formats`,
 * `octavius_media::registry` and the `media_ops` import tests.
 *
 * WHAT THIS USED TO COVER
 * -----------------------
 * Before native-only import, this file also asserted the browser decode
 * capability matrix (`CapabilityRegistry` / `resolveDecodeStrategy` /
 * `resolveImportPlan`) and a stream-driven `deriveKind`. Those existed to decide
 * whether the *browser* could open a picked file, or whether it had to be
 * rejected/transcoded. That whole decision belongs to the import pipeline that
 * has now been removed: the webview no longer decodes media, so there is no
 * browser capability to compute and no `blob:` result to classify. Kind now
 * comes from the native import's `ImportResult.kind`, which is ffprobe-derived.
 * The relevant native assertions live in `octavius-app`'s `media_ops` tests.
 *
 * The failure mode it exists to prevent: a format the decoder opens but the UI
 * cannot pick, or routes to the wrong track. None of that is caught by a test
 * that only asks "does the decoder open this".
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, existsSync } from "node:fs";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import {
  VIDEO_EXTENSIONS,
  AUDIO_EXTENSIONS,
  IMAGE_EXTENSIONS,
  TEXT_EXTENSIONS,
  PROJECT_EXTENSIONS,
  allSupportedExtensions,
  familyForExtension,
} from "../src/features/editor/media/detect/extension-tables";
import { MEDIA_ACCEPT, supportedFormatCount } from "../src/features/editor/media/detect/accept";
import { getExtensionHint } from "../src/features/editor/media/detect/extension";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = resolve(HERE, "..", "..", "..");

/**
 * The product requirement's lists, verbatim.
 *
 * These are the formats that MUST be as editable as MP4: every effect, every
 * transition, masks, keyframes, transforms, audio processing.
 */
const REQUIRED_VIDEO = [
  "mp4", "mov", "avi", "mkv", "webm", "mpeg", "mpg", "ts", "mts", "m2ts",
  "mxf", "flv", "f4v", "wmv", "asf", "vob", "ogv", "dv", "dif", "3gp", "m4v",
  // GIF is in the requirement's video list because users think of it as motion.
  // It is classified as a picture and placed on a video track, which opens a
  // frame provider exactly like a video clip — so it is editable with
  // everything. The classification only changes the icon and default duration.
  "gif",
];

const REQUIRED_AUDIO = [
  "mp3", "wav", "aac", "m4a", "flac", "ogg", "opus", "aiff", "aif", "caf",
  "wma", "ac3", "eac3", "pcm", "bwf", "dts", "ape", "au", "amr", "mid", "midi",
];

// ── 1. The registry knows every required format ────────────────────────────────

test("every required video format is in the browser registry", () => {
  for (const ext of REQUIRED_VIDEO) {
    const family = familyForExtension(ext);
    assert.ok(
      family === "video" || family === "image",
      `${ext} must be video or image, got ${family}`,
    );
  }
});

test("every required audio format is in the browser registry", () => {
  for (const ext of REQUIRED_AUDIO) {
    assert.equal(familyForExtension(ext), "audio", `${ext} must be audio`);
  }
});

// ── 2. The picker offers every required format ────────────────────────────────

test("the file picker offers every required format by extension", () => {
  // The MIME wildcards alone are not enough: several of these are typed
  // `application/*` by every OS, so the extension list is what makes them
  // selectable at all.
  for (const ext of [...REQUIRED_VIDEO, ...REQUIRED_AUDIO]) {
    assert.ok(
      MEDIA_ACCEPT.includes(`.${ext}`),
      `the picker must offer .${ext}`,
    );
  }
});

test("the picker still keeps the MIME wildcards for unknown future formats", () => {
  // Dropping the wildcards would make a format a future ffmpeg build supports
  // unselectable until this file is edited again.
  for (const wildcard of ["video/*", "image/*", "audio/*"]) {
    assert.ok(MEDIA_ACCEPT.includes(wildcard));
  }
});

test("the offered format count matches the registry", () => {
  assert.equal(supportedFormatCount(), allSupportedExtensions().length);
});

// ── 3. Every required format is classified into the right track family ───────

test("audio formats classify to the audio track family", () => {
  // This is the silent-failure gate. The kind decides the track family; an
  // audio format that classifies as video is placed on a video track, where the
  // mixer never looks for it, and the clip is silent no matter what the user
  // does to it.
  //
  // `.m4a` and `.m4b` are `mp4` containers, so a container id alone cannot
  // decide them. That is a real bug that predates this work — every M4A in the
  // product landed on a video track — and it is why the hint comes from the
  // EXTENSION, not the container.
  for (const ext of REQUIRED_AUDIO) {
    const hint = getExtensionHint(`sample.${ext}`);
    assert.ok(hint, `${ext} must have an extension hint`);
    assert.equal(
      hint.kind,
      "audio",
      `${ext} hint kind must be audio so it lands on an audio track`,
    );
  }
});

test("video and image formats classify to the video track family", () => {
  for (const ext of REQUIRED_VIDEO) {
    const hint = getExtensionHint(`clip.${ext}`);
    assert.ok(hint, `${ext} must have an extension hint`);
    assert.ok(
      hint.kind === "video" || hint.kind === "image",
      `${ext} must be video or image`,
    );
  }
});

test("subtitle formats classify to text", () => {
  for (const ext of ["srt", "vtt", "ass", "ssa"]) {
    assert.equal(familyForExtension(ext), "text");
  }
});

// ── 4. The TS mirror matches the Rust registry ────────────────────────────────

/**
 * Parse the extension literals out of `ner_decoder::formats` and compare with
 * the TS tables.
 *
 * This is the contract that stops the mirror drifting. Before it, adding a
 * format in Rust did nothing for the UI, and the UI's own tables silently
 * disagreed with the decoder — the exact class of bug that made `.ts`, `.mxf`,
 * `.wmv` and the audio tail look unsupported.
 */
test("the picker mirror and the Rust registry declare the same extensions", () => {
  const rustPath = join(
    REPO_ROOT,
    "rust",
    "export",
    "crates",
    "decoder",
    "src",
    "formats.rs",
  );
  assert.ok(existsSync(rustPath), `cannot find the Rust registry at ${rustPath}`);
  const rust = readFileSync(rustPath, "utf8");

  const rustTable = (name: string): Set<string> => {
    const match = rust.match(
      new RegExp(`pub const ${name}: &\\[&str\\] = &\\[([\\s\\S]*?)\\];`),
    );
    assert.ok(match, `cannot find ${name} in the Rust registry`);
    const set = new Set<string>();
    for (const [, ext] of match[1].matchAll(/"([a-z0-9]+)"/gi)) set.add(ext);
    return set;
  };

  const pairs: Array<[string, readonly string[]]> = [
    ["VIDEO_EXTENSIONS", VIDEO_EXTENSIONS],
    ["AUDIO_EXTENSIONS", AUDIO_EXTENSIONS],
    ["IMAGE_EXTENSIONS", IMAGE_EXTENSIONS],
    ["TEXT_EXTENSIONS", TEXT_EXTENSIONS],
    ["PROJECT_EXTENSIONS", PROJECT_EXTENSIONS],
  ];

  for (const [name, tsList] of pairs) {
    const rustSet = rustTable(name);
    const tsSet = new Set(tsList);
    const missingInTs = [...rustSet].filter((e) => !tsSet.has(e)).sort();
    const missingInRust = [...tsSet].filter((e) => !rustSet.has(e)).sort();
    assert.deepEqual(
      missingInTs,
      [],
      `${name}: these are in Rust but not the picker mirror`,
    );
    assert.deepEqual(
      missingInRust,
      [],
      `${name}: these are in the picker mirror but not Rust`,
    );
  }
});

test("no placeholder or empty entries leaked into the registry", () => {
  for (const ext of allSupportedExtensions()) {
    assert.match(ext, /^[a-z0-9]+$/, `"{ext}" is not a real extension`);
    assert.ok(!ext.includes("placeholder"), `"{ext}" looks like a placeholder`);
    assert.ok(!ext.includes("unused"), `"{ext}" looks like a placeholder`);
  }
});
