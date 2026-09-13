import { test } from "node:test";
import assert from "node:assert";
import { previewAudioMixer } from "../src/features/editor/audio/preview-mixer";

// The mixer is browser-only at its core, but it must degrade safely in node:
// no AudioContext => it must never throw and must leave the legacy element
// unmuted (audio keeps playing natively). This guards the import + the
// fail-closed path the player depends on.
test("preview mixer degrades safely without AudioContext (node)", async () => {
  const legacy = { muted: true } as unknown as HTMLAudioElement;
  previewAudioMixer.setLegacy(legacy);

  await previewAudioMixer.update({
    enabled: true,
    clips: [
      {
        id: "a1",
        type: "audio",
        display: { from: 0, to: 1000 },
        details: { src: "blob:fake" },
        appliedEffects: [{ id: "e1", kind: "compressor", enabled: true, params: {} }],
      },
    ],
    playheadTime: 100,
    isPlaying: false,
  });

  // Without a Web Audio context the mixer cannot drive audio, so it must NOT
  // mute the legacy element.
  assert.strictEqual(legacy.muted, false);
});

test("preview mixer ignores clips outside the playhead window", async () => {
  const legacy = { muted: true } as unknown as HTMLAudioElement;
  previewAudioMixer.setLegacy(legacy);

  await previewAudioMixer.update({
    enabled: true,
    clips: [
      {
        id: "a2",
        type: "audio",
        display: { from: 5000, to: 6000 },
        details: { src: "blob:fake2" },
        appliedEffects: [],
      },
    ],
    playheadTime: 100,
    isPlaying: true,
  });

  assert.strictEqual(legacy.muted, false);
});
