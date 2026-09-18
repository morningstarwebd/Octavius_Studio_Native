/**
 * Tests for the MediaInfo → MediaProbeResult mapper.
 * Run with: node --import tsx --test tests/media-info-mapper.test.ts
 *
 * ⚠ FIXTURE UNIT RULE (GATE 3A.1): MediaInfo's `Duration` is in **SECONDS**.
 * These fixtures used to pass millisecond-shaped values (`Duration: 12_345`)
 * and assert them back verbatim, which is precisely why the seconds→ms bug
 * survived: the test agreed with the bug. Feed realistic seconds, assert ms.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { mapMediaInfoResult } from "../src/features/editor/media/probe/media-info-mapper";
import type { MediaInfoResult } from "mediainfo.js";

const result = (tracks: Array<Record<string, unknown>>): MediaInfoResult =>
  ({
    creatingLibrary: { version: "test" },
    media: { "@ref": "clip.mp4", track: tracks },
  }) as unknown as MediaInfoResult;

test("maps an MP4 with H.264 video and AAC audio", () => {
  const mapped = mapMediaInfoResult(
    result([
      { "@type": "General", Format: "MPEG-4", OverallBitRate: 1_000_000, Duration: 12.345 },
      {
        "@type": "Video",
        Format: "AVC",
        Format_Profile: "High@L4.0",
        Format_Level: "4.0",
        Width: 1920,
        Height: 1080,
        FrameRate: 30,
        FrameRate_Mode: "CFR",
        BitRate: 800_000,
        Language: "en",
        Default: "Yes",
      },
      {
        "@type": "Audio",
        Format: "AAC LC",
        Channels: 2,
        SamplingRate: 48_000,
        BitDepth: 16,
        Language: "en",
      },
    ]),
    { fileSize: 2_000_000 },
  );

  assert.equal(mapped.container, "mp4");
  assert.equal(mapped.containerName, "MPEG-4");
  assert.equal(mapped.fileSize, 2_000_000);
  // 12.345 SECONDS of MediaInfo output must surface as 12_345 MILLISECONDS.
  assert.equal(mapped.durationMs.value, 12_345);
  assert.equal(mapped.durationMs.confidence, "exact");

  const video = mapped.streams.find((s) => s.kind === "video");
  assert.ok(video && video.kind === "video");
  assert.equal(video.codec, "h264");
  assert.equal(video.codecName, "AVC");
  assert.equal(video.width, 1920);
  assert.equal(video.height, 1080);
  assert.equal(video.profile, "High@L4.0");
  assert.equal(video.frameRate?.value, 30);
  assert.equal(video.frameRate?.confidence, "exact");
  assert.equal(video.frameRateMode?.value, "CFR");
  assert.equal(video.language, "en");
  assert.equal(video.default, true);

  const audio = mapped.streams.find((s) => s.kind === "audio");
  assert.ok(audio && audio.kind === "audio");
  assert.equal(audio.codec, "aac");
  assert.equal(audio.channels, 2);
  assert.equal(audio.sampleRate, 48_000);

  assert.equal(mapped.diagnostics.some((d) => d.code === "OK"), true);
});

test("maps VFR with estimated frame rate", () => {
  const mapped = mapMediaInfoResult(
    result([
      { "@type": "General", Format: "Matroska", Duration: 9 },
      {
        "@type": "Video",
        Format: "HEVC",
        Width: 3840,
        Height: 2160,
        FrameRate: 29.97,
        FrameRate_Mode: "VFR",
      },
    ]),
  );

  assert.equal(mapped.container, "mkv");
  const video = mapped.streams.find((s) => s.kind === "video");
  assert.ok(video && video.kind === "video");
  assert.equal(video.codec, "hevc");
  assert.equal(video.frameRate?.confidence, "estimated");
  assert.equal(video.frameRateMode?.value, "VFR");
  assert.equal(mapped.vfr?.value, true);
});

test("maps rotation, HDR, and color metadata", () => {
  const mapped = mapMediaInfoResult(
    result([
      { "@type": "General", Format: "QuickTime", Duration: 5, TimeCode_FirstFrame: "01:00:00:00" },
      {
        "@type": "Video",
        Format: "ProRes",
        Format_Profile: "422 HQ",
        Width: 1920,
        Height: 1080,
        Rotation: "90°",
        PixelAspectRatio: 1,
        colour_description_present: "Yes",
        colour_primaries: "BT.709",
        transfer_characteristics: "BT.709",
        matrix_coefficients: "BT.709",
        HDR_Format: "none",
        MaxCLL: 1000,
        MaxFALL: 400,
      },
    ]),
  );

  assert.equal(mapped.container, "mov");
  const video = mapped.streams.find((s) => s.kind === "video");
  assert.ok(video && video.kind === "video");
  assert.equal(video.codec, "prores");
  assert.equal(video.rotation?.value, 90);
  assert.equal(mapped.rotation?.value, 90);
  assert.equal(mapped.color?.maxCll, 1000);
  assert.equal(mapped.color?.transfer, "BT.709");
  assert.equal(mapped.timecode?.value, "01:00:00:00");
});

test("maps DNxHR profiles to dnxhr", () => {
  const mapped = mapMediaInfoResult(
    result([
      { "@type": "General", Format: "MXF", Duration: 4 },
      {
        "@type": "Video",
        Format: "VC-3",
        Format_Profile: "DNxHR HQ",
        Width: 1920,
        Height: 1080,
      },
    ]),
  );
  const video = mapped.streams.find((s) => s.kind === "video");
  assert.ok(video && video.kind === "video");
  assert.equal(video.codec, "dnxhr");
});

test("falls back to unknown and emits diagnostics for empty input", () => {
  const mapped = mapMediaInfoResult(null);
  assert.equal(mapped.container, "unknown");
  assert.equal(mapped.streams.length, 0);
  assert.equal(mapped.diagnostics.some((d) => d.code === "NO_PROBE_RESULT"), true);
});

test("maps subtitles", () => {
  const mapped = mapMediaInfoResult(
    result([
      { "@type": "General", Format: "Matroska", Duration: 3 },
      { "@type": "Video", Format: "AVC", Width: 1280, Height: 720 },
      { "@type": "Text", Format: "SubRip", Language: "fr" },
    ]),
  );
  const subtitle = mapped.streams.find((s) => s.kind === "subtitle");
  assert.ok(subtitle && subtitle.kind === "subtitle");
  assert.equal(subtitle.codec, "srt");
  assert.equal(subtitle.language, "fr");
});

// ---------------------------------------------------------------------------
// GATE 3A.1 — MediaInfo `Duration` is SECONDS, the schema field is MILLISECONDS.
//
// These are the regression tests for the bug the fixtures above used to agree
// with. The canonical case is the parity clip: `probe_parity.rs` proves the
// native side reports 2000 ms for `verify/parity/media/clip.mp4`, and the web
// side reported 2 — a 1000× understatement that made a 2-second clip import as
// 2 ms.
// ---------------------------------------------------------------------------

test("converts MediaInfo seconds to the schema's milliseconds (parity clip)", () => {
  // The exact reproduction: verify/parity/media/clip.mp4 is 2 s long.
  const mapped = mapMediaInfoResult(result([{ "@type": "General", Format: "MPEG-4", Duration: 2 }]));
  assert.equal(mapped.durationMs.value, 2000);
  assert.equal(mapped.durationMs.confidence, "exact");
});

test("keeps sub-second precision when converting", () => {
  const mapped = mapMediaInfoResult(
    result([{ "@type": "General", Format: "MPEG-4", Duration: 0.04 }]),
  );
  assert.equal(mapped.durationMs.value, 40);
});

test("converts a video-track fallback duration too", () => {
  // Some containers carry the duration only on the video track. The fallback
  // chain must convert as well — a conversion applied to only the General
  // branch would leave this path 1000× wrong.
  const mapped = mapMediaInfoResult(
    result([
      { "@type": "General", Format: "Matroska" },
      { "@type": "Video", Format: "AVC", Width: 640, Height: 480, Duration: 1.5 },
    ]),
  );
  assert.equal(mapped.durationMs.value, 1500);
});

test("converts an audio-track fallback duration too", () => {
  const mapped = mapMediaInfoResult(
    result([
      { "@type": "General", Format: "Wave" },
      { "@type": "Audio", Format: "PCM", Channels: 1, SamplingRate: 44_100, Duration: 3.25 },
    ]),
  );
  assert.equal(mapped.durationMs.value, 3250);
});

test("reports 0 ms (not 0 s or NaN) when no duration is present anywhere", () => {
  const mapped = mapMediaInfoResult(result([{ "@type": "General", Format: "MPEG-4" }]));
  assert.equal(mapped.durationMs.value, 0);
  assert.equal(Number.isFinite(mapped.durationMs.value), true);
});

test("the mapped duration is what an importing asset stores, in seconds", () => {
  // upload-store.ts does `probe.durationMs.value / 1000` to get the seconds it
  // puts on the asset, so the round trip must land back on MediaInfo's value.
  const mapped = mapMediaInfoResult(
    result([{ "@type": "General", Format: "MPEG-4", Duration: 12.345 }]),
  );
  const storedSeconds = (mapped.durationMs.value ?? 0) / 1000;
  assert.equal(storedSeconds, 12.345);
  assert.equal(Math.round(mapped.durationMs.value ?? 0), 12_345); // normalize.ts path
});
