/**
 * word-identity.ts
 *
 * Deterministic, index-independent identity for caption words, plus the
 * migration helper that moves legacy index-keyed override maps onto those
 * identities.
 *
 * This is preparation for the canonical caption model: it is pure, carries no
 * state, and is NOT wired into the editor yet. It exists so the identity rules
 * can be validated (and the semantic-preservation rule enforced) before any
 * persisted schema changes.
 *
 * Invariants:
 *  - An existing word keeps its id across timing edits and reordering.
 *  - Inserted words get fresh ids; removed words' overrides are never dropped
 *    (they move to `legacyUnmatched`).
 *  - Matching is deterministic: same inputs + same id factory = same output.
 */

export interface CaptionWordLike {
  id?: string;
  word: string;
  start: number;
  end: number;
  is_keyword?: boolean;
  is_power?: boolean;
}

/** How an id was obtained. `ambiguous` keeps a deterministic id but flags that
 *  at least two candidates had equal evidence, so a migration must not trust
 *  the override blindly. */
export type MatchConfidence = "confident" | "ambiguous" | "unmatched";

export interface IdentifiedWord extends CaptionWordLike {
  id: string;
  matchConfidence?: MatchConfidence;
  /** Index in `previous` the id was taken from, when inherited. */
  matchedFromIndex?: number;
}

export type IdFactory = () => string;

const normalize = (text: string): string =>
  text.trim().normalize("NFC").toLowerCase();

/** Minimum overlap (ms) before an existing id may be inherited. */
export const MIN_MATCH_OVERLAP_MS = 1;

/** Overlap of `b` with `a` shifted in time, without allocating a window object. */
function shiftedOverlap(b: CaptionWordLike, a: CaptionWordLike, shift: number): number {
  const start = a.start + shift;
  const end = a.end + shift;
  if (!Number.isFinite(start) || !Number.isFinite(end) || !Number.isFinite(b.start) || !Number.isFinite(b.end)) {
    return 0;
  }
  return Math.max(0, Math.min(b.end, end) - Math.max(b.start, start));
}

function hasDuration(w: CaptionWordLike): boolean {
  return Number.isFinite(w.start) && Number.isFinite(w.end) && w.end > w.start;
}

/**
 * Median start delta of same-index, same-text pairs. A caption that was shifted
 * wholesale (retimed or moved on the timeline) still matches, while a brand-new
 * word elsewhere cannot inherit a deleted word's id.
 */
function estimateUniformShift(
  previous: readonly CaptionWordLike[],
  next: readonly CaptionWordLike[],
): number {
  const deltas: number[] = [];
  const n = Math.min(previous.length, next.length);
  for (let i = 0; i < n; i++) {
    const a = previous[i];
    const b = next[i];
    if (normalize(a.word) !== normalize(b.word)) continue;
    if (!Number.isFinite(a.start) || !Number.isFinite(b.start)) continue;
    deltas.push(b.start - a.start);
  }
  if (deltas.length === 0) return 0;
  if (deltas.length === 1) return deltas[0];
  // A shift is only credible when several pairs agree: reordered words
  // produce contradictory deltas, and a median would then fabricate a shift.
  const TOLERANCE_MS = 50;
  deltas.sort((x, y) => x - y);
  let bestStart = 0;
  let bestCount = 0;
  let start = 0;
  for (let end = 0; end < deltas.length; end++) {
    while (deltas[end] - deltas[start] > TOLERANCE_MS) start++;
    if (end - start + 1 > bestCount) {
      bestCount = end - start + 1;
      bestStart = start;
    }
  }
  if (bestCount < 2) return 0;
  const cluster = deltas.slice(bestStart, bestStart + bestCount);
  return cluster[Math.floor(cluster.length / 2)];
}

/**
 * Evidence score for reusing `previous[pi].id` on `next[ni]`, or null when the
 * evidence is insufficient. Requires the same normalized text plus either a
 * real overlap (after removing the uniform shift) or, when no duration exists,
 * the same array position.
 */
function matchScore(
  a: CaptionWordLike,
  b: CaptionWordLike,
  pi: number,
  ni: number,
  shift: number,
  aText: string,
  bText: string,
): number | null {
  if (aText.length === 0 || aText !== bText) return null;
  const overlap = shiftedOverlap(b, a, shift);
  const bothTimed = hasDuration(a) && hasDuration(b);
  if (bothTimed && overlap < MIN_MATCH_OVERLAP_MS) return null;
  if (!bothTimed && pi !== ni) return null;
  return overlap + (pi === ni ? 1 : 0) + (a.word === b.word ? 0.5 : 0);
}

