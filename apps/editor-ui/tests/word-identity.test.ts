import assert from "node:assert/strict";
import { test } from "node:test";
import {
  assignWordIds,
  assignWordIdsGlobal,
  compareCaptionSemantics,
  migrateIndexedWordOverrides,
  sequentialIdFactory,
  type CaptionWordLike,
} from "../src/features/editor/captions/word-identity";

const w = (word: string, start: number, end: number, id?: string): CaptionWordLike => ({
  word,
  start,
  end,
  ...(id ? { id } : {}),
});

test("identity: unchanged words keep their ids", () => {
  const ids = sequentialIdFactory();
  const first = assignWordIds([], [w("one", 0, 100), w("two", 100, 200)], ids);
  const second = assignWordIds(first, [w("one", 0, 100), w("two", 100, 200)], ids);
  assert.deepEqual(second.map((x) => x.id), first.map((x) => x.id));
});

test("identity: insertion does not shift existing ids", () => {
  const ids = sequentialIdFactory();
  const first = assignWordIds([], [w("alpha", 0, 100), w("beta", 100, 200)], ids);
  const [alphaId, betaId] = first.map((x) => x.id);
  const second = assignWordIds(
    first,
    [w("new", -100, 0), w("alpha", 0, 100), w("beta", 100, 200)],
    ids,
  );
  assert.deepEqual(second.map((x) => x.id), ["w-3", alphaId, betaId]);
});

test("identity: timing edits do not change the id", () => {
  const ids = sequentialIdFactory();
  const first = assignWordIds([], [w("hello", 0, 100)], ids);
  const second = assignWordIds(first, [w("hello", 40, 260)], ids);
  assert.equal(second[0].id, first[0].id);
});

test("identity: repeated words are disambiguated by time overlap", () => {
  const ids = sequentialIdFactory();
  const first = assignWordIds([], [w("go", 0, 100), w("go", 5000, 5100)], ids);
  const [firstGo, secondGo] = first.map((x) => x.id);
  const second = assignWordIds(first, [w("go", 5010, 5110), w("go", 10, 110)], ids);
  assert.equal(second[0].id, secondGo);
  assert.equal(second[1].id, firstGo);
});

test("identity: removed words are not resurrected", () => {
  const ids = sequentialIdFactory();
  const first = assignWordIds([], [w("keep", 0, 100), w("drop", 100, 200)], ids);
  const second = assignWordIds(first, [w("keep", 0, 100)], ids);
  assert.equal(second[0].id, first[0].id);
});

test("migration: overrides follow the word when it moves", () => {
  const ids = sequentialIdFactory();
  const before = assignWordIds([], [w("one", 0, 100), w("two", 100, 200)], ids);
  const [oneId] = before.map((x) => x.id);
  const after = assignWordIds(before, [w("two", 100, 200), w("one", 0, 100)], ids);
  const migrated = migrateIndexedWordOverrides(
    { wordColors: { 0: "#ff0000" }, wordSizes: { 0: 80 } },
    before,
    after,
  );
  assert.deepEqual(migrated.byWordId[oneId], { wordColors: "#ff0000", wordSizes: 80 });
  assert.deepEqual(migrated.legacyUnmatched, {});
});

test("migration: overrides for deleted words are preserved", () => {
  const ids = sequentialIdFactory();
  const before = assignWordIds([], [w("gone", 0, 100)], ids);
  const after = assignWordIds(before, [], ids);
  const migrated = migrateIndexedWordOverrides({ wordColors: { 0: "#00ff00" } }, before, after);
  assert.deepEqual(migrated.byWordId, {});
  assert.deepEqual(migrated.legacyUnmatched, { "wordColors[0]": { wordColors: "#00ff00" } });
});

test("migration: invalid indices never disappear", () => {
  const migrated = migrateIndexedWordOverrides(
    { wordColors: { 99: "#123456", notANumber: "#abcdef" } },
    [],
    [],
  );
  assert.equal(Object.keys(migrated.legacyUnmatched).length, 2);
});

test("migration: idempotent and non-mutating", () => {
  const ids = sequentialIdFactory();
  const before = assignWordIds([], [w("a", 0, 10)], ids);
  const input = { wordColors: { 0: "#fff" } };
  const frozen = JSON.stringify(input);
  const one = migrateIndexedWordOverrides(input, before, before);
  const two = migrateIndexedWordOverrides(input, before, before);
  assert.deepEqual(one, two);
  assert.equal(JSON.stringify(input), frozen);
});

test("semantics: identical content compares equal, bookkeeping ignored", () => {
  const a = { typography: { fontSize: 64 }, words: [{ text: "hi", start: 0, end: 10 }] };
  const b = { ...a, updatedAt: 123, migratedFrom: { old: true } };
  assert.equal(compareCaptionSemantics(a, b).equal, true);
});

