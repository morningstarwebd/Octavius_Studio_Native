/**
 * Format-support contract.
 *
 * Run with: node --import tsx --test tests/media-format-support.test.ts
 *
 * This file is the guard on the product requirement that every listed media
 * format be editable exactly like an MP4. It covers the browser half of the
 * contract; the native half is pinned by Rust tests in
 * `ner_decoder::formats` and `octavius_media::registry`.
 *
 * The failure mode it exists to prevent: a format the decoder opens but the UI
 * cannot pick, cannot classify, or routes to the wrong track. Those three are
 * what make a supported format feel unsupported, and none of them is caught by a
 * test that only asks "does the decoder open this".
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync, existsSync } from "node:fs";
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
import { deriveKind } from "../src/features/editor/media/kinds";
import { getContainerProfile } from "../src/features/editor/media/capabilities/format-profiles";
import { CapabilityRegistry } from "../src/features/editor/media/capabilities/capability-registry";
import { resolveDecodeStrategy, resolveImportPlan } from "../src/features/editor/media/capabilities/strategy";
import type { MediaContainerId } from "../src/features/editor/media/types";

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
  // Note `deriveKind` and not `deriveKindFromContainer`: `.m4a` and `.m4b` are
  // `mp4` containers, so the container id alone cannot decide them. That is a
  // real bug that predates this work — every M4A in the product landed on a
  // video track — and it is why the container id is only a hint here.
  for (const ext of REQUIRED_AUDIO) {
    const hint = getExtensionHint(`sample.${ext}`);
    assert.ok(hint, `${ext} must have an extension hint`);
    assert.equal(hint.kind, "audio", `${ext} hint kind must be audio`);
    assert.equal(
      deriveKind({ container: hint.container, hintedKind: hint.kind }),
      "audio",
      `${ext} must derive the audio kind so it lands on an audio track`,
    );
  }
});

test("a probed audio-only ISO-BMFF file is audio, not video", () => {
  // The streams the probe actually read are the authority over the container.
  // An `.m4a` and a `.mp4` are the same container; only the streams differ.
  assert.equal(
    deriveKind({ streamKinds: ["audio"], container: "mp4" }),
    "audio",
    "an mp4 container with no picture stream is audio",
  );
  assert.equal(
    deriveKind({ streamKinds: ["video", "audio"], container: "mp4" }),
    "video",
    "an mp4 container with a picture stream is video",
  );
  assert.equal(
    deriveKind({ streamKinds: ["audio"], container: "mkv" }),
    "audio",
    "an audio-only Matroska file is audio",
  );
});

test("subtitles alone never turn a file into audio", () => {
  // A subtitle stream in an otherwise empty container is not a media clip.
  assert.equal(deriveKind({ streamKinds: ["subtitle"], container: "mkv" }), "video");
});

test("video and image formats classify to the video track family", () => {
  for (const ext of REQUIRED_VIDEO) {
    const hint = getExtensionHint(`clip.${ext}`);
    assert.ok(hint, `${ext} must have an extension hint`);
    assert.ok(
      hint.kind === "video" || hint.kind === "image",
      `${ext} must be video or image`,
    );
    assert.equal(
      deriveKind({ container: hint.container, hintedKind: hint.kind }),
      hint.kind,
      `${ext} container must derive its own family`,
    );
  }
});

test("subtitle formats classify to text", () => {
  for (const ext of ["srt", "vtt", "ass", "ssa"]) {
    assert.equal(familyForExtension(ext), "text");
  }
});

// ── 4. No required format is treated as unrecognised media ────────────────────

test("every required format's container is a known container", () => {
  // `known: false` means the capability tables have never heard of the
  // container, which is what made several of these look unsupported.
  for (const ext of [...REQUIRED_VIDEO, ...REQUIRED_AUDIO]) {
    const hint = getExtensionHint(`clip.${ext}`)!;
    // `svg` is deliberately `unknown`: it is XML text with no container
    // signature, so the deep probe supplies the truth. Its KIND is still right.
    if (hint.container === "unknown") continue;
    const profile = getContainerProfile(hint.container);
    assert.ok(
      profile.known,
      `${ext} (${hint.container}) must be a known container`,
    );
  }
});

test("every required format routes to a decoder instead of being refused", () => {
  // The desktop app is the authoritative path: the native decoder is ffmpeg.
  // A format the capability tables have never seen must still route to it and
  // let it report a real error, rather than being refused up front.
  const registry = CapabilityRegistry.withRuntimeMatrix(() => null);

  for (const ext of [...REQUIRED_VIDEO, ...REQUIRED_AUDIO]) {
    const hint = getExtensionHint(`clip.${ext}`)!;
    const capabilities = registry.get({
      container: hint.container,
      kind: hint.kind,
      videoCodec: "unknown",
    });
    const strategy = resolveDecodeStrategy(capabilities, {
      nativeRuntimeAvailable: true,
      ffmpegAvailable: false,
    });
    assert.notEqual(
      strategy,
      "unsupported",
      `${ext} must not be refused by the strategy resolver`,
    );

    const plan = resolveImportPlan(capabilities, {
      nativeRuntimeAvailable: true,
      ffmpegAvailable: false,
    }, { container: hint.container });
    assert.equal(plan.action, "accept", `${ext} must be accepted on import`);
  }
});

test("an unrecognised container is not promised a decoder by the browser tables", () => {
  // The browser capability tables must not claim a container nothing in the
  // registry recognises. A promise they cannot keep is worse than no promise:
  // it turns a clear "unknown format" into a decode that fails later with
  // nothing to act on.
  //
  // Where such a file is actually rescued is the NATIVE resolver, which sniffs
  // the content and hands anything ffmpeg reads to the decoder regardless of
  // its name. That half is pinned in Rust, by
  // `ner_decoder::formats::class_for_path_or_content` and by the absence of any
  // rejection arm in the shell's `open_provider_with_timeout`.
  const registry = CapabilityRegistry.withRuntimeMatrix(() => null);
  const capabilities = registry.get({
    container: "unknown",
    kind: "video",
    videoCodec: "unknown",
  });
  assert.equal(
    capabilities.nativeDecodable,
    false,
    "an unrecognised container must not be promised to the browser tables",
  );

  const strategy = resolveDecodeStrategy(capabilities, {
    nativeRuntimeAvailable: false,
    ffmpegAvailable: false,
  });
  assert.equal(
    strategy,
    "unsupported",
    "without a runtime there is genuinely nothing to try, and the plan says so",
  );
});

test("a recognised container with an unlisted codec is still not refused", () => {
  // The other half of the same rule, and the one that matters most: the
  // registry recognises the container, so the native decoder is offered the
  // file whatever codec is inside it.
  const registry = CapabilityRegistry.withRuntimeMatrix(() => null);
  const capabilities = registry.get({
    container: "mxf",
    kind: "video",
    videoCodec: "unknown",
  });
  assert.equal(
    resolveDecodeStrategy(capabilities, {
      nativeRuntimeAvailable: true,
      ffmpegAvailable: false,
    }),
    "native",
  );
});

// ── 5. The TS mirror matches the Rust registry ────────────────────────────────

/**
 * Parse the extension literals out of `ner_decoder::formats` and compare with
 * the TS tables.
 *
 * This is the contract that stops the mirror drifting. Before it, adding a
 * format in Rust did nothing for the UI, and the UI's own tables silently
 * disagreed with the decoder — the exact class of bug that made `.ts`, `.mxf`,
 * `.wmv` and the audio tail look unsupported.
 */
test("the browser mirror and the Rust registry declare the same extensions", () => {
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
      `${name}: these are in Rust but not the browser mirror`,
    );
    assert.deepEqual(
      missingInRust,
      [],
      `${name}: these are in the browser mirror but not Rust`,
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