/** Collision-safe id allocation: never reuses a reserved or live id. */
function idAllocator(previous: readonly CaptionWordLike[], makeId: IdFactory) {
  const reserved = new Set(
    previous.map((w) => w.id).filter((id): id is string => typeof id === "string" && id.length > 0),
  );
  const used = new Set<string>();
  return {
    isUsed: (id: string) => used.has(id),
    claim: (id: string) => used.add(id),
    fresh: (): string => {
      for (let attempt = 0; attempt < 1000; attempt++) {
        const id = makeId();
        if (typeof id === "string" && id.length > 0 && !reserved.has(id) && !used.has(id)) {
          return id;
        }
      }
      let n = 1;
      while (reserved.has(`w-${n}`) || used.has(`w-${n}`)) n++;
      return `w-${n}`;
    },
  };
}

/**
 * Give every word in `next` a stable id (greedy local matching).
 *
 * A word inherits an id only from an unclaimed previous word with the same
 * normalized text and sufficient timing evidence. Ambiguity is explicit: an
 * exact score tie prefers the same array position, otherwise the earliest
 * candidate. Generated ids never collide with a live or deleted id.
 */
export function assignWordIds(
  previous: readonly CaptionWordLike[],
  next: readonly CaptionWordLike[],
  makeId: IdFactory,
): IdentifiedWord[] {
  const shift = estimateUniformShift(previous, next);
  // Normalize each word once: the inner loop is O(n·m) and re-normalizing
  // per pair dominated the 1000-word benchmark.
  const prevNorm = previous.map((x) => normalize(x.word));
  const nextNorm = next.map((x) => normalize(x.word));
  const alloc = idAllocator(previous, makeId);
  const claimed = new Set<number>();
  const out: IdentifiedWord[] = [];

  for (let i = 0; i < next.length; i++) {
    let best = -1;
    let bestScore = -Infinity;
    let secondScore = -Infinity;

    for (let j = 0; j < previous.length; j++) {
      const candidateId = previous[j].id;
      if (claimed.has(j) || !candidateId || alloc.isUsed(candidateId)) continue;
      const score = matchScore(previous[j], next[i], j, i, shift, prevNorm[j], nextNorm[i]);
      if (score === null) continue;
      if (score > bestScore) {
        secondScore = bestScore;
        bestScore = score;
        best = j;
      } else if (score > secondScore) {
        secondScore = score;
      }
    }

    if (best >= 0 && bestScore === secondScore) {
      const sameIndexId = previous[i]?.id;
      const sameIndexScore =
        i < previous.length && !claimed.has(i) && sameIndexId && !alloc.isUsed(sameIndexId)
          ? matchScore(previous[i], next[i], i, i, shift, prevNorm[i], nextNorm[i])
          : null;
      if (sameIndexScore === bestScore) best = i;
    }

    if (best >= 0) {
      claimed.add(best);
      const id = previous[best].id as string;
      alloc.claim(id);
      out.push({
        ...next[i],
        id,
        matchedFromIndex: best,
        matchConfidence: bestScore === secondScore ? "ambiguous" : "confident",
      });
    } else {
      const id = alloc.fresh();
      alloc.claim(id);
      out.push({ ...next[i], id, matchConfidence: "unmatched" });
    }
  }
  return out;
}

/**
 * Global sequence-alignment alternative to the greedy matcher: maximises the
 * total evidence score (O(n·m)). Kept alongside the greedy one so the choice is
 * benchmark-driven; both must satisfy the same identity invariants.
 */
export function assignWordIdsGlobal(
  previous: readonly CaptionWordLike[],
  next: readonly CaptionWordLike[],
  makeId: IdFactory,
): IdentifiedWord[] {
  const shift = estimateUniformShift(previous, next);
  const n = previous.length;
  const m = next.length;
  const score: (number | null)[][] = Array.from({ length: n }, (_, i) =>
    Array.from({ length: m }, (_, j) =>
      matchScore(previous[i], next[j], i, j, shift, normalize(previous[i].word), normalize(next[j].word)),
    ),
  );
  const dp: number[][] = Array.from({ length: n + 1 }, () => new Array<number>(m + 1).fill(0));
  for (let i = 1; i <= n; i++) {
    for (let j = 1; j <= m; j++) {
      let best = Math.max(dp[i - 1][j], dp[i][j - 1]);
      const s = score[i - 1][j - 1];
      if (s !== null) best = Math.max(best, dp[i - 1][j - 1] + s);
      dp[i][j] = best;
    }
  }
  const pairs = new Map<number, number>();
  let i = n;
  let j = m;
  while (i > 0 && j > 0) {
    const s = score[i - 1][j - 1];
    if (s !== null && Math.abs(dp[i][j] - (dp[i - 1][j - 1] + s)) < 1e-9) {
      pairs.set(j - 1, i - 1);
      i--;
      j--;
    } else if (dp[i - 1][j] >= dp[i][j - 1]) {
      i--;
    } else {
      j--;
    }
  }

  const alloc = idAllocator(previous, makeId);
  const out: IdentifiedWord[] = [];
  for (let k = 0; k < m; k++) {
    const p = pairs.get(k);
    const candidateId = p === undefined ? undefined : previous[p].id;
    if (candidateId && !alloc.isUsed(candidateId)) {
      alloc.claim(candidateId);
      out.push({ ...next[k], id: candidateId, matchedFromIndex: p, matchConfidence: "confident" });
    } else {
      const id = alloc.fresh();
      alloc.claim(id);
      out.push({ ...next[k], id, matchConfidence: "unmatched" });
    }
  }
  return out;
}