test("semantics: a lost gradient, word override or animation is reported", () => {
  const before = {
    fill: { kind: "gradient", stops: ["#fff", "#000"] },
    wordOverrides: { "w-1": { color: "#f00" } },
    animation: { entry: "slideUp" },
  };
  const after = {
    fill: { kind: "solid", stops: ["#fff", "#000"] },
    wordOverrides: {},
    animation: { entry: "slideUp" },
  };
  const result = compareCaptionSemantics(before, after);
  assert.equal(result.equal, false);
  const paths = result.differences.map((d) => d.path).sort();
  assert.deepEqual(paths, ["fill.kind", "wordOverrides.w-1"]);
});

// ── Adversarial identity tests ────────────────────────────────────────────────

const uniqueIds = (words: Array<{ id: string }>) => new Set(words.map((x) => x.id)).size === words.length;

test("invariant: ids stay unique even when the input carries duplicate ids", () => {
  const previous = [w("same", 0, 100, "dup"), w("same", 0, 100, "dup")];
  const out = assignWordIds(previous, [w("same", 0, 100), w("same", 0, 100)], sequentialIdFactory());
  assert.equal(uniqueIds(out), true);
});

test("invariant: a fresh id never reuses a deleted identity", () => {
  const previous = [w("gone", 0, 100, "old-1")];
  let n = 0;
  const makeId = () => (n++ === 0 ? "old-1" : `new-${n}`);
  const out = assignWordIds(previous, [w("different", 500, 600)], makeId);
  assert.notEqual(out[0].id, "old-1");
});

test("identity: a uniformly shifted caption keeps its ids", () => {
  const ids = sequentialIdFactory();
  const first = assignWordIds([], [w("one", 0, 100), w("two", 100, 200)], ids);
  const shifted = assignWordIds(first, [w("one", 5000, 5100), w("two", 5100, 5200)], ids);
  assert.deepEqual(shifted.map((x) => x.id), first.map((x) => x.id));
});

test("identity: simultaneous insertion and deletion is deterministic", () => {
  const ids = sequentialIdFactory();
  const first = assignWordIds([], [w("a", 0, 100), w("b", 100, 200), w("c", 200, 300)], ids);
  const [, b, c] = first.map((x) => x.id);
  const second = assignWordIds(first, [w("x", -50, 50), w("b", 100, 200), w("c", 200, 300)], ids);
  assert.equal(second[1].id, b);
  assert.equal(second[2].id, c);
  assert.ok(!first.some((x) => x.id === second[0].id));
});

test("identity: reordering keeps ids attached to their words", () => {
  const ids = sequentialIdFactory();
  const first = assignWordIds([], [w("one", 0, 100), w("two", 100, 200), w("three", 200, 300)], ids);
  const byText = new Map(first.map((x) => [x.word, x.id]));
  const second = assignWordIds(first, [w("three", 200, 300), w("one", 0, 100), w("two", 100, 200)], ids);
  assert.deepEqual(second.map((x) => x.id), ["three", "one", "two"].map((t) => byText.get(t)));
});

test("identity: case changes match, punctuation changes are conservative", () => {
  const ids = sequentialIdFactory();
  const first = assignWordIds([], [w("Hello", 0, 100), w("world", 100, 200)], ids);
  const caseOnly = assignWordIds(first, [w("hello", 0, 100), w("world", 100, 200)], ids);
  assert.equal(caseOnly[0].id, first[0].id);
  // A punctuation edit is a content change: no silent identity guess.
  const punctuated = assignWordIds(first, [w("Hello!", 0, 100), w("world", 100, 200)], ids);
  assert.notEqual(punctuated[0].id, first[0].id);
});

test("identity: unicode-composed and decomposed text match", () => {
  const ids = sequentialIdFactory();
  const first = assignWordIds([], [w("caf\u00e9", 0, 100)], ids);
  const second = assignWordIds(first, [w("cafe\u0301", 0, 100)], ids);
  assert.equal(second[0].id, first[0].id);
});

test("identity: empty or malformed words never inherit an id", () => {
  const ids = sequentialIdFactory();
  const first = assignWordIds([], [w("", 0, 100)], ids);
  const second = assignWordIds(first, [w("   ", 0, 100)], ids);
  assert.notEqual(second[0].id, first[0].id);
});

test("identity: exact ties resolve deterministically", () => {
  const previous = [w("go", 0, 100, "a"), w("go", 0, 100, "b")];
  const run = () => assignWordIds(previous, [w("x", 0, 100), w("go", 0, 100)], sequentialIdFactory());
  assert.deepEqual(run(), run());
  assert.equal(run()[1].id, "b"); // same-position candidate wins the tie
});

