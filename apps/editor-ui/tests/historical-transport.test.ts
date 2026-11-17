/** Historical preview owns an independent transport; live clock is untouched. */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  applyHistoricalTransportIntent,
  beginHistoricalTransport,
  endHistoricalTransport,
  getHistoricalTransportSnapshot,
  subscribeHistoricalTransport,
} from "../src/features/editor/player/historical-transport";
import { livePlayheadRef } from "../src/features/editor/player/live-playhead";

test("historical transport is independent of the live playhead", () => {
  const frames: number[] = [];
  const liveBefore = livePlayheadRef.current;
  beginHistoricalTransport(100, 5000, 30, (t) => frames.push(t));
  try {
    const seek = applyHistoricalTransportIntent({ type: "seek", timeMs: 2000 });
    assert.equal(seek?.playhead_ms, 2000);
    assert.equal(seek?.playing, false);
    assert.equal(livePlayheadRef.current, liveBefore);
    assert.deepEqual(frames, [2000]);

    const step = applyHistoricalTransportIntent({ type: "stepFrames", frames: 1 });
    assert.ok(Math.abs((step?.playhead_ms ?? 0) - 2000 - 1000 / 30) < 0.01);
    assert.equal(livePlayheadRef.current, liveBefore);

    const play = applyHistoricalTransportIntent({ type: "play" });
    assert.equal(play?.playing, true);
    applyHistoricalTransportIntent({ type: "pause" });
    const rate = applyHistoricalTransportIntent({ type: "rate", rate: 2 });
    assert.equal(rate?.playback_rate, 2);
  } finally {
    endHistoricalTransport();
  }
  assert.equal(getHistoricalTransportSnapshot(), null);
});

test("historical transport subscribers are notified and cleaned up", () => {
  let calls = 0;
  const unsubscribe = subscribeHistoricalTransport(() => { calls++; });
  beginHistoricalTransport(0, 1000, 25, () => {});
  applyHistoricalTransportIntent({ type: "seek", timeMs: 500 });
  endHistoricalTransport();
  unsubscribe();
  assert.ok(calls >= 3);
});