/** Sequential id factory, useful for tests and one-shot imports. */
export function sequentialIdFactory(prefix = "w"): IdFactory {
  let n = 0;
  return () => `${prefix}-${++n}`;
}

export interface OverrideMigration {
  /** Overrides keyed by the stable id of a word that survived. */
  byWordId: Record<string, Record<string, unknown>>;
  /** Overrides whose word vanished: kept verbatim, keyed by legacy map+index. */
  legacyUnmatched: Record<string, Record<string, unknown>>;
}

/**
 * Move legacy `{ [mapKey]: { [wordIndex]: value } }` overrides onto stable word
 * ids using the pre-edit `before` list (index → id) and the post-edit `after`
 * list (id → still exists).
 *
 * Nothing is discarded: an override whose index is invalid, or whose word no
 * longer exists, is preserved under `legacyUnmatched[`${mapKey}[${index}]`]`.
 * The function is idempotent when called with the same inputs and never mutates
 * its arguments.
 */
export function migrateIndexedWordOverrides(
  overridesByIndex: Record<string, Record<string | number, unknown> | undefined>,
  before: readonly CaptionWordLike[],
  after: readonly CaptionWordLike[],
): OverrideMigration {
  const surviving = new Set(
    after.map((w) => w.id).filter((id): id is string => typeof id === "string"),
  );
  const byWordId: Record<string, Record<string, unknown>> = {};
  const legacyUnmatched: Record<string, Record<string, unknown>> = {};

  for (const [mapKey, entries] of Object.entries(overridesByIndex)) {
    if (!entries) continue;
    for (const [rawIndex, value] of Object.entries(entries)) {
      const index = Number(rawIndex);
      const word = Number.isInteger(index) ? before[index] : undefined;
      if (word?.id && surviving.has(word.id)) {
        const bucket = (byWordId[word.id] ??= {});
        bucket[mapKey] = value;
      } else {
        (legacyUnmatched[`${mapKey}[${rawIndex}]`] ??= {})[mapKey] = value;
      }
    }
  }
  return { byWordId, legacyUnmatched };
}

// ── Semantic preservation ────────────────────────────────────────────────────
// A migration is not successful merely because the new model can read old
// data. The semantic projection drops bookkeeping keys only; everything a
// renderer can observe (typography, fills, background, effects, animation,
// words, timing, overrides) must compare equal.
//
// `legacy` is deliberately NOT ignored: fallback renderers may still consume
// it, so it stays semantic until the legacy readers are removed. Callers that
// have proven a key is pure bookkeeping can add it explicitly.

/** Bookkeeping keys that are not part of what the user created. */
const DEFAULT_NON_SEMANTIC_KEYS: ReadonlySet<string> = new Set([
  "migratedFrom",
  "migrationNotes",
  "updatedAt",
  "savedAt",
]);

export interface SemanticComparisonOptions {
  /** Extra keys to ignore, only where provably bookkeeping. */
  ignoredKeys?: Iterable<string>;
}

export interface SemanticDifference {
  path: string;
  before: unknown;
  after: unknown;
}

export interface SemanticComparison {
  equal: boolean;
  differences: SemanticDifference[];
}

function isPlainObject(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

function collectDifferences(
  before: unknown,
  after: unknown,
  path: string,
  ignored: ReadonlySet<string>,
  out: SemanticDifference[],
): void {
  if (isPlainObject(before) && isPlainObject(after)) {
    const keys = new Set([...Object.keys(before), ...Object.keys(after)]);
    for (const key of keys) {
      if (ignored.has(key)) continue;
      collectDifferences(before[key], after[key], path ? `${path}.${key}` : key, ignored, out);
    }
    return;
  }
  if (Array.isArray(before) && Array.isArray(after)) {
    if (before.length !== after.length) {
      out.push({ path, before, after });
      return;
    }
    for (let i = 0; i < before.length; i++) {
      collectDifferences(before[i], after[i], `${path}[${i}]`, ignored, out);
    }
    return;
  }
  if (!Object.is(before, after)) out.push({ path, before, after });
}

/**
 * Compare two caption representations by meaning, ignoring bookkeeping keys.
 * Used by migration tests to prove that styling, effects, animation, words and
 * timing survived, rather than merely that serialization succeeded.
 * Unknown properties are compared, never silently skipped.
 */
export function compareCaptionSemantics(
  before: unknown,
  after: unknown,
  options: SemanticComparisonOptions = {},
): SemanticComparison {
  const ignored = new Set(DEFAULT_NON_SEMANTIC_KEYS);
  for (const key of options.ignoredKeys ?? []) ignored.add(key);
  const differences: SemanticDifference[] = [];
  collectDifferences(before, after, "", ignored, differences);
  return { equal: differences.length === 0, differences };
}
