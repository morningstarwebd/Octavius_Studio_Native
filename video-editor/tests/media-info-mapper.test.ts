/**
 * Tests for the MediaInfo → MediaProbeResult mapper.
 * Run with: node --import tsx --test tests/media-info-mapper.test.ts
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
      { "@type": "General", Format: "MPEG-4", OverallBitRate: 1_000_000, Duration: 12_345 },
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
      { "@type": "General", Format: "Matroska", Duration: 9000 },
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
      { "@type": "General", Format: "QuickTime", Duration: 5000, TimeCode_FirstFrame: "01:00:00:00" },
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
      { "@type": "General", Format: "MXF", Duration: 4000 },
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
      { "@type": "General", Format: "Matroska", Duration: 3000 },
      { "@type": "Video", Format: "AVC", Width: 1280, Height: 720 },
      { "@type": "Text", Format: "SubRip", Language: "fr" },
    ]),
  );
  const subtitle = mapped.streams.find((s) => s.kind === "subtitle");
  assert.ok(subtitle && subtitle.kind === "subtitle");
  assert.equal(subtitle.codec, "srt");
  assert.equal(subtitle.language, "fr");
});
