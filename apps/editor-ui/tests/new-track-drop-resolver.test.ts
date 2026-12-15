import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
  PREVIEW_TRACK_ID,
  getBottomAudioLaneBottomY,
  getTopVideoLaneTopY,
  computeNewVideoTrackIdentity,
  deriveFileTypeGroup,
  isVideoGroupFileType,
  hasVideoTracks,
  shouldActivateNewTrackPreview,
} from "../src/features/editor/timeline/new-track-drop-resolver";

describe("new-track-drop-resolver: top video lane geometry", () => {
  test("top of single V1 is 0 when video group is topmost", () => {
    const tracks = [{ id: "v1", type: "video", group: "video", name: "V1", order: 0 }];
    assert.equal(getTopVideoLaneTopY(tracks, {}), 0);
  });

  test("top sits below subtitle+text groups", () => {
    const tracks = [
      { id: "s1", type: "caption", group: "subtitle", name: "S1", order: 0 },
      { id: "t1", type: "text", group: "text", name: "T1", order: 0 },
      { id: "v1", type: "video", group: "video", name: "V1", order: 0 },
    ];
    // subtitle 36 + separator before text (4) + text 36 = 76 before video
    assert.equal(getTopVideoLaneTopY(tracks, {}), 76);
  });

  test("returns null when no video tracks", () => {
    const tracks = [{ id: "a1", type: "audio", group: "audio", name: "A1", order: 0 }];
    assert.equal(getTopVideoLaneTopY(tracks, {}), null);
  });

  test("respects custom segment heights", () => {
    const tracks = [
      { id: "s1", type: "caption", group: "subtitle", name: "S1", order: 0 },
      { id: "v1", type: "video", group: "video", name: "V1", order: 0 },
    ];
    // subtitle 48 alone before video = 48 (gap to empty text group not rendered)
    assert.equal(getTopVideoLaneTopY(tracks, { subtitle: 48 }), 48);
  });
});

describe("computeNewVideoTrackIdentity", () => {
  test("empty → V1 order 0", () => {
    assert.deepEqual(computeNewVideoTrackIdentity([]), { name: "V1", order: 0 });
  });
  test("V1,V2 → V3 order 2", () => {
    const tracks = [
      { id: "v1", type: "video", group: "video", name: "V1", order: 0 },
      { id: "v2", type: "video", group: "video", name: "V2", order: 1 },
    ];
    assert.deepEqual(computeNewVideoTrackIdentity(tracks), { name: "V3", order: 2 });
  });
  test("gap V1,V3 → V4 (no renumber)", () => {
    const tracks = [
      { id: "v1", type: "video", group: "video", name: "V1", order: 0 },
      { id: "v3", type: "video", group: "video", name: "V3", order: 2 },
    ];
    assert.deepEqual(computeNewVideoTrackIdentity(tracks), { name: "V4", order: 3 });
  });
  test("non-parseable name falls back to maxNum+1 but keeps order", () => {
    const tracks = [
      { id: "v1", type: "video", group: "video", name: "Foo", order: 5 },
    ];
    assert.deepEqual(computeNewVideoTrackIdentity(tracks), { name: "V1", order: 6 });
  });
  test("ignores audio/text tracks", () => {
    const tracks = [
      { id: "a1", type: "audio", group: "audio", name: "A1", order: 0 },
      { id: "t1", type: "text", group: "text", name: "T1", order: 0 },
      { id: "v2", type: "video", group: "video", name: "V2", order: 1 },
    ];
    assert.deepEqual(computeNewVideoTrackIdentity(tracks), { name: "V3", order: 2 });
  });
});

describe("deriveFileTypeGroup / isVideoGroupFileType", () => {
  test("video maps to video", () => assert.equal(deriveFileTypeGroup("video"), "video"));
  test("image maps to video", () => assert.equal(deriveFileTypeGroup("image"), "video"));
  test("adjustment maps to video", () => assert.equal(deriveFileTypeGroup("adjustment"), "video"));
  test("audio maps to audio", () => assert.equal(deriveFileTypeGroup("audio"), "audio"));
  test("isVideoGroupFileType", () => {
    assert.equal(isVideoGroupFileType("video"), true);
    assert.equal(isVideoGroupFileType("image"), true);
    assert.equal(isVideoGroupFileType("audio"), false);
    assert.equal(isVideoGroupFileType("transition"), false);
    assert.equal(isVideoGroupFileType(null as any), false);
  });
});

