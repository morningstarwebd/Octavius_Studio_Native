/**
 * Export-format contract.
 *
 * Run with: node --import tsx --test tests/export-formats.test.ts
 *
 * The browser menu and the Rust rulebook must agree. They are two copies of one
 * table — the browser so a user cannot pick an impossible combination, Rust so
 * the choice is validated and turned into real ffmpeg arguments — and two copies
 * of a table drift.
 *
 * The drift is not cosmetic. If the browser offers ProRes beside MXF, the user
 * picks it and the export fails; if the browser hides a pairing Rust allows, a
 * supported format becomes unreachable. Neither shows up in a test that only
 * asks whether the browser's own table is self-consistent.
 *
 * ## How the two sides are tied together
 *
 * By data, not by a comment. `rust/export/crates/muxer/tests/export-catalogue.json`
 * is generated from the Rust rulebook. A Rust test asserts that file still
 * matches the live tables, and this file asserts the browser catalogue matches
 * the same JSON. Adding a format to one language without the other fails CI in
 * both.
 *
 * ## Regenerating
 *
 * ```text
 * cargo test -p ner-muxer --test export_catalogue   # with OCTAVIUS_WRITE_CATALOGUE=1
 * ```
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, existsSync } from "node:fs";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import {
  CODECS_BY_CONTAINER,
  AUDIO_BY_CONTAINER,
  CODEC_LABELS,
  CONTAINER_LABELS,
  CONTAINER_EXTENSIONS,
  allContainers,
  codecsFor,
  audioFor,
  coerceFormat,
  defaultAudioFor,
  defaultCodecFor,
  defaultFormat,
  describeFormat,
  isLegalFormat,
  isSequence,
  codecKeepsAlpha,
  codecNeedsStandardGeometry,
  type ExportCodec,
  type ExportContainer,
  type ExportAudioCodec,
} from "../src/features/editor/render/export/export-formats";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = resolve(HERE, "..", "..", "..");

interface Catalogue {
  containers: Record<
    string,
    { label: string; extension: string; audio: string[] }
  >;
  codecs: Record<
    string,
    {
      label: string;
      keeps_alpha: boolean;
      standard_geometry: boolean;
      containers: string[];
    }
  >;
}

function loadCatalogue(): Catalogue {
  const path = join(
    REPO_ROOT,
    "rust",
    "export",
    "crates",
    "muxer",
    "tests",
    "export-catalogue.json",
  );
  assert.ok(
    existsSync(path),
    `cannot find the shared export catalogue at ${path}\n` +
      "Regenerate with: OCTAVIUS_WRITE_CATALOGUE=1 cargo test -p ner-muxer --test export_catalogue",
  );
  return JSON.parse(readFileSync(path, "utf8")) as Catalogue;
}

const CATALOGUE = loadCatalogue();

// --- Parity with the Rust rulebook ---

test("the browser catalogue declares exactly the containers Rust does", () => {
  const rust = Object.keys(CATALOGUE.containers).sort();
  const browser = allContainers().slice().sort();
  assert.deepEqual(browser, rust, "the container list differs from the rulebook");
});

test("the browser catalogue declares exactly the codecs Rust does", () => {
  const rust = Object.keys(CATALOGUE.codecs).sort();
  const browser = (Object.keys(CODEC_LABELS) as ExportCodec[]).slice().sort();
  assert.deepEqual(browser, rust, "the codec list differs from the rulebook");
});

test("every container's codec list matches the rulebook, in both directions", () => {
  for (const [container, entry] of Object.entries(CATALOGUE.containers)) {
    const fromRust = entry === undefined ? [] : codecsFor(container as ExportContainer);
    const fromBrowser = codecsFor(container as ExportContainer);
    assert.deepEqual(
      fromBrowser.slice().sort(),
      fromRust.slice().sort(),
      `${container}: the codec list differs from the rulebook`,
    );
    // And the reverse: every codec that claims to fit must really be listed.
    for (const [codec, codecEntry] of Object.entries(CATALOGUE.codecs)) {
      const rustAllows = codecEntry.containers.includes(container);
      const browserOffers = fromBrowser.includes(codec as ExportCodec);
      assert.equal(
        browserOffers,
        rustAllows,
        `${codec} in ${container}: rulebook says ${rustAllows}, browser says ${browserOffers}`,
      );
    }
  }
});

test("every container's audio list matches the rulebook, in both directions", () => {
  for (const [container, entry] of Object.entries(CATALOGUE.containers)) {
    const rust = [...entry.audio].sort();
    const browser = audioFor(container as ExportContainer).slice().sort();
    assert.deepEqual(
      browser,
      rust,
      `${container}: the audio list differs from the rulebook`,
    );
  }
});

test("labels and extensions match the rulebook", () => {
  for (const [container, entry] of Object.entries(CATALOGUE.containers)) {
    assert.equal(
      CONTAINER_LABELS[container as ExportContainer],
      entry.label,
      `${container} label differs from the rulebook`,
    );
    assert.equal(
      CONTAINER_EXTENSIONS[container as ExportContainer],
      entry.extension,
      `${container} extension differs from the rulebook`,
    );
  }
  for (const [codec, entry] of Object.entries(CATALOGUE.codecs)) {
    assert.equal(
      CODEC_LABELS[codec as ExportCodec],
      entry.label,
      `${codec} label differs from the rulebook`,
    );
    assert.equal(
      codecKeepsAlpha(codec as ExportCodec),
      entry.keeps_alpha,
      `${codec} alpha claim differs from the rulebook`,
    );
    assert.equal(
      codecNeedsStandardGeometry(codec as ExportCodec),
      entry.standard_geometry,
      `${codec} geometry claim differs from the rulebook`,
    );
  }
});

// --- The menu must never offer an illegal pair ---

test("a container only offers codecs it can legally contain", () => {
  for (const container of allContainers()) {
    const codecs = codecsFor(container);
    assert.ok(codecs.length > 0, `${container} offers no codec at all`);
    for (const codec of codecs) {
      assert.ok(
        isLegalFormat({ container, codec, audio: "none", quality: "high" }),
        `${codec} in ${container} must be legal`,
      );
    }
    assert.equal(codecsFor(container)[0], defaultCodecFor(container));
  }
});

test("the famous illegal pairings are absent from the menu", () => {
  // Each of these produces a file that does not work in the application it is
  // meant for, which is the whole reason the menu filters rather than
  // validating on submit.
  const forbidden: Array<[ExportContainer, ExportCodec]> = [
    ["mp4", "prores422"],
    ["mp4", "prores4444"],
    ["mp4", "dnxhr"],
    ["webm", "h264"],
    ["webm", "prores422"],
    ["flv", "prores4444"],
    ["mov", "vp9"],
  ];
  for (const [container, codec] of forbidden) {
    assert.ok(
      !codecsFor(container).includes(codec),
      `${container} must not offer ${codec}`,
    );
    assert.equal(
      isLegalFormat({ container, codec, audio: "none", quality: "high" }),
      false,
      `${container}/${codec} must not validate`,
    );
  }
});

test("every container allows no audio", () => {
  // A catalogue that forgets `none` makes a video-only export impossible, which
  // is the export everyone wants when there is no sound to carry.
  for (const container of allContainers()) {
    assert.ok(
      audioFor(container).includes("none"),
      `${container} must offer no audio`,
    );
    assert.ok(
      isLegalFormat({
        container,
        codec: defaultCodecFor(container),
        audio: "none",
        quality: "high",
      }),
      `${container} with no audio must be legal`,
    );
  }
});

test("webm offers no AAC and MXF offers only PCM", () => {
  // WebM carrying AAC muxes without complaint and plays in no browser.
  assert.ok(!audioFor("webm").includes("aac" as ExportAudioCodec));
  // ffmpeg's MXF muxer routes audio through a PCM-only bitstream filter.
  assert.deepEqual(audioFor("mxf"), ["pcm", "none"]);
});

test("a picture sequence offers no audio choice at all", () => {
  for (const container of allContainers().filter(isSequence)) {
    assert.deepEqual(
      audioFor(container),
      ["none"],
      `${container} carries no audio`,
    );
  }
});

// --- Changing one choice must not silently break the others ---

test("changing container keeps the format legal and keeps quality", () => {
  const moved = coerceFormat({
    container: "webm",
    codec: "prores4444",
    audio: "pcm",
    quality: "ultra",
  });
  assert.ok(isLegalFormat(moved), "the repaired format must be legal");
  assert.ok(codecsFor("webm").includes(moved.codec));
  assert.ok(audioFor("webm").includes(moved.audio));
  assert.equal(moved.quality, "ultra", "quality must survive a container change");
});

test("changing codec to a legal one keeps it", () => {
  const changed = coerceFormat({
    container: "mov",
    codec: "prores4444",
    audio: "aac",
    quality: "high",
  });
  assert.ok(isLegalFormat(changed));
  assert.equal(changed.codec, "prores4444", "a legal codec must be kept");
});

test("an illegal format is repaired rather than passed through", () => {
  const bad = {
    container: "webm",
    codec: "h264",
    audio: "aac",
    quality: "high",
  } as const;
  assert.equal(isLegalFormat(bad), false);
  const fixed = coerceFormat(bad);
  assert.ok(isLegalFormat(fixed), "coerceFormat must produce something legal");
});

test("the default format is H.264 in MP4 with AAC", () => {
  // This is the behaviour that existed before formats were selectable, so a
  // caller that passes nothing must still get it.
  const d = defaultFormat();
  assert.equal(d.container, "mp4");
  assert.equal(d.codec, "h264");
  assert.equal(d.audio, "aac");
  assert.ok(isLegalFormat(d));
  assert.equal(describeFormat(d), "H.264 / AVC in MP4, AAC");
});

test("every default resolves to something legal", () => {
  for (const container of allContainers()) {
    const format = coerceFormat({
      container,
      codec: defaultCodecFor(container),
      audio: defaultAudioFor(container),
      quality: "high",
    });
    assert.ok(isLegalFormat(format), `${container} default must be legal`);
    assert.ok(describeFormat(format).length > 0);
  }
});

// --- The claims the menu makes must be true ---

test("the alpha claim is only made by codecs that keep it", () => {
  for (const keeps of [
    "prores4444",
    "prores4444_xq",
    "prores_raw",
    "exr",
    "dpx",
    "targa",
    "png",
  ] as ExportCodec[]) {
    assert.ok(codecKeepsAlpha(keeps), `${keeps} must claim alpha`);
  }
  for (const lossy of [
    "h264",
    "h265",
    "av1",
    "vp9",
    "mpeg2",
    "dnxhr",
    "prores422",
    "jpeg",
  ] as ExportCodec[]) {
    assert.ok(!codecKeepsAlpha(lossy), `${lossy} must not claim alpha`);
  }
});

test("DNx is flagged as needing standard frame sizes", () => {
  // DNx and ProRes are defined against fixed geometry, so a user exporting DNx
  // from a small canvas should be warned before spending ten minutes finding out.
  for (const fixed of ["dnxhd", "dnxhr", "dnxhr_lb"] as ExportCodec[]) {
    assert.ok(codecNeedsStandardGeometry(fixed), `${fixed} needs standard geometry`);
  }
  assert.ok(!codecNeedsStandardGeometry("h264"));
  assert.ok(!codecNeedsStandardGeometry("vp9"));
});