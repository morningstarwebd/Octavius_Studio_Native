import assert from "node:assert/strict";
import { test } from "node:test";
import { LEGACY_CAPTION_FIXTURES, LEGACY_CAPTION_PROJECT } from "./fixtures/caption-migration/legacy-captions";
import {
  assignWordIds,
  compareCaptionSemantics,
  migrateIndexedWordOverrides,
  sequentialIdFactory,
  type CaptionWordLike,
  type OverrideMigration,
} from "../src/features/editor/captions/word-identity";

const isObj = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

const wordMapKeys = (details: Record<string, unknown>): string[] =>
  Object.keys(details).filter((k) => k.startsWith("word") && isObj(details[k]));

const mapsOf = (details: Record<string, unknown>): Record<string, Record<string, unknown>> =>
  Object.fromEntries(wordMapKeys(details).map((k) => [k, details[k] as Record<string, unknown>]));

const entryCount = (maps: Record<string, Record<string, unknown>>): number =>
  Object.values(maps).reduce((n, m) => n + Object.keys(m).length, 0);

const migratedEntryCount = (m: OverrideMigration): number =>
  Object.values(m.byWordId).reduce((n, b) => n + Object.keys(b).length, 0) +
  Object.values(m.legacyUnmatched).reduce((n, b) => n + Object.keys(b).length, 0);

const uniqueIds = (words: Array<{ id: string }>): boolean =>
  new Set(words.map((w) => w.id)).size === words.length;

/** Simulate a migration: legacy word maps move to word-id buckets, everything
 *  else is copied untouched. The source object is never mutated. */
function migrateDetails(
  details: Record<string, unknown>,
  before: CaptionWordLike[],
  after: CaptionWordLike[],
) {
  const maps = mapsOf(details);
  const migration = migrateIndexedWordOverrides(maps, before, after);
  const rest = { ...details };
  for (const key of Object.keys(maps)) delete rest[key];
  return {
    details: { ...rest, wordOverrides: migration.byWordId, legacyWordOverrides: migration.legacyUnmatched },
    rest,
    migration,
    maps,
  };
}

/** Retimed + inserted words, keeping text identity where possible. */
const editedWords = (words: CaptionWordLike[]): CaptionWordLike[] => [
  ...words.map((w, i) => (i === 0 ? { ...w, end: w.end + 40 } : w)),
  { word: "inserted", start: 40000, end: 40100 },
];

test("fixtures: every word list yields unique ids and explicit confidence", () => {
  for (const fixture of LEGACY_CAPTION_FIXTURES) {
    const before = assignWordIds([], fixture.words, sequentialIdFactory("b"));
    const after = assignWordIds(before, editedWords(before), sequentialIdFactory("a"));
    assert.equal(uniqueIds(before), true, fixture.name);
    assert.equal(uniqueIds(after), true, fixture.name);
    for (const word of after) {
      assert.ok(
        word.matchConfidence === "confident" ||
          word.matchConfidence === "ambiguous" ||
          word.matchConfidence === "unmatched",
        fixture.name,
      );
    }
  }
});

test("fixtures: every legacy word-map entry is accounted for exactly once", () => {
  for (const fixture of LEGACY_CAPTION_FIXTURES) {
    const maps = mapsOf(fixture.details);
    if (entryCount(maps) === 0) continue;
    const before = assignWordIds([], fixture.words, sequentialIdFactory("b"));
    const after = assignWordIds(before, editedWords(before), sequentialIdFactory("a"));
    const { migration } = migrateDetails(fixture.details, before, after);
    assert.equal(migratedEntryCount(migration), entryCount(maps), fixture.name);
  }
});

test("fixtures: non-map properties and unknown fields survive migration semantically", () => {
  for (const fixture of LEGACY_CAPTION_FIXTURES) {
    const before = assignWordIds([], fixture.words, sequentialIdFactory("b"));
    const after = assignWordIds(before, editedWords(before), sequentialIdFactory("a"));
    const { details, rest } = migrateDetails(fixture.details, before, after);
    const canonicalBefore = { ...rest };
    const canonicalAfter: Record<string, unknown> = { ...details };
    delete canonicalAfter.wordOverrides;
    delete canonicalAfter.legacyWordOverrides;
    const comparison = compareCaptionSemantics(canonicalBefore, canonicalAfter);
    assert.equal(comparison.equal, true, `${fixture.name}: ${JSON.stringify(comparison.differences)}`);
    for (const key of Object.keys(canonicalBefore)) {
      assert.ok(key in canonicalAfter, `${fixture.name} lost ${key}`);
    }
  }
});