describe("hasVideoTracks", () => {
  test("true when at least one video track exists", () => {
    assert.equal(hasVideoTracks([{ id: "v1", type: "video", group: "video", name: "V1", order: 0 }]), true);
  });
  test("false when only audio", () => {
    assert.equal(hasVideoTracks([{ id: "a1", type: "audio", group: "audio", name: "A1", order: 0 }]), false);
  });
});

describe("shouldActivateNewTrackPreview — precedence rule", () => {
  // Rule 1: real track under pointer wins
  test("real track under pointer → never activate", () => {
    assert.equal(
      shouldActivateNewTrackPreview({
        fileOrClipGroup: "video",
        hitTrackId: "v1",
        relativeY: 10,
        topVideoTopY: 80,
        hasVideoTracks: true,
      }),
      false,
    );
  });

  // Rule 2: pointer above top video lane → activate for video-group drags
  test("pointer above top video lane with video file → activate", () => {
    assert.equal(
      shouldActivateNewTrackPreview({
        fileOrClipGroup: "video",
        hitTrackId: null,
        relativeY: 79,
        topVideoTopY: 80,
        hasVideoTracks: true,
      }),
      true,
    );
  });

  // Whitespace at the top-video-lane boundary activates. The old rule required
  // `relativeY < topVideoTopY`, which is a zero-height zone when video is the
  // topmost group (getTopVideoLaneTopY === 0), so auto-track-creation could
  // never fire for a video-only project. Any unclaimed whitespace is now the
  // "new track" gesture.
  test("pointer over whitespace at the top video lane boundary → activate", () => {
    assert.equal(
      shouldActivateNewTrackPreview({
        fileOrClipGroup: "video",
        hitTrackId: null,
        relativeY: 80,
        topVideoTopY: 80,
        hasVideoTracks: true,
      }),
      true,
    );
  });

  // Rule 2b: not video group → never activate even above top
  test("audio file above top video lane → not activate", () => {
    assert.equal(
      shouldActivateNewTrackPreview({
        fileOrClipGroup: "audio",
        hitTrackId: null,
        relativeY: 10,
        topVideoTopY: 80,
        hasVideoTracks: true,
      }),
      false,
    );
  });

  test("no video tracks → not activate even if above", () => {
    assert.equal(
      shouldActivateNewTrackPreview({
        fileOrClipGroup: "video",
        hitTrackId: null,
        relativeY: 10,
        topVideoTopY: null as any,
        hasVideoTracks: false,
      }),
      false,
    );
  });

  test("null relativeY (no rect) → not activate", () => {
    assert.equal(
      shouldActivateNewTrackPreview({
        fileOrClipGroup: "video",
        hitTrackId: null,
        relativeY: null,
        topVideoTopY: 80,
        hasVideoTracks: true,
      }),
      false,
    );
  });

  // Dropping below the existing stack is an explicit "new track" gesture
  // (issue requirement: "dropping below the existing track stack behaves
  // correctly"). No lane claims the pointer, so the preview activates.
  test("pointer below the stack (hit null, Y > top) → activate new track", () => {
    assert.equal(
      shouldActivateNewTrackPreview({
        fileOrClipGroup: "video",
        hitTrackId: null,
        relativeY: 500,
        topVideoTopY: 80,
        hasVideoTracks: true,
      }),
      true,
    );
  });
});

describe("TRK-DETECT: audio lane geometry uses the initialized segment heights", () => {
  test("bottom of two audio lanes at the audio-only 64px default is 128", () => {
    const tracks = [
      { id: "a1", type: "audio", group: "audio", name: "A1", order: 0 },
      { id: "a2", type: "audio", group: "audio", name: "A2", order: 1 },
    ];
    // The timeline initializes segmentHeights with { audio: 64 } in
    // audio-only mode so detection/resolver math matches the rendered
    // 64px lanes instead of the generic 36px fallback.
    assert.equal(getBottomAudioLaneBottomY(tracks, { audio: 64 }), 128);
    assert.equal(getBottomAudioLaneBottomY(tracks, {}), 72);
  });

  test("timeline seeds the audio height in audio-only mode (source pin)", () => {
    const src = readFileSync(join(import.meta.dirname, "../src/features/editor/timeline/timeline.tsx"), "utf8");
    assert.match(src, /if \(audioOnly\) initial\.audio = 64;/);
  });
});

describe("PREVIEW_TRACK_ID sentinel", () => {
  test("sentinel is not a real nanoid-shaped id", () => {
    assert.equal(PREVIEW_TRACK_ID, "__preview_new_video_track__");
  });
});
