import assert from "node:assert/strict";
import { test } from "node:test";
import { cuesToCaptionImport, distributeWordTimings } from "../src/features/editor/captions/caption-import-adapter";
import type { ImportedCue } from "../src/features/editor/captions/caption-file-import";

const cue = (startMs: number, endMs: number, text: string): ImportedCue => ({ startMs, endMs, text });

test("maps cues in order with absolute times, preserving authored timing", () => {
  const out = cuesToCaptionImport([cue(2000, 3000, "second"), cue(0, 1000, "first")]);
  assert.deepEqual(out.map((c) => [c.from, c.to, c.text]), [
    [0, 1000, "first"],
    [2000, 3000, "second"],
  ]);
  assert.ok(out.every((c) => c.wordTimingSource === "synthetic"));
});

test("overlapping cues are resolved into non-overlapping captions", () => {
  const out = cuesToCaptionImport([cue(0, 1000, "a"), cue(900, 1800, "b")]);
  assert.equal(out.length, 2);
  assert.ok(out[1].from >= out[0].to, `${out[0].to} -> ${out[1].from}`);
  // The earlier cue is trimmed (it can keep its minimum); the later cue keeps
  // its authored start.
  assert.deepEqual(out.map((c) => [c.from, c.to]), [[0, 900], [900, 1800]]);
});

test("a cue that cannot be trimmed shifts the later one instead", () => {
  // Same start: the shorter cue sorts first and anchors; the longer one is
  // shifted after it because the earlier cue cannot be trimmed below its start.
  const out = cuesToCaptionImport([cue(0, 1000, "a"), cue(0, 500, "b")]);
  assert.deepEqual(out.map((c) => [c.from, c.to]), [[0, 500], [500, 1500]]);
});

test("short authored cues are preserved, not stretched to the caption minimum", () => {
  const out = cuesToCaptionImport([cue(0, 50, "blink")]);
  assert.equal(out[0].to - out[0].from, 50);
});

test("offset is applied and negatives clamp to zero", () => {
  const out = cuesToCaptionImport([cue(100, 500, "x")], { offsetMs: -200 });
  assert.equal(out[0].from, 0);
  assert.equal(out[0].to, 300);
});

test("invalid and empty cues are dropped", () => {
  const out = cuesToCaptionImport([
    cue(Number.NaN, 100, "nan"),
    cue(100, 100, "zero"),
    cue(0, 200, "   "),
    cue(0, 300, "ok"),
  ]);
  assert.deepEqual(out.map((c) => c.text), ["ok"]);
});

test("word timings stay inside the caption and are ordered", () => {
  const [caption] = cuesToCaptionImport([cue(1000, 2000, "one two three")]);
  const words = caption.words;
  assert.equal(words.length, 3);
  assert.equal(words[0].start, caption.from);
  assert.equal(words[words.length - 1].end, caption.to);
  for (let i = 0; i < words.length; i++) {
    assert.ok(words[i].start >= caption.from && words[i].end <= caption.to);
    assert.ok(words[i].end > words[i].start);
    if (i > 0) assert.ok(words[i].start >= words[i - 1].end);
  }
});

test("word distribution is deterministic and handles tiny spans", () => {
  const a = distributeWordTimings("alpha beta gamma", 0, 2);
  const b = distributeWordTimings("alpha beta gamma", 0, 2);
  assert.deepEqual(a, b);
  assert.ok(a.every((w) => w.end > w.start));
  assert.equal(a[a.length - 1].end, 2);
  assert.deepEqual(distributeWordTimings("   ", 0, 100), []);
  // Degenerate span: sequential 1 ms slots instead of zero-length words.
  assert.deepEqual(distributeWordTimings("a b", 5, 5), [
    { word: "a", start: 5, end: 6 },
    { word: "b", start: 6, end: 7 },
  ]);
});