test("global alignment: same invariants and no cross-word id inheritance", () => {
  const previous = assignWordIds(
    [],
    [w("a", 0, 100), w("b", 100, 200), w("c", 200, 300)],
    sequentialIdFactory(),
  );
  const next = [w("a", 0, 100), w("c", 200, 300), w("b", 100, 200)];
  const greedy = assignWordIds(previous, next, sequentialIdFactory());
  const global = assignWordIdsGlobal(previous, next, sequentialIdFactory());
  assert.equal(uniqueIds(greedy), true);
  assert.equal(uniqueIds(global), true);
  const textById = new Map(previous.map((x) => [x.id, x.word]));
  for (const out of [greedy, global]) {
    for (const word of out) {
      // An inherited id may only ever land on the word it identified.
      if (textById.has(word.id)) assert.equal(textById.get(word.id), word.word);
    }
  }
});

// ── Migration edge cases ─────────────────────────────────────────────────────

test("migration: negative, out-of-range and unknown maps are preserved", () => {
  const before = [{ ...w("a", 0, 10), id: "wa" }];
  const migrated = migrateIndexedWordOverrides(
    { wordColors: { "-1": "#x", "5": "#y" }, mysteryMap: { 0: { deep: true } } },
    before,
    before,
  );
  assert.deepEqual(migrated.byWordId.wa, { mysteryMap: { deep: true } });
  assert.deepEqual(migrated.legacyUnmatched["wordColors[-1]"], { wordColors: "#x" });
  assert.deepEqual(migrated.legacyUnmatched["wordColors[5]"], { wordColors: "#y" });
});

test("migration: words without ids fall back to legacy preservation", () => {
  const migrated = migrateIndexedWordOverrides(
    { wordSizes: { 0: 10 } },
    [w("a", 0, 1)],
    [w("a", 0, 1)],
  );
  assert.deepEqual(migrated.byWordId, {});
  assert.deepEqual(migrated.legacyUnmatched["wordSizes[0]"], { wordSizes: 10 });
});

// ── Semantic comparator completeness ────────────────────────────────────────

test("semantics: every renderer-observable family is compared", () => {
  const base = {
    text: "x", words: [], lineBreaks: [], fontSize: 64, fontFamily: "Inter",
    fontWeight: 700, fontStyle: "normal", textDecoration: "none", textAlign: "center",
    textTransform: "none", letterSpacing: "0px", lineHeight: 1.2, wordSpacing: "0px",
    color: "#fff", textGradient: { enabled: true }, boxBackgroundEnabled: true,
    boxColor: "#000", boxPaddingX: 8, boxBorderWidth: 1, effects: { glow: { enabled: true } },
    wordColors: { 0: "#f00" }, wordShadows: { 0: {} }, animation: "fadeIn",
    animations: { in: { name: "fadeIn" } }, xPos: 10, yPos: 20, rotation: 5,
    anchor: "center", opacity: 1, appliedTemplateId: "tpl",
  };
  const mutations: Array<[string, unknown]> = [
    ["text", "y"], ["words", [{ word: "x" }]], ["lineBreaks", [1]], ["fontSize", 80],
    ["fontFamily", "Other"], ["fontWeight", 400], ["fontStyle", "italic"],
    ["textDecoration", "underline"], ["textAlign", "left"], ["textTransform", "uppercase"],
    ["letterSpacing", "1px"], ["lineHeight", 2], ["wordSpacing", "1px"], ["color", "#000"],
    ["textGradient", { enabled: false }], ["boxBackgroundEnabled", false], ["boxColor", "#111"],
    ["boxPaddingX", 0], ["boxBorderWidth", 0], ["effects", { glow: { enabled: false } }],
    ["wordColors", {}], ["wordShadows", {}], ["animation", "none"], ["animations", {}],
    ["xPos", 0], ["yPos", 0], ["rotation", 0], ["anchor", "top-left"], ["opacity", 0.5],
    ["appliedTemplateId", "other"],
  ];
  for (const [key, value] of mutations) {
    const result = compareCaptionSemantics(base, { ...base, [key]: value });
    assert.equal(result.equal, false, `${key} must be semantic`);
    assert.ok(
      result.differences.some((d) => d.path === key || d.path.startsWith(`${key}.`)),
      key,
    );
  }
});

test("semantics: legacy is compared unless explicitly ignored", () => {
  const a = { legacy: { glow: { enabled: true } } };
  const b = { legacy: { glow: { enabled: false } } };
  assert.equal(compareCaptionSemantics(a, b).equal, false);
  assert.equal(compareCaptionSemantics(a, b, { ignoredKeys: ["legacy"] }).equal, true);
});
