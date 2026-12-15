/**
 * TXT-043 — shared caption row-breaking at caption box width.
 * Pure breaker with injected measurer: authored breaks are mandatory
 * segment boundaries; greedy wrap within segments at box width;
 * overlong words stay intact on their own row.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { breakWordsIntoRows } from "../src/features/editor/render/shared/caption-layout";

const W = (word: string) => ({ word, start: 0, end: 1000 });
const measure10 = (t: string) => t.length * 10; // 10px per char, space = 10

test("no authored breaks: greedy wrap at box width", () => {
  const words = ["ONE", "TWO", "THREE", "FOUR"].map(W);
  // widths: ONE30 TWO30 THREE50 FOUR40, space10. maxWidth 100:
  // row1: ONE(30)+10+TWO(30)+10+THREE(50)=130 >100 various -> compute:
  // ONE30, +TWO=70 ok, +THREE=130 stop -> row2: THREE50 +FOUR=100 ok
  const rows = breakWordsIntoRows(words, [], 100, measure10);
  assert.deepEqual(rows.map((r) => r.words.map((w) => w.word)), [["ONE", "TWO"], ["THREE", "FOUR"]]);
  assert.deepEqual(rows.map((r) => r.startIndex), [0, 2]);
});

test("authored breaks are mandatory segment boundaries", () => {
  const words = ["AAA", "BBB", "CCC", "DDD"].map(W);
  const rows = breakWordsIntoRows(words, [2], 1000, measure10);
  assert.deepEqual(rows.map((r) => r.words.map((w) => w.word)), [["AAA", "BBB"], ["CCC", "DDD"]]);
});

test("authored segment still greedy-wraps within itself", () => {
  const words = ["ONE", "TWO", "THREE", "FOUR", "FIVE"].map(W);
  const rows = breakWordsIntoRows(words, [3], 100, measure10);
  assert.deepEqual(rows.map((r) => r.words.map((w) => w.word)), [["ONE", "TWO"], ["THREE"], ["FOUR", "FIVE"]]);
  assert.deepEqual(rows.map((r) => r.startIndex), [0, 2, 3]);
});

test("overlong word stays intact on its own row", () => {
  const words = ["A", "SUPERLONGWORD", "B"].map(W);
  const rows = breakWordsIntoRows(words, [], 50, measure10);
  assert.deepEqual(rows.map((r) => r.words.map((w) => w.word)), [["A"], ["SUPERLONGWORD"], ["B"]]);
});

test("empty input yields no rows; single word single row", () => {
  assert.deepEqual(breakWordsIntoRows([], [], 100, measure10), []);
  assert.deepEqual(breakWordsIntoRows([W("X")], [], 100, measure10).map((r) => r.words.map((w) => w.word)), [["X"]]);
});

test("exact-fit boundary stays on one row", () => {
  const words = ["AA", "BB"].map(W); // 20 + 10 space + 20 = 50 == maxWidth
  const rows = breakWordsIntoRows(words, [], 50, measure10);
  assert.equal(rows.length, 1);
});