test("fixtures: unknown legacy fields are preserved verbatim", () => {
  const fixture = LEGACY_CAPTION_FIXTURES.find((f) => f.name === "missing-and-unknown-fields")!;
  const before = assignWordIds([], fixture.words, sequentialIdFactory());
  const { details } = migrateDetails(fixture.details, before, before);
  const migrated = details as Record<string, unknown>;
  assert.deepEqual(migrated.unknownFutureKey, { nested: [1, 2, { deep: true }] });
  assert.equal(migrated.anotherUnknown, "keep-me");
});

test("fixtures: overrides of deleted words move to legacyUnmatched", () => {
  const fixture = LEGACY_CAPTION_FIXTURES.find((f) => f.name === "multi-word-overrides")!;
  const before = assignWordIds([], fixture.words, sequentialIdFactory("b"));
  const after = assignWordIds(before, [before[0]], sequentialIdFactory("a"));
  const { migration } = migrateDetails(fixture.details, before, after);
  assert.ok(Object.keys(migration.legacyUnmatched).length > 0);
  assert.equal(migratedEntryCount(migration), entryCount(mapsOf(fixture.details)));
});

test("fixtures: reordering keeps an override on the word it styled", () => {
  const before = assignWordIds(
    [],
    [{ word: "a", start: 0, end: 100 }, { word: "b", start: 100, end: 200 }],
    sequentialIdFactory(),
  );
  const after = assignWordIds(before, [before[1], before[0]], sequentialIdFactory());
  const migration = migrateIndexedWordOverrides({ wordColors: { 0: "#ff0000" } }, before, after);
  assert.deepEqual(migration.byWordId[before[0].id], { wordColors: "#ff0000" });
  assert.deepEqual(migration.legacyUnmatched, {});
});

test("fixtures: repeated migration is idempotent", () => {
  for (const fixture of LEGACY_CAPTION_FIXTURES) {
    const maps = mapsOf(fixture.details);
    if (entryCount(maps) === 0) continue;
    const before = assignWordIds([], fixture.words, sequentialIdFactory("b"));
    const after = assignWordIds(before, editedWords(before), sequentialIdFactory("a"));
    const one = migrateIndexedWordOverrides(maps, before, after);
    const two = migrateIndexedWordOverrides(maps, before, after);
    assert.deepEqual(one, two, fixture.name);
  }
});

test("fixtures: malformed maps never throw and never lose an entry", () => {
  const fixture = LEGACY_CAPTION_FIXTURES.find((f) => f.name === "malformed-legacy-data")!;
  const before = assignWordIds([], fixture.words, sequentialIdFactory("b"));
  const after = assignWordIds(before, editedWords(before), sequentialIdFactory("a"));
  const { migration } = migrateDetails(fixture.details, before, after);
  assert.equal(migratedEntryCount(migration), entryCount(mapsOf(fixture.details)));
});

test("fixtures: a multi-track project is never mutated by migration", () => {
  const snapshot = JSON.stringify(LEGACY_CAPTION_PROJECT);
  for (const clip of Object.values(LEGACY_CAPTION_PROJECT.clips) as Array<Record<string, any>>) {
    const rawWords = (clip.details.words ?? []) as CaptionWordLike[];
    const before = assignWordIds([], rawWords, sequentialIdFactory("b"));
    const after = assignWordIds(before, editedWords(before), sequentialIdFactory("a"));
    migrateDetails(clip.details, before, after);
  }
  assert.equal(JSON.stringify(LEGACY_CAPTION_PROJECT), snapshot);
});

test("identity: genuine ties are flagged ambiguous, not silently trusted", () => {
  const before = assignWordIds(
    [],
    [{ word: "go", start: 0, end: 100 }, { word: "go", start: 0, end: 100 }],
    sequentialIdFactory(),
  );
  // Two candidates with equal evidence for the third word (position differs).
  const after = assignWordIds(
    before,
    [{ word: "x", start: 500, end: 600 }, { word: "y", start: 600, end: 700 }, { word: "go", start: 0, end: 100 }],
    sequentialIdFactory(),
  );
  assert.equal(uniqueIds(after), true);
  assert.equal(after[2].matchConfidence, "ambiguous");
});

test("identity: a word with no evidence is unmatched and gets a fresh id", () => {
  const before = assignWordIds([], [{ word: "gone", start: 0, end: 100 }], sequentialIdFactory());
  const after = assignWordIds(before, [{ word: "different", start: 9000, end: 9100 }], sequentialIdFactory());
  assert.equal(after[0].matchConfidence, "unmatched");
  assert.notEqual(after[0].id, before[0].id);
});

test("migration: a word list without ids degrades to full legacy preservation", () => {
  const migration = migrateIndexedWordOverrides(
    { wordColors: { 0: "#fff" } },
    [{ word: "a", start: 0, end: 1 }],
    [{ word: "a", start: 0, end: 1 }],
  );
  assert.deepEqual(migration.byWordId, {});
  assert.deepEqual(migration.legacyUnmatched["wordColors[0]"], { wordColors: "#fff" });
});
